#!/usr/bin/env python3
"""Linux isolated decode harness; SEC-02 stays open until full Player IPC exists."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import signal
import struct
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
parser.add_argument('--worker', type=Path, default=Path('target/debug/examples/audit_decode'))
parser.add_argument('--native-library-dir', type=Path)
parser.add_argument('--output', type=Path, default=Path('target/sandbox/results.json'))
args = parser.parse_args()
if platform.system() != 'Linux' or platform.machine().lower() not in {'x86_64', 'amd64'}:
    parser.error('Linux x86_64 namespace profile only; other platforms are not claimed sandboxed')
for executable in ('bwrap', 'prlimit'):
    if not shutil.which(executable):
        parser.error(executable + ' is required; refusing unsandboxed fallback')
worker = args.worker.resolve(strict=True)
args.output.parent.mkdir(parents=True, exist_ok=True)
# Linux x86_64 syscall ABI. Deny new processes, ptrace, namespace changes,
# mount/keyring/BPF operations and non-Unix sockets; retain decode/runtime I/O.
allowed = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
           17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 32, 33, 35, 39,
           48, 51, 52, 53, 54, 55, 59, 60, 61, 63, 72,
           74, 75, 77, 78, 79, 89, 97, 99, 102, 104, 107, 108, 110, 131,
           137, 138, 140, 141, 143, 145, 146, 147, 157, 158, 186, 202,
           203, 204, 217, 218, 228, 229, 230, 231, 232, 233, 247, 257, 262,
           267, 269, 270, 271, 273, 281, 290, 291, 292, 293, 302, 309,
           318, 324, 332, 334, 436]
# struct sock_filter: load arch; kill wrong architecture; load syscall number.
filters = [(0x20, 0, 0, 4), (0x15, 1, 0, 0xc000003e), (0x06, 0, 0, 0x80000000),
           (0x20, 0, 0, 0)]
# No socket creation or outbound socket calls, including abstract AF_UNIX.
for number in allowed:
    filters += [(0x15, 0, 1, number), (0x06, 0, 0, 0x7fff0000)]
filters += [(0x06, 0, 0, 0x00050001)]
with args.media.open('rb') as media, tempfile.TemporaryFile() as log, tempfile.TemporaryFile() as policy:
    policy.write(b''.join(struct.pack('<HBBI', *instruction) for instruction in filters))
    policy.seek(0)
    if not __import__('stat').S_ISREG(os.fstat(media.fileno()).st_mode):
        parser.error('media must be a regular file')
    # Keep the host network namespace: some CI kernels forbid configuring loopback
    # in a new one. Seccomp denies socket creation and outbound socket calls;
    # no host socket descriptors are supplied to the child.
    command = ['prlimit', '--as=1073741824', '--cpu=10', '--nofile=64', '--fsize=1048576', '--',
               'bwrap', '--unshare-user', '--unshare-pid', '--unshare-ipc', '--unshare-uts',
               '--unshare-cgroup', '--new-session', '--die-with-parent', '--clearenv',
               '--cap-drop', 'ALL', '--chdir', '/', '--seccomp', str(policy.fileno()),
               '--ro-bind', '/usr', '/usr', '--symlink', 'usr/lib', '/lib', '--symlink', 'usr/lib64', '/lib64',
               '--proc', '/proc', '--dev', '/dev', '--tmpfs', '/tmp',
               '--ro-bind', str(worker), '/worker', '--ro-bind', f'/proc/self/fd/{media.fileno()}', '/media',
               '--setenv', 'PATH', '/usr/bin', '--setenv', 'LANG', 'C']
    if args.native_library_dir:
        command += ['--ro-bind', str(args.native_library_dir.resolve(strict=True)), '/native', '--setenv', 'LD_LIBRARY_PATH', '/native']
    command += ['/worker', '/media']
    started = time.monotonic()
    process = subprocess.Popen(command, pass_fds=(media.fileno(), policy.fileno()), stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    timed_out = False
    unreaped = False
    try:
        process.wait(timeout=15)
    except subprocess.TimeoutExpired:
        timed_out = True
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            # An uninterruptible kernel I/O task may not reap until I/O returns.
            # Report that limitation rather than hanging the supervising process.
            unreaped = True
    log.seek(0)
    result = {'exit_code': process.returncode, 'timed_out': timed_out,
              'unreaped_after_kill': unreaped, 'elapsed_s': time.monotonic() - started, 'memory_limit_bytes': 1073741824,
              'profile': 'Linux user/pid/ipc/uts/cgroup namespaces; read-only selected media/runtime; socket creation/outbound calls denied by seccomp',
              'seccomp_allowlist': True, 'production_player_isolated': False, 'sec02_closed': False,
              'log': log.read(1048576).decode(errors='replace')}
    args.output.write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps({key: value for key, value in result.items() if key != 'log'}))
    raise SystemExit(0 if process.returncode == 0 and not timed_out else 1)
