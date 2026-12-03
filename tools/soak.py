#!/usr/bin/env python3
"""Observe a full local-file window playback with a deadline and RSS samples."""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('file', type=Path)
parser.add_argument('--headless', action='store_true', help='bounded decode/EOF soak without a window')
parser.add_argument('--binary', type=Path, default=Path('target/release/rlc'))
parser.add_argument('--config', type=Path, default=Path('tools/benchmark.toml'))
parser.add_argument('--output', type=Path, default=Path('target/soak'))
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
duration = float(json.loads(subprocess.check_output(['ffprobe', '-v', 'error', '-show_entries', 'format=duration', '-of', 'json', str(args.file)]))['format']['duration'])
env = os.environ.copy()
for key in ['XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME']:
    directory = args.output.resolve() / key
    directory.mkdir(exist_ok=True)
    env[key] = str(directory)
env['RUST_LOG'] = 'rlc=info'
samples = []
start = time.monotonic()
with (args.output / 'playback.log').open('w') as log:
    command = [str(args.binary.resolve()), 'play', str(args.file.resolve()), '--exit-at-eof', '--config', str(args.config.resolve())]
    if args.headless:
        command.append('--headless')
    process = subprocess.Popen(command,
                               stdout=log, stderr=subprocess.STDOUT, env=env, start_new_session=True)
    while True:
        pid, status, usage = os.wait4(process.pid, os.WNOHANG)
        if pid:
            process.returncode = os.waitstatus_to_exitcode(status)
            break
        elapsed = time.monotonic() - start
        if elapsed > duration + 30:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            break
        try:
            status = Path(f'/proc/{process.pid}/status').read_text()
            rss = re.search(r'VmRSS:\s*(\d+) kB', status)
            if rss:
                samples.append({'second': round(elapsed, 2), 'rss_kib': int(rss.group(1))})
        except OSError:
            pass
        time.sleep(1)
text = (args.output / 'playback.log').read_text()
elapsed = time.monotonic() - start
report = {'duration_s': duration, 'elapsed_s': round(elapsed, 2),
          'exit_code': process.returncode, 'eof': 'playback reached EOF' in text,
          'samples': samples, 'peak_rss_kib': max((s['rss_kib'] for s in samples), default=0),
          'max_rss_kib': usage.ru_maxrss, 'cpu_user_s': usage.ru_utime,
          'cpu_system_s': usage.ru_stime,
          'cpu_percent_one_core': round(100 * (usage.ru_utime + usage.ru_stime) / elapsed, 2),
          'max_abs_logged_drift_us': max((abs(int(v)) for v in re.findall(r'drift_us=(-?\d+)', text)), default=None),
          'final_metrics': text.splitlines()[-1:]}
(args.output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps({k: v for k, v in report.items() if k != 'samples'}))
raise SystemExit(0 if process.returncode == 0 and report['eof'] else 1)
