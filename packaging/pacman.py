"""Create a native Pacman binary package from the reviewed Linux payload."""
import gzip
from pathlib import Path
import shutil
import subprocess
import time
from distribute import WORK, fresh, version


def dependencies(glibc, gcc):
    return [f'glibc>={glibc}', f'gcc-libs>={gcc}', 'alsa-lib', 'libx11', 'libxcb',
            'libxcursor', 'libxi', 'libxkbcommon', 'libxkbcommon-x11', 'wayland',
            'libglvnd', 'vulkan-icd-loader', 'fontconfig', 'ttf-dejavu',
            'desktop-file-utils', 'hicolor-icon-theme', 'bubblewrap']


def build(stage, output, glibc, gcc):
    root = fresh(WORK / 'pacman-root')
    shutil.copytree(stage / 'usr', root / 'usr')
    size = sum(p.stat().st_size for p in root.rglob('*') if p.is_file())
    metadata = [
        'pkgname = rlc-bin', f'pkgbase = rlc-bin', f'pkgver = {version()}-1',
        'pkgdesc = Rust desktop media player (prebuilt binary)',
        'url = https://github.com/raman118/rlc', f'builddate = {int(time.time())}',
        'packager = RLC contributors', f'size = {size}', 'arch = x86_64',
        'license = LGPL-2.1-or-later', 'provides = rlc', 'conflict = rlc',
        *['depend = ' + value for value in dependencies(glibc, gcc)],
    ]
    (root / '.PKGINFO').write_text('\n'.join(metadata) + '\n')
    manifest = subprocess.check_output([
        'bsdtar', '--format', 'mtree',
        '--options', '!all,use-set,type,uid,gid,mode,time,size,sha256,link',
        '--uid', '0', '--gid', '0', '-cf', '-', '-C', str(root), '.PKGINFO', 'usr',
    ])
    (root / '.MTREE').write_bytes(gzip.compress(manifest, mtime=0))
    artifact = output / f'rlc-bin-{version()}-1-x86_64.pkg.tar.zst'
    subprocess.run(['bsdtar', '--zstd', '--uid', '0', '--gid', '0', '-cf', str(artifact.resolve()),
                    '-C', str(root), '.PKGINFO', '.MTREE', 'usr'], check=True)
    return artifact
