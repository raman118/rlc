#!/usr/bin/env python3
"""Generate small deterministic compatibility fixtures; never release binaries."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('output', type=Path)
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
help_text = subprocess.check_output(['ffmpeg', '-hide_banner', '-h', 'full'], text=True, errors='replace', timeout=10)
vfr_sync = ['-fps_mode', 'vfr'] if '-fps_mode' in help_text else ['-vsync', 'vfr']
video = ['-f', 'lavfi', '-i', 'testsrc2=size=64x64:rate=10', '-frames:v', '6']
cases = {
    'nonzero-start.mkv': video + ['-vf', 'setpts=PTS+2/TB', '-c:v', 'ffv1'],
    'vfr.mkv': video + ['-vf', 'setpts=if(lt(N\\,3)\\,N/(10*TB)\\,(3/10+(N-3)/5)/TB)', *vfr_sync, '-c:v', 'ffv1'],
    'missing-pts.h264': video + ['-c:v', 'libx264', '-bf', '0', '-f', 'h264'],
    'channel-map.mkv': ['-f', 'lavfi', '-i', 'anullsrc=channel_layout=5.1:sample_rate=48000', '-t', '0.5', '-c:a', 'pcm_s16le'],
    'hdr.mkv': video + ['-c:v', 'libx265', '-x265-params', 'pools=1:frame-threads=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc', '-pix_fmt', 'yuv420p10le', '-color_primaries', 'bt2020', '-color_trc', 'smpte2084', '-colorspace', 'bt2020nc'],
}
manifest = []
for name, options in cases.items():
    path = args.output / name
    command = ['ffmpeg', '-v', 'error', '-y', *options, str(path)]
    subprocess.run(command, check=True, timeout=30)
    probe = json.loads(subprocess.check_output(['ffprobe', '-v', 'error', '-show_streams', '-show_packets', '-of', 'json', str(path)], timeout=30))
    if name == 'nonzero-start.mkv':
        assert float(probe['streams'][0]['start_time']) >= 2
    elif name == 'vfr.mkv':
        pts = [float(p['pts_time']) for p in probe['packets']]
        assert len({round(b - a, 3) for a, b in zip(pts, pts[1:])}) > 1
    elif name == 'missing-pts.h264':
        assert all('pts' not in p for p in probe['packets'])
    elif name == 'channel-map.mkv':
        assert probe['streams'][0]['channels'] == 6
    elif name == 'hdr.mkv':
        frames = json.loads(subprocess.check_output(['ffprobe', '-v', 'error', '-show_frames', '-select_streams', 'v', '-of', 'json', str(path)], timeout=30))['frames']
        assert frames and all(frame['color_transfer'] == 'smpte2084' for frame in frames)
    manifest.append({'file': name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest(), 'command': command, 'streams': probe['streams']})
(args.output / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
