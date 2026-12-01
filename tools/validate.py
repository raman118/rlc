#!/usr/bin/env python3
"""Fail-closed validation with bounded runtimes and machine-readable evidence."""
import argparse
import hashlib
import json
import os
import signal
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parent.parent

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'target/validation')
    parser.add_argument('--device', action='store_true', help='requires a working audio device')
    parser.add_argument('--stress', type=int, default=1, help='repeat queue/seek regression (1..100)')
    args = parser.parse_args()
    if not 1 <= args.stress <= 100:
        parser.error('--stress must be 1..100')
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    clang = ROOT / 'target/toolchain/usr/lib'
    if (clang / 'libclang.so').exists():
        env.setdefault('LIBCLANG_PATH', str(clang))
        env.setdefault('BINDGEN_EXTRA_CLANG_ARGS', '-resource-dir=' + str(clang / 'clang/23'))
    commands = [
        ['rustc', '-Vv'], ['cargo', '-V'],
        ['pkg-config', '--modversion', 'libavcodec', 'libavformat', 'libass'],
        ['ffmpeg', '-version'], ['git', 'rev-parse', 'HEAD'], ['git', 'diff', '--stat'],
        ['cargo', 'fmt', '--check'],
        ['cargo', 'clippy', '--locked', '--workspace', '--all-targets', '--', '-D', 'warnings'],
        ['cargo', 'test', '--locked', '--workspace'],
        ['cargo', 'clippy', '--locked', '--workspace', '--all-targets', '--features', 'vaapi,pipewire', '--', '-D', 'warnings'],
        ['cargo', 'test', '--locked', '--workspace', '--features', 'vaapi,pipewire'],
    ]
    commands += [['cargo', 'test', '--locked', '-p', 'rlc-player', '--test', 'sync']] * (args.stress - 1)
    if args.device:
        commands += [['cargo', 'test', '--locked', '-p', 'rlc-player', '--test', 'playback', '--', '--ignored', '--test-threads=1']]
    paths = subprocess.check_output(['git', 'ls-files', '-co', '--exclude-standard', '-z'], cwd=ROOT).split(b'\0')
    sources = {os.fsdecode(p): hashlib.sha256((ROOT / os.fsdecode(p)).read_bytes()).hexdigest()
               for p in sorted(set(paths)) if p and (ROOT / os.fsdecode(p)).is_file()}
    report = {'schema': 1, 'sources': sources, 'started_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
              'lock_sha256': hashlib.sha256((ROOT / 'Cargo.lock').read_bytes()).hexdigest(), 'checks': []}
    for index, command in enumerate(commands):
        start = time.monotonic()
        log = output / f'{index:02d}.log'
        with log.open('w') as stream:
            try:
                process = subprocess.Popen(command, cwd=ROOT, env=env, stdout=stream, stderr=subprocess.STDOUT,
                                           start_new_session=True)
                try:
                    code = process.wait(timeout=900)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait()
                    code = 124
            except OSError as error:
                stream.write(str(error))
                code = 127
        check = {'command': command, 'exit_code': code, 'seconds': round(time.monotonic()-start, 3),
                 'log': log.name, 'sha256': hashlib.sha256(log.read_bytes()).hexdigest()}
        report['checks'].append(check)
        report['passed'] = all(c['exit_code'] == 0 for c in report['checks'])
        (output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
        print(json.dumps(check), flush=True)
        if code:
            print(log.read_text()[-12000:], flush=True)
            return 1
    return 0

if __name__ == '__main__':
    raise SystemExit(main())
