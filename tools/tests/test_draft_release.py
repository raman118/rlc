from pathlib import Path
import sys
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_infrastructure import load_yaml


class DraftReleaseTests(unittest.TestCase):
    def test_tag_workflow_only_creates_drafts_after_build_and_attestation(self):
        root = Path(__file__).resolve().parents[2]
        workflow = load_yaml((root / '.github/workflows/publish-release.yml').read_text())
        self.assertEqual(workflow['on']['push']['tags'], ['v*'])
        self.assertEqual(workflow['jobs']['build']['uses'], './.github/workflows/distribution.yml')
        job = workflow['jobs']['publish']
        self.assertEqual(job['needs'], 'build')
        commands = '\n'.join(step.get('run', '') for step in job['steps'])
        self.assertIn('sha256sum -c SHA256SUMS', commands)
        releases = [line for line in commands.splitlines() if 'gh release create' in line]
        self.assertTrue(releases)
        self.assertTrue(all('--draft' in line for line in releases))
        self.assertTrue(any(step.get('uses', '').startswith('actions/attest-build-provenance@') for step in job['steps']))
