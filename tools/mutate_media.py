#!/usr/bin/env python3
"""Deterministic, process-isolated malformed-media tests (Linux). Not a sandbox."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import resource
import subprocess
import time


def limits():
    resource.setrlimit(resource.RLIMIT_AS, (2 * 1024**3, 2 * 1024**3))
    resource.setrlimit(resource.RLIMIT_CPU, (3, 3))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--decoder', type=Path, default=Path('target/debug/examples/audit_decode'))
    parser.add_argument('--cases', type=int, default=200)
    parser.add_argument('--output', type=Path, default=Path('target/mutation'))
    parser.add_argument('seeds', type=Path, nargs='+')
    args = parser.parse_args()
    if not 1 <= args.cases <= 10000:
        parser.error('--cases must be 1..10000')
    args.output.mkdir(parents=True, exist_ok=True)
    seeds = [p.read_bytes() for p in args.seeds]
    rng = random.Random(0x524C43)
    failures = []
    accepted = rejected = 0
    started = time.monotonic()
    for i in range(args.cases):
        data = bytearray(seeds[i % len(seeds)])
        if i % 4 == 0:
            data = data[:rng.randrange(len(data) + 1)]
        elif i % 4 == 1:
            for _ in range(rng.randrange(1, 20)):
                if data:
                    data[rng.randrange(len(data))] = rng.randrange(256)
        elif i % 4 == 2:
            start = rng.randrange(len(data) + 1)
            data[start:start + 32] = bytes([rng.choice([0, 255, 127, 128])]) * 32
        # Every fourth case remains valid to ensure successful decode is exercised.
        path = args.output / f'case-{i:04d}.bin'
        path.write_bytes(data)
        try:
            result = subprocess.run([str(args.decoder.resolve()), str(path.resolve())],
                                    capture_output=True, timeout=5, preexec_fn=limits)
            code = result.returncode
            if code == 0:
                accepted += 1
            elif code == 1:
                rejected += 1
            else:
                failures.append({'case': i, 'exit_code': code})
        except subprocess.TimeoutExpired:
            failures.append({'case': i, 'timeout': True})
    report = {'seed': '0x524C43', 'cases': args.cases, 'accepted': accepted, 'rejected': rejected,
              'failures': failures, 'seconds': round(time.monotonic() - started, 3),
              'seed_sha256': [hashlib.sha256(s).hexdigest() for s in seeds]}
    (args.output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report), flush=True)
    return bool(failures)

if __name__ == '__main__':
    raise SystemExit(main())
