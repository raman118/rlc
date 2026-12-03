#!/usr/bin/env python3
"""Exercise the Linux shell installer against CI-built artifacts."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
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
output = root / 'target/distribution/installer-smoke'
output.mkdir(parents=True, exist_ok=True)
checks = []


def run(command, success=True):
    result = subprocess.run(command, capture_output=True, text=True, timeout=120)
    (output / f'{len(checks)}.log').write_text(result.stdout + result.stderr)
    checks.append({'command': command, 'exit_code': result.returncode})
    (output / 'results.json').write_text(json.dumps(checks, indent=2) + '\n')
    if (result.returncode == 0) != success:
        raise RuntimeError('installer smoke command failed; see evidence logs')


with tempfile.TemporaryDirectory(prefix='rlc-network-smoke-') as temporary:
    work = Path(temporary)
    release = work / ('v' + version)
    release.mkdir()
    names = ['SHA256SUMS', 'rlc-install.sh', f'rlc-{version}-linux-x86_64.tar.gz']
    for name in names:
        shutil.copy2(artifacts / name, release / name)
    server = ThreadingHTTPServer(('127.0.0.1', 0), partial(SimpleHTTPRequestHandler, directory=str(work)))
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    base = f'http://127.0.0.1:{server.server_port}'
    prefix = work / 'User Space' / 'RLC'
    try:
        command = ['bash', '-o', 'pipefail', '-c', 'curl -fsSL "$1/v$2/rlc-install.sh" | sh -s -- --version "$2" --release-base-url "$1" --prefix "$3"', 'rlc-smoke', base, version, str(prefix)]
        run(command)
        binary = prefix / 'bin/rlc'
        desktop = prefix / 'share/applications/io.github.raman118.rlc.desktop'
        assert desktop.is_file()
        run([str(binary), '--version'])
        run([str(binary), 'play', str(args.media.resolve()), '--headless', '--exit-at-eof'])
        sentinel = prefix / 'user-file.keep'
        sentinel.write_text('preserve unowned user data')
        run([str(prefix / 'bin/rlc-uninstall')])
        assert not desktop.exists()
        assert not binary.exists() and sentinel.read_text() == 'preserve unowned user data'
        # Tamper only with the fake release. A real one-liner must fail closed.
        (release / 'SHA256SUMS').write_text('0' * 64 + '  ' + names[-1] + '\n')
        run(command, success=False)
        assert not binary.exists()
    finally:
        server.shutdown()
        server.server_close()
        worker.join()
