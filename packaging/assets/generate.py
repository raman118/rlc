#!/usr/bin/env python3
"""Export the original SVG using librsvg/ImageMagick; no downloaded artwork."""
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parent
APP_ID = 'io.github.raman118.rlc'
SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]


def main():
    icons = ROOT / 'icons'
    icons.mkdir(exist_ok=True)
    for size in SIZES:
        subprocess.run(['rsvg-convert', '-w', str(size), '-h', str(size),
                        '-o', str(icons / f'{size}.png'), str(ROOT / f'{APP_ID}.svg')], check=True)
    (ROOT / f'{APP_ID}.png').write_bytes((icons / '256.png').read_bytes())
    subprocess.run(['magick', str(icons / '32.png'), '-depth', '8',
                    'rgba:' + str(ROOT / 'rlc-32.rgba')], check=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    data = []
    for size in sizes:
        if size == 256:
            data.append((icons / f'{size}.png').read_bytes())
            continue
        # DIB entries keep installer/resource compilers compatible; 256px uses PNG.
        raw = subprocess.check_output(['magick', str(icons / f'{size}.png'), '-depth', '8', 'rgba:-'])
        bitmap = bytearray()
        mask = bytearray()
        for y in reversed(range(size)):
            row = raw[y*size*4:(y+1)*size*4]
            for x in range(size):
                r,g,b,a = row[x*4:x*4+4]
                bitmap.extend([b,g,r,a])
            bits = bytearray(((size+31)//32)*4)
            for x in range(size):
                if row[x*4+3] == 0:
                    bits[x//8] |= 1 << (7-x%8)
            mask.extend(bits)
        dib = struct.pack('<IiiHHIIiiII', 40, size, size*2, 1, 32, 0, len(bitmap), 0, 0, 0, 0)
        data.append(dib + bitmap + mask)
    header = struct.pack('<HHH', 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries = []
    for size, png in zip(sizes, data):
        entries.append(struct.pack('<BBBBHHII', size % 256, size % 256, 0, 0, 1, 32, len(png), offset))
        offset += len(png)
    (ROOT / 'rlc.ico').write_bytes(header + b''.join(entries) + b''.join(data))
    icns = []
    for tag, size in [('icp4',16),('icp5',32),('icp6',64),('ic07',128),('ic08',256),('ic09',512),('ic10',1024)]:
        png = (icons / f'{size}.png').read_bytes()
        icns.append(tag.encode() + struct.pack('>I', len(png) + 8) + png)
    payload = b''.join(icns)
    (ROOT / 'rlc.icns').write_bytes(b'icns' + struct.pack('>I', len(payload) + 8) + payload)
    print('Exported SVG-derived PNG, RGBA, ICO and ICNS assets')


if __name__ == '__main__':
    main()
