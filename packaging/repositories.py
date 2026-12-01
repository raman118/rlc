#!/usr/bin/env python3
"""Stage local APT/DNF/Pacman repositories. Never host, upload or install them."""
import argparse
from datetime import datetime, timezone
import email.utils
import gzip
from pathlib import Path
import shutil
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from distribute import WORK, fresh, sha256


def sign(path, key, clear=False):
    command = ['gpg', '--batch', '--yes', '--local-user', key]
    if clear:
        command += ['--clearsign', '--output', str(path.with_name('InRelease'))]
    else:
        command += ['--armor', '--detach-sign', '--output', str(path) + '.asc']
    subprocess.run([*command, str(path)], check=True)


def apt(artifacts, output, key=None):
    pool = output / 'pool/main/r/rlc'
    pool.mkdir(parents=True)
    paragraphs = []
    packages = sorted(artifacts.glob('*.deb'))
    if not packages:
        raise ValueError('no DEB artifacts found')
    for package in packages:
        target = pool / package.name
        shutil.copy2(package, target)
        control = subprocess.check_output(['dpkg-deb', '--field', str(package)], text=True)
        paragraphs.append(control.rstrip() + '\n' + f'Filename: {target.relative_to(output).as_posix()}\nSize: {target.stat().st_size}\nSHA256: {sha256(target)}\n')
    suite = output / 'dists/stable'
    binary = suite / 'main/binary-amd64'
    binary.mkdir(parents=True)
    data = ('\n'.join(paragraphs) + '\n').encode()
    (binary / 'Packages').write_bytes(data)
    (binary / 'Packages.gz').write_bytes(gzip.compress(data, mtime=0))
    release = 'Origin: RLC\nLabel: RLC\nSuite: stable\nCodename: stable\nArchitectures: amd64\nComponents: main\n'
    release += 'Date: ' + email.utils.format_datetime(datetime.now(timezone.utc), usegmt=True) + '\nSHA256:\n'
    for path in sorted(binary.iterdir()):
        release += f' {sha256(path)} {path.stat().st_size} {path.relative_to(suite).as_posix()}\n'
    (suite / 'Release').write_text(release)
    if key:
        sign(suite / 'Release', key, clear=True)
        sign(suite / 'Release', key)
        (suite / 'Release.asc').rename(suite / 'Release.gpg')


def dnf(artifacts, output, key=None):
    packages = sorted(artifacts.glob('*.rpm'))
    if not packages:
        raise ValueError('no RPM artifacts found')
    for package in packages:
        shutil.copy2(package, output / package.name)
    subprocess.run(['createrepo_c', str(output)], check=True)
    if key:
        sign(output / 'repodata/repomd.xml', key)


def pacman(artifacts, output, key=None):
    packages = sorted(artifacts.glob('*.pkg.tar.zst'))
    if not packages:
        raise ValueError('no Pacman artifacts found')
    for package in packages:
        shutil.copy2(package, output / package.name)
        if key:
            subprocess.run(['gpg', '--batch', '--yes', '--local-user', key, '--detach-sign',
                            '--output', str(output / (package.name + '.sig')), str(output / package.name)], check=True)
    command = ['repo-add']
    if key:
        command += ['--sign', '--key', key]
    subprocess.run([*command, str(output / 'rlc.db.tar.gz'), *map(str, output.glob('*.pkg.tar.zst'))], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('kind', choices=['apt', 'dnf', 'pacman'])
    parser.add_argument('--artifacts', type=Path, default=WORK / 'artifacts')
    parser.add_argument('--sign-key', help='authorized GPG key; signing identity is never supplied by this tool')
    args = parser.parse_args()
    output = fresh(WORK / 'repositories' / args.kind)
    globals()[args.kind](args.artifacts.resolve(), output, args.sign_key)
    print(output)
    if not args.sign_key:
        print('UNSIGNED staging only. Configure reviewed signing and hosting before publication.')


if __name__ == '__main__':
    main()
