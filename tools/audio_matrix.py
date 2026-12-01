#!/usr/bin/env python3
"""Controlled silent PipeWire/null-sink switch/removal checks; restore resources."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('media', type=Path)
parser.add_argument('--binary', type=Path, default=Path('target/debug/rlc'))
parser.add_argument('--output', type=Path, default=Path('target/audio-matrix'))
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)

def pactl(*args):
    return subprocess.check_output(['pactl', *args], text=True, timeout=10).strip()

original = pactl('get-default-sink')
modules = []
report = {'checks': [], 'default_sink_unchanged': False}
try:
    for suffix in ('a', 'b'):
        modules.append(pactl('load-module', 'module-null-sink', 'sink_name=rlc_release_' + suffix, 'sink_properties=device.description=RLCRelease' + suffix.upper()))
    alsa = args.output.resolve() / 'alsa.conf'
    alsa.write_text('pcm.!default { type pipewire }\nctl.!default { type pipewire }\n')
    for backend in ('PipeWire', 'ALSA'):
        env = dict(os.environ, RLC_AUDIO_HOST=backend, RUST_LOG='rlc_player=info,rlc=info', ALSA_CONFIG_PATH=str(alsa))
        for key in ('XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_CACHE_HOME'):
            path = args.output.resolve() / key
            path.mkdir(exist_ok=True); env[key] = str(path)
        with (args.output / (backend + '.log')).open('w') as log:
            child = subprocess.Popen([str(args.binary.resolve()), 'play', str(args.media.resolve()), '--headless', '--exit-at-eof'], env=env, stdout=log, stderr=log)
            try:
                deadline = time.monotonic() + 5
                stream = None
                while child.poll() is None and time.monotonic() < deadline:
                    nodes = json.loads(subprocess.check_output(['pw-dump'], text=True, timeout=5))
                    clients = {str(node.get('info', {}).get('props', {}).get('object.serial')) for node in nodes if str(node.get('info', {}).get('props', {}).get('application.process.id', '')) == str(child.pid)}
                    streams = json.loads(pactl('-f', 'json', 'list', 'sink-inputs'))
                    stream = next((s for s in streams if str(s.get('properties', {}).get('application.process.id', '')) == str(child.pid) or s.get('properties', {}).get('node.group') == 'cpal-' + str(child.pid) or str(s.get('client')) in clients), None)
                    if stream: break
                    time.sleep(0.1)
                assert stream, f'no live {backend} callback stream; see log'
                moves = []
                for target in ('rlc_release_a', 'rlc_release_b'):
                    pactl('move-sink-input', str(stream['index']), target)
                    time.sleep(0.25)
                    current = next(s for s in json.loads(pactl('-f', 'json', 'list', 'sink-inputs')) if s['index'] == stream['index'])
                    sink = next(s for s in json.loads(pactl('-f', 'json', 'list', 'sinks')) if s['name'] == target)
                    assert current['sink'] == sink['index']
                    moves.append(target)
                # Remove the currently selected endpoint, then require clean EOF
                # after server rerouting. The fixture is silent on every endpoint.
                pactl('unload-module', modules[1]); modules[1] = ''
                child.wait(timeout=20)
                text = (args.output / (backend + '.log')).read_text()
                assert child.returncode == 0 and 'Headless playback reached EOF' in text
                report['checks'].append({'backend': backend, 'stream_observed': True, 'switches': moves, 'active_endpoint_removed': True, 'exit_code': child.returncode})
                modules[1] = pactl('load-module', 'module-null-sink', 'sink_name=rlc_release_b', 'sink_properties=device.description=RLCReleaseB')
            finally:
                if child.poll() is None: child.kill(); child.wait()
finally:
    for module in reversed(modules):
        if module: pactl('unload-module', module)
    report['default_sink_unchanged'] = pactl('get-default-sink') == original
    (args.output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
    assert report['default_sink_unchanged']
print(json.dumps(report, indent=2))
