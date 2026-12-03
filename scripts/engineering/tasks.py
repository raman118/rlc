#!/usr/bin/env python3
"""Select eligible engineering work and persist decisions in the task queue."""

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
from tempfile import NamedTemporaryFile

ROOT = Path(__file__).resolve().parents[2]
QUEUE = ROOT / '.engineering/TASKS.md'
RESUME_SCOPES = ('UI', 'Playback', 'Accessibility', 'Testing', 'Performance', 'Packaging')
SCOPES = (*RESUME_SCOPES, 'Security')
ACTIVE = {'READY', 'IN_PROGRESS'}
STATUSES = ACTIVE | {'DONE', 'BLOCKED', 'BLOCKED_POLICY', 'DEFERRED'}
TASK_ROW = re.compile(r'^\| ([A-Z]+-\d+) \|')


@dataclass
class Task:
    line: int
    cells: list[str]

    @property
    def status(self):
        return self.cells[6]

    @property
    def dependencies(self):
        value = self.cells[4]
        return [] if value == 'none' else [item.strip() for item in value.split(',')]

    @property
    def order(self):
        return RESUME_SCOPES.index(self.cells[1]), int(self.cells[2][1]), self.line


def read_queue(text):
    tasks = {}
    for line, row in enumerate(text.splitlines()):
        match = TASK_ROW.match(row)
        if not match:
            continue
        task_id = match[1]
        cells = [cell.strip() for cell in row.strip('|').split('|')]
        if (len(cells) != 8 or task_id in tasks or cells[1] not in SCOPES
                or not re.fullmatch(r'P[0-4] / \w+', cells[2]) or cells[6] not in STATUSES):
            raise ValueError(f'invalid task row for {task_id} on line {line + 1}')
        tasks[task_id] = Task(line, cells)
    if not tasks:
        raise ValueError('task queue is empty')
    for task_id, task in tasks.items():
        for dependency in task.dependencies:
            if dependency not in tasks:
                raise ValueError(f'{task_id} has unknown dependency {dependency}')
    return tasks


def next_task(tasks):
    return min((task for task in tasks.values()
                if task.cells[1] in RESUME_SCOPES and task.status in ACTIVE
                and all(tasks[dependency].status == 'DONE' for dependency in task.dependencies)),
               key=lambda task: task.order, default=None)


def record_block(text, task, status, reason, unresolved):
    if task.status not in ACTIVE:
        raise ValueError(f'{task.cells[0]} already has status {task.status}')
    reason, unresolved = [' '.join(value.split()).replace('|', '&#124;')
                          for value in (reason, unresolved)]
    if not reason or not unresolved:
        raise ValueError('both a reason and unresolved requirements are required')
    cells = task.cells.copy()
    cells[6] = status
    cells[7] = f'{cells[7]} **{status}** — {reason} Unresolved requirements: {unresolved}'.strip()
    lines = text.splitlines(keepends=True)
    lines[task.line] = '| ' + ' | '.join(cells) + ' |\n'
    return ''.join(lines)


def main(argv=None, queue=QUEUE):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('next', help='show the highest-priority eligible task')
    for command, option in [('block-policy', '--restriction'), ('defer', '--reason')]:
        update = commands.add_parser(command)
        update.add_argument('task_id')
        update.add_argument(option, dest='reason', required=True)
        update.add_argument('--unresolved', required=True)
    args = parser.parse_args(argv)
    try:
        try:
            text = queue.read_text(encoding='utf-8')
        except FileNotFoundError:
            parser.exit(1, 'No local engineering queue. See docs/ROADMAP.md and docs/PRODUCTION_READINESS.md.\n')
        tasks = read_queue(text)
        if args.command == 'next':
            task = next_task(tasks)
            print(f'{task.cells[0]} {task.cells[3]}' if task else 'No eligible engineering tasks.')
            return
        if args.task_id not in tasks:
            raise ValueError(f'unknown task {args.task_id}')
        status = 'BLOCKED_POLICY' if args.command == 'block-policy' else 'DEFERRED'
        updated = record_block(text, tasks[args.task_id], status, args.reason, args.unresolved)
        scratch = ROOT / 'target/engineering'
        scratch.mkdir(parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=scratch, delete=False) as stream:
            temporary = Path(stream.name)
        try:
            temporary.write_text(updated, encoding='utf-8')
            temporary.chmod(queue.stat().st_mode)
            if queue.read_text(encoding='utf-8') != text:
                raise ValueError('task queue changed while recording the decision')
            temporary.replace(queue)
        finally:
            temporary.unlink(missing_ok=True)
        print(f'{args.task_id} {status}')
    except (OSError, ValueError) as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
