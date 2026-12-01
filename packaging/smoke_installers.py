#!/usr/bin/env python3
"""Exercise real network one-liners against CI-built artifacts, never publish."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import threading

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
artifacts = root / 'target/distribution/artifacts'
version = subprocess.check_output(['python3', str(root / 'packaging/distribute.py'), 'version'], text=True).strip()
windows = platform.system() == 'Windows'
output = root / 'target/distribution/installer-smoke'
output.mkdir(parents=True, exist_ok=True)
checks = []


def run(command, env=None, success=True):
    result = subprocess.run(command, env=env, capture_output=True, text=True, timeout=120)
    (output / f'{len(checks)}.log').write_text(result.stdout + result.stderr)
    checks.append({'command': command, 'exit_code': result.returncode})
    (output / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    if (result.returncode == 0) != success:
        raise RuntimeError('installer smoke command failed; see evidence logs')


with tempfile.TemporaryDirectory(prefix='rlc-network-smoke-') as temporary:
    work = Path(temporary)
    release = work / ('v' + version)
    release.mkdir()
    names = ['SHA256SUMS', 'rlc-install.ps1' if windows else 'rlc-install.sh',
             f'rlc-{version}-windows-x86_64-setup.exe' if windows else f'rlc-{version}-linux-x86_64.tar.gz']
    for name in names:
        shutil.copy2(artifacts / name, release / name)
    server = ThreadingHTTPServer(('127.0.0.1', 0), partial(SimpleHTTPRequestHandler, directory=str(work)))
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    base = f'http://127.0.0.1:{server.server_port}'
    prefix = work / 'User Space' / 'RLC'
    try:
        if windows:
            env = dict(os.environ, RLC_SMOKE_BASE=base, RLC_SMOKE_VERSION=version, RLC_SMOKE_PREFIX=str(prefix))
            command = ['pwsh', '-NoProfile', '-Command', "$ErrorActionPreference='Stop'; & ([scriptblock]::Create((Invoke-WebRequest ($env:RLC_SMOKE_BASE+'/v'+$env:RLC_SMOKE_VERSION+'/rlc-install.ps1')).Content)) -Version $env:RLC_SMOKE_VERSION -ReleaseBaseUrl $env:RLC_SMOKE_BASE -Prefix $env:RLC_SMOKE_PREFIX"]
            run(command, env)
            binary = prefix / 'rlc.exe'
            integration = "if (!(Test-Path 'HKCU:\\Software\\Classes\\RLC.Media\\shell\\open\\command')) { throw 'Missing Open With' }; if (!(Test-Path ([Environment]::GetFolderPath('Programs')+'\\RLC\\RLC.lnk'))) { throw 'Missing Start menu shortcut' }"
            run(['pwsh', '-NoProfile', '-Command', integration])
        else:
            command = ['bash', '-o', 'pipefail', '-c', 'curl -fsSL "$1/v$2/rlc-install.sh" | sh -s -- --version "$2" --release-base-url "$1" --prefix "$3"', 'rlc-smoke', base, version, str(prefix)]
            run(command)
            binary = prefix / 'bin/rlc'
            assert (prefix / 'share/applications/io.github.raman118.rlc.desktop').is_file()
        run([str(binary), '--version'])
        run([str(binary), 'play', str(args.media.resolve()), '--headless', '--exit-at-eof'])
        sentinel = prefix / 'user-file.keep'
        sentinel.write_text('preserve unowned user data')
        if windows:
            run(['pwsh', '-NoProfile', '-File', str(root / 'install.ps1'), '-Uninstall', '-Prefix', str(prefix)])
            run(['pwsh', '-NoProfile', '-Command', "if (Test-Path 'HKCU:\\Software\\Classes\\RLC.Media\\shell\\open\\command') { throw 'Open With remains' }; if (Test-Path ([Environment]::GetFolderPath('Programs')+'\\RLC\\RLC.lnk')) { throw 'Start menu shortcut remains' }"])
        else:
            run([str(prefix / 'bin/rlc-uninstall')])
            assert not (prefix / 'share/applications/io.github.raman118.rlc.desktop').exists()
        assert not binary.exists() and sentinel.read_text() == 'preserve unowned user data'
        # Tamper only with the fake release. A real one-liner must fail closed.
        (release / 'SHA256SUMS').write_text('0' * 64 + '  ' + names[-1] + '\n')
        run(command, env if windows else None, success=False)
        assert not binary.exists()
    finally:
        server.shutdown()
        server.server_close()
        worker.join()
