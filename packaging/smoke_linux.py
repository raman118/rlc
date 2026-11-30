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

for kind in ['deb', 'rpm']:
    payload = out / kind
    payload.mkdir()
    file = artifacts / f'rlc-{version()}-linux-x86_64.{kind}'
    if kind == 'deb':
        check('DEB independent format validation', ['dpkg-deb', '--info', file], tool=True)
        check('DEB extract', ['dpkg-deb', '--extract', file, payload], tool=True)
    else:
        check('RPM independent format validation', ['rpm', '--dbpath', out / 'rpmdb', '-qpi', file], tool=True)
        check('RPM extract', ['bsdtar', '-xf', file, '-C', payload])
    binary = payload / 'usr/bin/rlc'
    check(f'{kind} version without build prefix', [binary, '--version'])
    check(f'{kind} media probe', [binary, 'info', args.media.resolve()])
    check(f'{kind} window playback to EOF', [binary, 'play', args.media.resolve(), '--exit-at-eof'])
    # This removes exactly the isolated extraction, not user configuration.
    import shutil
    shutil.rmtree(payload)
    assert not payload.exists()

image = artifacts / f'rlc-{version()}-linux-x86_64.AppImage'
check('AppImage extracted runtime version', [image, '--appimage-extract-and-run', '--version'])
check('AppImage media probe', [image, '--appimage-extract-and-run', 'info', args.media.resolve()])
check('AppImage window playback to EOF', [image, '--appimage-extract-and-run', 'play', args.media.resolve(), '--exit-at-eof'])
print(json.dumps({'passed': len(results), 'results': str(out / 'results.json')}))
