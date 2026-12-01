import contextlib
import io
import json
import shutil
import subprocess
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_infrastructure as infra
import github_metadata as metadata


class InfrastructureTests(unittest.TestCase):
    def test_yaml_events_booleans_and_duplicate_keys(self):
        data = infra.load_yaml('on:\n  pull_request:\nflag: false\n')
        self.assertIn('pull_request', data['on'])
        self.assertIs(data['flag'], False)
        with self.assertRaisesRegex(ValueError, 'duplicate YAML key'):
            infra.load_yaml('name: first\nname: second\n')

    def test_markdown_checks_encoded_paths_anchors_and_fenced_examples(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            doc = root / 'Guide.md'
            (root / 'Another guide.md').write_text('# Installation\n# Installation\n')
            doc.write_text('[ok](Another%20guide.md#installation-1)\n```md\n[example](missing.md)\n```\n')
            self.assertEqual(infra.markdown_errors(doc, root), [])
            doc.write_text('[bad](Another%20guide.md#does-not-exist)\n[escape](../../outside.md)\n')
            errors = infra.markdown_errors(doc, root)
            self.assertEqual(len(errors), 2)
            self.assertIn('missing heading anchor', errors[0])
            self.assertIn('leaves repository', errors[1])

    def test_forms_reject_undefined_labels_and_duplicate_fields(self):
        field = {'type': 'input', 'id': 'version', 'attributes': {'label': 'Version'}}
        form = {'name': 'Bug', 'description': 'Report', 'labels': ['missing'], 'body': [field, field]}
        errors = infra.form_errors(form, {'bug'})
        self.assertTrue(any('unknown issue label' in error for error in errors))
        self.assertTrue(any('duplicate field id' in error for error in errors))

    def test_workflows_reject_mutable_actions_privileged_events_and_shell_injection(self):
        workflow = {'on': {'pull_request_target': None}, 'permissions': {'contents': 'read'},
                    'jobs': {'job': {'steps': [{'uses': 'actions/checkout@v4'}, {'run': 'echo "${{ github.event.issue.title }}"'}]}}}
        errors = infra.workflow_errors(workflow, Path('triage.yml'))
        self.assertTrue(any('privileged event' in error for error in errors))
        self.assertTrue(any('full commit SHA' in error for error in errors))
        self.assertTrue(any('untrusted event text' in error for error in errors))

    def test_issue_triage_must_not_checkout_code(self):
        workflow = {'on': {'issues': {}}, 'permissions': {}, 'jobs': {'triage': {'steps': [
            {'uses': 'actions/checkout@' + 'a' * 40}]}}}
        self.assertTrue(any('must not check out' in e for e in infra.workflow_errors(workflow, Path('triage.yml'))))


    @unittest.skipUnless(shutil.which('node'), 'Node is needed for the workflow JavaScript smoke test')
    def test_actual_triage_script_with_mocked_github_api(self):
        root = Path(__file__).resolve().parents[2]
        workflow = infra.load_yaml((root / '.github/workflows/triage.yml').read_text())
        script = workflow['jobs']['triage']['steps'][0]['with']['script']
        result = subprocess.run(['node', str(root / 'tools/tests/triage.test.mjs')],
                                input=json.dumps(script), capture_output=True, text=True, check=True, timeout=30)
        self.assertEqual(json.loads(result.stdout)['passed'], 4)


class MetadataTests(unittest.TestCase):
    def setUp(self):
        self.label = {'name': 'area: ui', 'color': 'abcdef', 'description': 'User interface'}
        self.milestone = {'title': 'Release readiness', 'description': 'Acceptance evidence'}

    def test_plan_is_idempotent_and_preserves_unmanaged_metadata(self):
        current_label = dict(self.label, color='ABCDEF')
        current_milestone = dict(self.milestone, number=42, state='closed', due_on='2030-01-01')
        self.assertEqual(metadata.plan([self.label], [self.milestone],
            [current_label, {'name': 'user-label'}], [current_milestone]), [])

    def test_updates_encode_names_and_do_not_reopen_or_change_due_dates(self):
        current_label = dict(self.label, description='old')
        current_milestone = dict(self.milestone, number=42, description='old', state='closed')
        changes = metadata.plan([self.label], [self.milestone], [current_label], [current_milestone])
        self.assertEqual(changes[0]['path'], 'labels/area%3A%20ui')
        self.assertTrue(all(c['method'] == 'PATCH' for c in changes))
        self.assertNotIn('state', changes[1]['payload'])
        self.assertNotIn('due_on', changes[1]['payload'])

    def test_label_case_is_updated_without_creating_a_conflicting_name(self):
        current = dict(self.label, name='AREA: UI')
        changes = metadata.plan([self.label], [], [current], [])
        self.assertEqual(len(changes), 1)
        self.assertEqual(changes[0]['method'], 'PATCH')
        self.assertEqual(changes[0]['path'], 'labels/AREA%3A%20UI')
        self.assertEqual(changes[0]['payload']['new_name'], 'area: ui')

    def test_default_cli_only_reads_and_prints_a_plan(self):
        with patch.object(sys, 'argv', ['github_metadata.py']), \
             patch.object(metadata, 'api', return_value=[]) as api, \
             contextlib.redirect_stdout(io.StringIO()) as output:
            metadata.main()
        self.assertTrue(all(not call.args[1:] and call.kwargs.get('paginate') for call in api.call_args_list))
        self.assertIn('"apply": false', output.getvalue())
        self.assertIn('"method": "POST"', output.getvalue())

    def test_explicit_apply_uses_only_reviewed_create_operations(self):
        def response(endpoint, *args, **kwargs):
            return [] if kwargs.get('paginate') else {}
        with patch.object(sys, 'argv', ['github_metadata.py', '--apply']), \
             patch.object(metadata, 'api', side_effect=response) as api, \
             contextlib.redirect_stdout(io.StringIO()):
            metadata.main()
        mutations = api.call_args_list[2:]
        self.assertGreater(len(mutations), 0)
        self.assertTrue(all(call.args[1] == 'POST' for call in mutations))
        self.assertTrue(all('/labels' in call.args[0] or '/milestones' in call.args[0] for call in mutations))


if __name__ == '__main__':
    unittest.main()
