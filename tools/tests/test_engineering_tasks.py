import contextlib
import io
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.engineering import tasks


QUEUE = """# Task queue

| UI-001 | UI | P2 / high | Finish welcome | none | Visual review | IN_PROGRESS | Existing capture. |
| UI-002 | UI | P1 / high | Review welcome | UI-001 | Visual review | READY | Pending. |
| PLAY-001 | Playback | P1 / high | Check seeking | none | Device tests | READY | Pending. |
| ENG-005 | Security | P0 / high | Isolate playback | none | Sandbox tests | DEFERRED | Requires separate review. |
"""


class EngineeringTasks(unittest.TestCase):
    def test_next_uses_scope_and_requires_done_dependencies(self):
        self.assertEqual(tasks.next_task(tasks.read_queue(QUEUE)).cells[0], 'UI-001')
        completed = QUEUE.replace('IN_PROGRESS', 'DONE')
        self.assertEqual(tasks.next_task(tasks.read_queue(completed)).cells[0], 'UI-002')

    def test_records_policy_block_and_selects_independent_work(self):
        scratch = tasks.ROOT / 'target/engineering'
        scratch.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=scratch) as directory:
            path = Path(directory) / 'TASKS.md'
            path.write_text(QUEUE)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                tasks.main(['block-policy', 'UI-001', '--restriction', 'Operation denied.',
                            '--unresolved', 'Visual review.'], path)
                tasks.main(['next'], path)
            self.assertEqual(output.getvalue(), 'UI-001 BLOCKED_POLICY\nPLAY-001 Check seeking\n')
            updated = tasks.read_queue(path.read_text())
        blocked = updated['UI-001']
        self.assertEqual(blocked.status, 'BLOCKED_POLICY')
        self.assertIn('Existing capture.', blocked.cells[7])
        self.assertIn('Operation denied. Unresolved requirements: Visual review.', blocked.cells[7])
        self.assertEqual(updated['UI-002'].status, 'READY')
        self.assertEqual(updated['ENG-005'].status, 'DEFERRED')

    def test_deferred_and_policy_blocked_tasks_stay_ineligible(self):
        original = tasks.read_queue(QUEUE)
        text = tasks.record_block(QUEUE, original['UI-001'], 'DEFERRED',
                                  'Separate review required.', 'Visual review.')
        updated = tasks.read_queue(text)
        self.assertEqual(updated['UI-001'].status, 'DEFERRED')
        self.assertEqual(tasks.next_task(updated).cells[0], 'PLAY-001')
        with self.assertRaisesRegex(ValueError, 'already has status DEFERRED'):
            tasks.record_block(text, updated['UI-001'], 'BLOCKED_POLICY', 'Denied.', 'Visual review.')

    def test_security_scope_requires_separate_review(self):
        updated = QUEUE.replace('IN_PROGRESS', 'BLOCKED').replace('READY', 'BLOCKED')
        updated = updated.replace('DEFERRED', 'READY')
        self.assertIsNone(tasks.next_task(tasks.read_queue(updated)))


if __name__ == '__main__':
    unittest.main()
