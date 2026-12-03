#!/usr/bin/env python3
"""Check local documentation and GitHub configuration; never access GitHub."""
import argparse
import copy
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

import yaml

ROOT = Path(__file__).resolve().parents[1]


class GithubLoader(yaml.SafeLoader):
    pass


# GitHub uses YAML 1.2 booleans: the event key `on` must remain a string.
GithubLoader.yaml_implicit_resolvers = copy.deepcopy(yaml.SafeLoader.yaml_implicit_resolvers)
for key, resolvers in GithubLoader.yaml_implicit_resolvers.items():
    GithubLoader.yaml_implicit_resolvers[key] = [(tag, pattern) for tag, pattern in resolvers if tag != 'tag:yaml.org,2002:bool']
GithubLoader.add_implicit_resolver('tag:yaml.org,2002:bool', re.compile(r'^(?:true|false)$'), list('tf'))


def unique_mapping(loader, node, deep=False):
    result = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node, deep=deep)
        if key in result:
            raise ValueError(f'duplicate YAML key: {key}')
        result[key] = loader.construct_object(value_node, deep=deep)
    return result


GithubLoader.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, unique_mapping)


def load_yaml(text):
    return yaml.load(text, Loader=GithubLoader)


def prose(text):
    return re.sub(r'^(`{3,}|~{3,}).*?^\1[^\n]*$', '', text, flags=re.M | re.S)


def anchors(text):
    found = set()
    counts = {}
    for title in re.findall(r'^ {0,3}#{1,6}\s+(.+?)\s*#*\s*$', prose(text), re.M):
        title = re.sub(r'\[([^\]]+)\]\([^)]+\)', r'\1', title)
        slug = ''.join(c for c in title.lower() if c.isalnum() or c in '_ -').replace(' ', '-')
        number = counts.get(slug, 0)
        counts[slug] = number + 1
        found.add(slug if number == 0 else f'{slug}-{number}')
    found.update(re.findall(r'<a\s+(?:id|name)=[\'"]([^\'"]+)', text))
    return found


def markdown_errors(path, root):
    text = prose(path.read_text(encoding='utf-8'))
    links = re.findall(r'!?\[[^\]]*\]\((<[^>]+>|[^\s)]+)(?:\s+[\'"][^)]*)?\)', text)
    links += re.findall(r'^ {0,3}\[[^\]]+\]:\s*(<[^>]+>|\S+)', text, re.M)
    errors = []
    for link in links:
        url = urlsplit(link.strip('<>'))
        if url.scheme or url.netloc:
            continue
        target = (root / unquote(url.path).lstrip('/') if url.path.startswith('/') else path.parent / unquote(url.path)).resolve() if url.path else path.resolve()
        if not target.is_relative_to(root.resolve()):
            errors.append(f'{path.relative_to(root)}: link leaves repository: {link}')
        elif target.is_relative_to(root / 'target'):
            continue  # Generated artifacts are intentionally not committed.
        elif not target.exists():
            errors.append(f'{path.relative_to(root)}: missing local link: {link}')
        elif url.fragment and target.suffix.lower() == '.md' and unquote(url.fragment) not in anchors(target.read_text(encoding='utf-8')):
            errors.append(f'{path.relative_to(root)}: missing heading anchor: {link}')
    return errors


def form_errors(form, labels=None):
    errors = []
    if labels is not None:
        if not form.get('name') or not form.get('description'):
            errors.append('issue form needs name and description')
        for label in form.get('labels', []):
            if label not in labels:
                errors.append(f'unknown issue label: {label}')
    ids = set()
    for field in form.get('body', []):
        kind = field.get('type')
        attributes = field.get('attributes', {})
        if kind not in {'markdown', 'input', 'textarea', 'dropdown', 'checkboxes'}:
            errors.append(f'unsupported field type: {kind}')
        if kind == 'markdown':
            if not attributes.get('value'):
                errors.append('markdown field needs value')
            continue
        identity = field.get('id', '')
        if not re.fullmatch(r'[A-Za-z0-9_-]+', identity) or identity in ids:
            errors.append(f'missing, invalid or duplicate field id: {identity}')
        ids.add(identity)
        if not attributes.get('label'):
            errors.append(f'{identity}: missing label')
        if kind in {'dropdown', 'checkboxes'} and not attributes.get('options'):
            errors.append(f'{identity}: missing options')
    if not form.get('body'):
        errors.append('form needs body fields')
    return errors


def workflow_errors(workflow, path):
    errors = []
    if not isinstance(workflow.get('permissions'), dict):
        errors.append('explicit top-level permissions required')
    events = workflow.get('on', {})
    events = [events] if isinstance(events, str) else events
    if any(event in events for event in ['pull_request_target', 'workflow_run']):
        errors.append('privileged event requires a separate security review; not allowed by current policy')
    for job_id, job in workflow.get('jobs', {}).items():
        for step in job.get('steps', []):
            use = step.get('uses', '')
            if use and not re.fullmatch(r'[^@]+@[0-9a-f]{40}', use):
                errors.append(f'{job_id}: action must use a full commit SHA: {use}')
            if 'issues' in events and use.startswith('actions/checkout@'):
                errors.append(f'{job_id}: issue triage must not check out contributor code')
            if re.search(r'\$\{\{[^}]*github\.event\.(?:issue|pull_request|comment)', step.get('run', '')):
                errors.append(f'{job_id}: untrusted event text interpolated into shell')
        permissions = job.get('permissions', workflow.get('permissions', {}))
        if permissions.get('contents') == 'write' and path.name != 'publish-release.yml':
            errors.append(f'{job_id}: content write access is reserved for authorized publication')
    return errors


def check(root, actionlint):
    errors = []
    required = ['README.md', 'CONTRIBUTING.md', 'CODE_OF_CONDUCT.md', 'SECURITY.md',
                'CHANGELOG.md', 'docs/GOVERNANCE.md', 'docs/ROADMAP.md',
                'docs/MAINTAINERS.md', 'docs/ARCHITECTURE.md', '.github/CODEOWNERS']
    for path in required:
        if not (root / path).is_file():
            errors.append(f'missing repository standard: {path}')
    labels = json.loads((root / '.github/labels.json').read_text())
    names = {item['name'] for item in labels}
    if len(names) != len(labels):
        errors.append('duplicate managed label name')
    for item in labels:
        if not re.fullmatch(r'[0-9a-fA-F]{6}', item['color']) or len(item['description']) > 100:
            errors.append(f'invalid label color/description: {item["name"]}')
    milestones = json.loads((root / '.github/milestones.json').read_text())
    if len({m['title'] for m in milestones}) != len(milestones) or any(not m.get('description') for m in milestones):
        errors.append('milestones must have unique titles and nonempty descriptions')
    handles = set(re.findall(r'@[A-Za-z0-9-]+', (root / 'docs/MAINTAINERS.md').read_text()))
    for line in (root / '.github/CODEOWNERS').read_text().splitlines():
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        fields = line.split()
        if len(fields) < 2 or any(owner not in handles for owner in fields[1:]):
            errors.append(f'CODEOWNERS must reference documented maintainers: {line}')
    for path in sorted((root / '.github/ISSUE_TEMPLATE').glob('*.yml')):
        form = load_yaml(path.read_text())
        if path.name == 'config.yml':
            continue
        errors += [f'{path.relative_to(root)}: {error}' for error in form_errors(form, names)]
    for path in sorted((root / '.github/DISCUSSION_TEMPLATE').glob('*.yml')):
        errors += [f'{path.relative_to(root)}: {error}' for error in form_errors(load_yaml(path.read_text()))]
    dependabot = load_yaml((root / '.github/dependabot.yml').read_text())
    for update in dependabot['updates']:
        if not (root / update['directory'].lstrip('/')).is_dir():
            errors.append(f'unknown Dependabot directory: {update["directory"]}')
        errors += [f'unknown Dependabot label: {label}' for label in update.get('labels', []) if label not in names]
    workflows = sorted(path for path in (root / '.github/workflows').iterdir() if path.suffix in {'.yml', '.yaml'})
    checks = set()
    for path in workflows:
        workflow = load_yaml(path.read_text())
        errors += [f'{path.relative_to(root)}: {error}' for error in workflow_errors(workflow, path)]
        # Branch protection should name unconditional PR checks, not tag/path-only builds.
        events = workflow.get('on', {})
        if isinstance(events, dict) and 'pull_request' in events and not (events['pull_request'] or {}).get('paths'):
            checks.update(job.get('name', job_id) for job_id, job in workflow['jobs'].items() if 'if' not in job and 'matrix' not in job.get('strategy', {}))
    protection = json.loads((root / '.github/branch-protection.json').read_text())
    for context in protection['required_status_checks']['contexts']:
        if context not in checks:
            errors.append(f'branch protection check is not an unconditional PR job: {context}')
    paths = subprocess.check_output(['git', 'ls-files', '-co', '--exclude-standard', '-z'], cwd=root).split(b'\0')
    markdown = [root / p.decode() for p in sorted(set(paths)) if p and p.decode().endswith('.md') and (root / p.decode()).is_file()]
    for path in markdown:
        errors += markdown_errors(path, root)
    if not actionlint.is_file():
        errors.append('actionlint missing; run python3 tools/fetch_actionlint.py')
    else:
        result = subprocess.run([str(actionlint.resolve()), '-shellcheck=', *map(str, workflows)], cwd=root, capture_output=True, text=True, timeout=60)
        if result.returncode:
            errors.append('actionlint failed:\n' + result.stdout + result.stderr)
    return {'passed': not errors, 'markdown_files': len(markdown), 'workflows': len(workflows),
            'managed_labels': len(labels), 'proposed_milestones': len(milestones), 'errors': errors,
            'scope': 'local syntax, links, policy and configuration consistency; no remote settings modified; ShellCheck integration disabled'}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--actionlint', type=Path, default=ROOT / 'target/infrastructure/tools' / ('actionlint.exe' if sys.platform == 'win32' else 'actionlint'))
    parser.add_argument('--output', type=Path, default=ROOT / 'target/infrastructure/checks.json')
    args = parser.parse_args()
    report = check(ROOT, args.actionlint)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
