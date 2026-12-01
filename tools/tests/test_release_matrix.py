"""Release builds and tests must cover the supported runner baseline."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_infrastructure import load_yaml


class ReleaseMatrixTests(unittest.TestCase):
    def test_locked_build_and_tests_on_each_platform(self):
        root = Path(__file__).resolve().parents[2]
        workflow = load_yaml((root / '.github/workflows/distribution.yml').read_text())
        self.assertIsNone(workflow['on']['pull_request'])
        jobs = workflow['jobs']
        self.assertEqual(jobs['linux']['runs-on'], 'ubuntu-22.04')
        python_steps = [step for step in jobs['linux']['steps'] if step.get('uses', '').startswith('actions/setup-python@')]
        self.assertEqual([step['with']['python-version'] for step in python_steps], ['3.12'])
        self.assertEqual(jobs['linux']['container']['image'], 'ubuntu:22.04')
        self.assertEqual(jobs['linux']['env']['GIT_CONFIG_COUNT'], '1')
        self.assertEqual(jobs['linux']['env']['GIT_CONFIG_KEY_0'], 'safe.directory')
        self.assertEqual(jobs['linux']['env']['GIT_CONFIG_VALUE_0'], '${{ github.workspace }}')
        self.assertIn('/etc/ssl/certs/ca-certificates.crt:/host-ca-certificates.crt:ro', jobs['linux']['container']['volumes'])
        self.assertIn('debian-install', jobs['collect']['needs'])
        self.assertIn('debian:12', jobs['debian-install']['steps'][-1]['run'])
        self.assertIn('rlc play', jobs['rpm-install']['steps'][-1]['run'])
        self.assertEqual(jobs['windows']['runs-on'], 'windows-latest')
        runners = {entry['runner'] for entry in jobs['macos']['strategy']['matrix']['include']}
        self.assertEqual(runners, {'macos-14', 'macos-15-intel'})
        for platform in ('linux', 'windows', 'macos'):
            with self.subTest(platform=platform):
                commands = '\n'.join(step.get('run', '') for step in jobs[platform]['steps'])
                if platform == 'linux':
                    self.assertIn('build-essential', commands)
                self.assertIn('cargo build --locked', commands)
                self.assertIn('cargo test --locked --workspace', commands)
        for path in (root / '.github/workflows').glob('*.yml'):
            event = load_yaml(path.read_text()).get('on', {}).get('pull_request')
            self.assertFalse(isinstance(event, dict) and ('branches' in event or 'branches-ignore' in event), path)
