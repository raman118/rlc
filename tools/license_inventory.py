#!/usr/bin/env python3
"""Generate an SPDX-expression inventory and preserve available crate notices."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--native-info', type=Path, help='pinned native build source manifest')
parser.add_argument('--output', type=Path, default=ROOT / 'target/licenses')
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--locked', '--format-version', '1'], cwd=ROOT))
inventory = []
notices = ['RLC third-party crate notices\nGenerated from Cargo.lock; see native-build.txt for system dependencies.\n']
missing = []
curated_root = ROOT / 'packaging/notices'
curated_path = curated_root / 'provenance.json'
curated = json.loads(curated_path.read_text()) if curated_path.exists() else {}
for package in sorted(metadata['packages'], key=lambda p: (p['name'], p['version'])):
    base = Path(package['manifest_path']).parent
    files = []
    for path in sorted(base.rglob('*')):
        if not path.is_file() or any(p in {'.git', 'target'} for p in path.relative_to(base).parts):
            continue
        name = path.name.lower()
        if name.startswith(('license', 'licence', 'copyright', 'copying', 'notice')) or (name == 'authors' and 'Permission is hereby granted' in path.read_text(errors='replace')) or (path.suffix == '.txt' and name.startswith(('ofl', 'ufl'))):
            files.append(path)
    key = package['name'] + '@' + package['version']
    override = curated.get(key, {})
    if not files and override.get('files'):
        vcs_path = base / '.cargo_vcs_info.json'
        vcs = json.loads(vcs_path.read_text()) if vcs_path.exists() else None
        published_files = override.get('verified_registry_files', {})
        if not vcs and not published_files:
            raise SystemExit('missing curated notice source identity: ' + key)
        for relative, digest in published_files.items():
            source = (base / relative).resolve()
            if not source.is_relative_to(base.resolve()) or hashlib.sha256(source.read_bytes()).hexdigest() != digest:
                raise SystemExit('published source does not match notice provenance: ' + key)
        if override['declared_license'] != package['license']:
            raise SystemExit('curated notice license mismatch: ' + key)
        for record in override['files']:
            path = (curated_root / record['file']).resolve()
            if not path.is_relative_to(curated_root.resolve()) or (vcs and not published_files and record['commit'] != vcs['git']['sha1']):
                raise SystemExit('curated notice provenance mismatch: ' + key)
            if hashlib.sha256(path.read_bytes()).hexdigest() != record['sha256']:
                raise SystemExit('curated notice checksum mismatch: ' + key)
            files.append(path)
    # Registry packages normally contain license texts. A declared SPDX grant
    # alone is inventoried, but not silently treated as a complete notice bundle.
    if package['source'] and not files:
        missing.append(package['name'] + '@' + package['version'])
    item = {'name': package['name'], 'version': package['version'], 'license': package['license'],
            'source': package['source'], 'repository': package['repository'], 'notices': []}
    for path in files:
        data = path.read_bytes()
        label = str(path.relative_to(base) if path.is_relative_to(base) else path.relative_to(curated_root))
        item['notices'].append({'file': label, 'sha256': hashlib.sha256(data).hexdigest()})
        notices.append(f"\n===== {package['name']} {package['version']} / {label} =====\n" + data.decode('utf-8', errors='replace'))
    inventory.append(item)
(args.output / 'inventory.json').write_text(json.dumps({'packages': inventory, 'missing_notice_files': missing}, indent=2) + '\n')
(args.output / 'THIRD_PARTY_NOTICES.txt').write_text('\n'.join(notices) + '\n')
with (args.output / 'native-build.txt').open('w') as out:
    commands = [['rustc', '-Vv']]
    if args.native_info:
        out.write(args.native_info.read_text() + '\n')
    else:
        commands += [['ffmpeg', '-version'], ['pkg-config', '--modversion', 'libass', 'libavcodec', 'libavformat']]
    for cmd in commands:
        subprocess.run(cmd, cwd=ROOT, stdout=out, stderr=subprocess.STDOUT, check=True)
print(json.dumps({'packages': len(inventory), 'missing_notice_files': missing}))
