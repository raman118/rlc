#!/usr/bin/env python3
"""Hyprland-only native/XWayland move and fractional-scale playback evidence."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
parser.add_argument('--binary', type=Path, default=Path('target/debug/rlc'))
parser.add_argument('--output', type=Path, default=Path('target/desktop-matrix'))
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)

def hypr(*args):
    return subprocess.check_output(['hyprctl', *args], text=True, timeout=5)

def monitor_rule(values):
    return 'hl.monitor({' + ', '.join(key + ' = ' + json.dumps(value) for key, value in values.items()) + '})'

def move_window(window, destination):
    hypr('eval', 'hl.dispatch(hl.dsp.window.move({ window = ' + json.dumps('address:' + window['address']) + ', monitor = ' + json.dumps(destination['name']) + ', follow = true }))')

def own_window(pid):
    return next((c for c in json.loads(hypr('clients', '-j')) if c['pid'] == pid), None)

monitors = json.loads(hypr('monitors', '-j'))
assert any(m['refreshRate'] >= 140 for m in monitors), '144 Hz monitor required'
assert any(55 <= m['refreshRate'] <= 65 for m in monitors), '60 Hz monitor required'
assert len(monitors) >= 2, 'two connected monitors required'
monitor = next(m for m in monitors if m['refreshRate'] >= 140)
original = {'output': monitor['name'], 'mode': f"{monitor['width']}x{monitor['height']}@{monitor['refreshRate']}", 'position': f"{monitor['x']}x{monitor['y']}", 'scale': monitor['scale']}
report = {'monitors': [{k: m[k] for k in ('name', 'width', 'height', 'refreshRate', 'scale')} for m in monitors], 'checks': [], 'restored': False}
try:
    for backend in ('wayland', 'x11'):
        env = dict(os.environ, RUST_LOG='info', RLC_GPU_NAME='intel')
        env.pop('DISPLAY' if backend == 'wayland' else 'WAYLAND_DISPLAY', None)
        for key in ('XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME'):
            directory = args.output.resolve() / backend / key
            directory.mkdir(parents=True, exist_ok=True)
            env[key] = str(directory)
        with (args.output / f'{backend}.log').open('w') as log:
            child = subprocess.Popen([str(args.binary.resolve()), 'play', str(args.media.resolve()), '--exit-at-eof'], env=env, stdout=log, stderr=log)
            try:
                deadline = time.monotonic() + 8
                window = None
                while child.poll() is None and time.monotonic() < deadline:
                    window = own_window(child.pid)
                    if window: break
                    time.sleep(0.1)
                assert window, f'no {backend} window; inspect playback log'
                assert bool(window['xwayland']) == (backend == 'x11')
                check = {'backend': backend, 'xwayland': window['xwayland'], 'moves': []}
                for destination in monitors:
                    move_window(window, destination)
                    time.sleep(0.25)
                    moved = own_window(child.pid)
                    assert moved and moved['monitor'] == destination['id']
                    check['moves'].append({'monitor': destination['name'], 'size': moved['size']})
                scaled = dict(original, scale=1.25)
                hypr('eval', monitor_rule(scaled))
                move_window(window, monitor)
                time.sleep(0.5)
                current = next(m for m in json.loads(hypr('monitors', '-j')) if m['name'] == monitor['name'])
                assert current['scale'] == 1.25
                check['fractional_scale'] = current['scale']
                child.wait(timeout=20)
                assert child.returncode == 0
                assert 'playback reached EOF' in (args.output / f'{backend}.log').read_text()
                check['exit_code'] = child.returncode
                report['checks'].append(check)
                hypr('eval', monitor_rule(original))
            finally:
                if child.poll() is None:
                    child.kill(); child.wait()
finally:
    # Runtime-only monitor rule; restore exact original mode/position/scale.
    hypr('eval', monitor_rule(original))
    restored = next(m for m in json.loads(hypr('monitors', '-j')) if m['name'] == monitor['name'])
    report['restored'] = restored['scale'] == original['scale'] and restored['x'] == monitor['x'] and restored['y'] == monitor['y']
    (args.output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
    assert report['restored'], 'monitor state did not restore'
print(json.dumps(report, indent=2))
