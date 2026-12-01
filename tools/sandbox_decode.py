#!/usr/bin/env python3
"""Linux isolated decode harness; SEC-02 stays open until full Player IPC exists."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import signal
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
parser.add_argument('--worker', type=Path, default=Path('target/debug/examples/audit_decode'))
parser.add_argument('--native-library-dir', type=Path)
parser.add_argument('--output', type=Path, default=Path('target/sandbox/results.json'))
args = parser.parse_args()
if platform.system() != 'Linux':
    parser.error('Linux namespace profile only; Windows/macOS are not claimed sandboxed')
for executable in ('bwrap', 'prlimit'):
    if not shutil.which(executable):
        parser.error(executable + ' is required; refusing unsandboxed fallback')
worker = args.worker.resolve(strict=True)
args.output.parent.mkdir(parents=True, exist_ok=True)
with args.media.open('rb') as media, tempfile.TemporaryFile() as log:
    if not __import__('stat').S_ISREG(os.fstat(media.fileno()).st_mode):
        parser.error('media must be a regular file')
    command = ['prlimit', '--as=1073741824', '--cpu=10', '--nofile=64', '--fsize=1048576', '--',
               'bwrap', '--unshare-all', '--new-session', '--die-with-parent', '--clearenv',
               '--ro-bind', '/usr', '/usr', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib64', '/lib64',
               '--proc', '/proc', '--dev', '/dev', '--tmpfs', '/tmp',
               '--ro-bind', str(worker), '/worker', '--ro-bind', f'/proc/self/fd/{media.fileno()}', '/media',
               '--setenv', 'PATH', '/usr/bin', '--setenv', 'LANG', 'C']
    if args.native_library_dir:
        command += ['--ro-bind', str(args.native_library_dir.resolve(strict=True)), '/native', '--setenv', 'LD_LIBRARY_PATH', '/native']
    command += ['/worker', '/media']
    started = time.monotonic()
    process = subprocess.Popen(command, pass_fds=(media.fileno(),), stdout=log, stderr=log, start_new_session=True)
    timed_out = False
    try:
        process.wait(timeout=15)
    except subprocess.TimeoutExpired:
        timed_out = True
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
    log.seek(0)
    result = {'exit_code': process.returncode, 'timed_out': timed_out,
              'elapsed_s': time.monotonic() - started, 'memory_limit_bytes': 1073741824,
              'profile': 'Linux namespaces; read-only selected media/runtime; no network namespace access',
              'production_player_isolated': False, 'sec02_closed': False,
              'log': log.read(1048576).decode(errors='replace')}
    args.output.write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({key: value for key, value in result.items() if key != 'log'}))
    raise SystemExit(0 if process.returncode == 0 and not timed_out else 1)
