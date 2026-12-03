#!/usr/bin/env python3
"""Exercise extracted package payloads without installing into the host OS."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from distribute import WORK, ROOT, version, fresh

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
parser.add_argument('--tool-library-path', type=Path, help='optional isolated RPM/dpkg tooling libraries; never passed to RLC')
args = parser.parse_args()
out = fresh(WORK / 'smoke')
env = os.environ.copy()
# Deliberately remove the native build prefix: only bundled libraries may resolve
# app-specific dependencies. Host graphics/audio/C runtimes remain intentional.
env.pop('LD_LIBRARY_PATH', None)
env['TMPDIR'] = str(out)
for key in ['XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME', 'MESA_SHADER_CACHE_DIR']:
    path = out / key
    path.mkdir()
    env[key] = str(path)
env['RUST_LOG'] = 'rlc=info'
results = []
artifacts = WORK / 'artifacts'

def check(label, command, expected=0, tool=False):
    log = out / f'{len(results):02d}.log'
    with log.open('w') as stream:
        child_env = env.copy()
        if tool and args.tool_library_path:
            child_env['LD_LIBRARY_PATH'] = str(args.tool_library_path.resolve())
        result = subprocess.run(list(map(str, command)), cwd=ROOT, env=child_env, stdout=stream, stderr=subprocess.STDOUT, timeout=45)
    results.append({'test': label, 'exit_code': result.returncode, 'expected': expected, 'log': log.name})
    (out / 'results.json').write_text(json.dumps({'scope': 'extract/launch/remove; not a host package-manager installation', 'checks': results}, indent=2) + '\n')
    if result.returncode != expected:
        raise RuntimeError(f'{label}: {result.returncode}; see {log}')
    return log

invalid = out / 'invalid.wav'
invalid.write_text('ordinary invalid media fixture\n')

def check_probes(label, launcher):
    valid = check(f'{label} isolated media probe', [*launcher, 'info', args.media.resolve()])
    metadata = valid.read_bytes()
    if b'Container: ' not in metadata or b'Stream #0: ' not in metadata:
        raise RuntimeError(f'{label}: isolated probe returned incomplete metadata; see {valid}')
    rejected = check(f'{label} isolated probe rejects invalid media', [*launcher, 'info', invalid], expected=1)
    if b'Container: ' in rejected.read_bytes():
        raise RuntimeError(f'{label}: rejected media returned metadata; see {rejected}')

name = f'rlc-{version()}-linux-x86_64'
for kind, filename in [
    ('deb', f'{name}.deb'),
    ('rpm', f'{name}.rpm'),
    ('pacman', f'rlc-bin-{version()}-1-x86_64.pkg.tar.zst'),
    ('tar', f'{name}.tar.gz'),
]:
    payload = out / kind
    payload.mkdir()
    file = artifacts / filename
    if kind == 'deb':
        check('DEB independent format validation', ['dpkg-deb', '--info', file], tool=True)
        check('DEB extract', ['dpkg-deb', '--extract', file, payload], tool=True)
    else:
        if kind == 'rpm':
            check('RPM independent format validation', ['rpm', '--dbpath', out / 'rpmdb', '-qpi', file], tool=True)
        check(f'{kind} extract', ['bsdtar', '-xf', file, '-C', payload])
    binary = payload / 'usr/bin/rlc'
    check(f'{kind} version without build prefix', [binary, '--version'])
    check_probes(kind, [binary])
    check(f'{kind} window playback to EOF', [binary, 'play', args.media.resolve(), '--exit-at-eof'])
    # This removes exactly the isolated extraction, not user configuration.
    import shutil
    shutil.rmtree(payload)
    assert not payload.exists()

image = artifacts / f'{name}.AppImage'
check('AppImage extracted runtime version', [image, '--appimage-extract-and-run', '--version'])
check_probes('AppImage', [image, '--appimage-extract-and-run'])
check('AppImage window playback to EOF', [image, '--appimage-extract-and-run', 'play', args.media.resolve(), '--exit-at-eof'])
print(json.dumps({'passed': len(results), 'results': str(out / 'results.json')}))
