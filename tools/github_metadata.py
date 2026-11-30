#!/usr/bin/env python3
"""Plan label/milestone reconciliation; remote changes require explicit --apply."""
import argparse
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def api(endpoint, method='GET', payload=None, paginate=False):
    command = ['gh', 'api', endpoint, '--method', method]
    if paginate:
        command += ['--paginate', '--slurp']
    if payload is not None:
        command += ['--input', '-']
    result = subprocess.run(command, input=json.dumps(payload) if payload is not None else None,
                            text=True, capture_output=True, check=True, timeout=60)
    data = json.loads(result.stdout) if result.stdout.strip() else None
    return [item for page in data for item in page] if paginate else data


def plan(labels, milestones, current_labels, current_milestones):
    from urllib.parse import quote
    changes = []
    existing_labels = {item['name'].casefold(): item for item in current_labels}
    existing_milestones = {item['title']: item for item in current_milestones}
    for desired in labels:
        current = existing_labels.get(desired['name'].casefold())
        if current is None:
            changes.append({'method': 'POST', 'path': 'labels', 'payload': desired})
        elif (current['name'] != desired['name']
              or current.get('color', '').lower() != desired['color'].lower()
              or (current.get('description') or '') != desired['description']):
            changes.append({'method': 'PATCH', 'path': 'labels/' + quote(current['name'], safe=''),
                            'payload': {'new_name': desired['name'], 'color': desired['color'], 'description': desired['description']}})
    for desired in milestones:
        current = existing_milestones.get(desired['title'])
        if current is None:
            changes.append({'method': 'POST', 'path': 'milestones', 'payload': desired})
        elif (current.get('description') or '') != desired['description']:
            changes.append({'method': 'PATCH', 'path': f'milestones/{current["number"]}', 'payload': desired})
    # No deletion, milestone reopening, due-date changes, assignment or comments.
    return changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repo', default='raman118/rlc')
    parser.add_argument('--apply', action='store_true', help='perform the printed remote API mutations; requires authorization')
    args = parser.parse_args()
    if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', args.repo):
        parser.error('--repo must be owner/repository')
    prefix = f'repos/{args.repo}/'
    labels = json.loads((ROOT / '.github/labels.json').read_text())
    milestones = json.loads((ROOT / '.github/milestones.json').read_text())
    changes = plan(labels, milestones, api(prefix + 'labels?per_page=100', paginate=True),
                   api(prefix + 'milestones?state=all&per_page=100', paginate=True))
    print(json.dumps({'repository': args.repo, 'apply': args.apply, 'changes': changes}, indent=2), flush=True)
    if args.apply:
        for change in changes:
            api(prefix + change['path'], change['method'], change['payload'])


if __name__ == '__main__':
    main()
