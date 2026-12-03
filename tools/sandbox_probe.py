#!/usr/bin/env python3
"""Check actual Linux sandbox denial properties without private-user data."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output', type=Path, default=Path('target/sandbox/denial.json'))
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix='rlc-sandbox-probe-') as temporary:
    base = Path(temporary)
    media = base / 'selected'
    media.write_bytes(b'selected read-only fixture')
    secret = base / 'private'
    secret.write_bytes(b'not mounted in child')
    worker = base / 'probe'
    worker.write_text('''#!/usr/bin/python3
import ctypes, errno, os, pathlib, resource, socket
assert os.getcwd() == '/'
assert not pathlib.Path(''' + repr(str(secret)) + ''').exists()
assert pathlib.Path('/media').read_bytes() == b'selected read-only fixture'
try: open('/media', 'wb')
except OSError: pass
else: raise RuntimeError('selected media was writable')
try: socket.socket(socket.AF_INET, socket.SOCK_STREAM)
except OSError as e: assert e.errno == errno.EPERM
else: raise RuntimeError('Internet socket was allowed')
try: socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
except OSError as e: assert e.errno == errno.EPERM
else: raise RuntimeError('host abstract Unix socket access was allowed')
try: os.fork()
except OSError as e: assert e.errno == errno.EPERM
else: raise RuntimeError('new process was allowed')
status = pathlib.Path('/proc/self/status').read_text()
assert 'NoNewPrivs:\\t1' in status
assert resource.getrlimit(resource.RLIMIT_AS)[0] == 1073741824
print('read-only file, hidden host data, socket/fork denial and resource limits verified')
''')
    worker.chmod(0o755)
    subprocess.run(['python3', str(root / 'tools/sandbox_decode.py'), str(media), '--worker', str(worker), '--output', str(args.output)], check=True, timeout=20)
    assert media.read_bytes() == b'selected read-only fixture'
result = json.loads(args.output.read_text())
assert result['exit_code'] == 0 and result['seccomp_allowlist']
