#!/usr/bin/env python3
"""Install a verified RLC binary archive per user; never compile or use sudo."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
from urllib.parse import urlsplit

APP_ID = 'io.github.raman118.rlc'
PRIVATE = Path('lib/rlc-desktop')
MANIFEST = PRIVATE / 'manifest.json'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def owned_path(prefix, relative):
    path = PurePosixPath(relative)
    if path.is_absolute() or not path.parts or '..' in path.parts or '\\' in relative:
        raise ValueError('invalid ownership path: ' + relative)
    target = prefix.joinpath(*path.parts)
    if not target.resolve().is_relative_to(prefix.resolve()):
        raise ValueError('ownership path escapes installation prefix')
    for part in [target, *target.parents]:
        if part == prefix:
            break
        if part.is_symlink():
            raise ValueError('refusing symlink in installation path: ' + str(part))
    return target


def read_manifest(prefix):
    path = owned_path(prefix, MANIFEST.as_posix())
    if not path.exists():
        return {}
    data = json.loads(path.read_text())
    if data.get('application') != APP_ID or data.get('schema') != 1:
        raise ValueError('unrecognized installation manifest')
    for name, digest in data['files'].items():
        owned_path(prefix, name)
        if not re.fullmatch('[a-f0-9]{64}', digest):
            raise ValueError('invalid ownership digest')
    return data['files']


def verify_archive(archive, checksums):
    matches = [line.split()[0] for line in checksums.read_text().splitlines()
               if len(line.split()) == 2 and line.split()[1].lstrip('*') == archive.name]
    if len(matches) != 1 or not re.fullmatch('[a-fA-F0-9]{64}', matches[0]) or sha(archive) != matches[0].lower():
        raise ValueError('archive checksum missing, ambiguous or mismatched')


def unpack(archive, destination):
    total = 0
    names = set()
    with tarfile.open(archive, 'r:gz') as bundle:
        for item in bundle:
            path = PurePosixPath(item.name)
            if path.is_absolute() or '..' in path.parts or not path.parts or path.parts[0] != 'usr' or '\\' in item.name:
                raise ValueError('unsafe archive path: ' + item.name)
            if not item.isdir() and not item.isfile():
                raise ValueError('links/devices are not allowed in an install archive')
            if item.name in names or len(names) >= 20000:
                raise ValueError('duplicate or excessive archive members')
            names.add(item.name)
            total += item.size
            if item.size > 256 * 1024**2 or total > 2 * 1024**3:
                raise ValueError('archive exceeds installation limits')
            target = destination.joinpath(*path.parts)
            if item.isdir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with bundle.extractfile(item) as source, target.open('xb') as output:
                    shutil.copyfileobj(source, output)
                target.chmod(0o755 if item.mode & 0o111 else 0o644)


def desktop_quote(value):
    replacements = {'\\': '\\\\\\\\', '"': '\\\\"', '$': '\\\\$', '`': '\\\\`', '%': '%%'}
    return '"' + ''.join(replacements.get(c, c) for c in value) + '"'


def wrapper(command):
    return '#!/bin/sh\nset -eu\nexec ' + ' '.join(shlex.quote(str(p)) for p in command) + ' "$@"\n'


def install(archive, checksums, prefix):
    verify_archive(archive, checksums)
    prefix = prefix.resolve()
    if any(c in str(prefix) for c in '\n\r='):
        raise ValueError('installation prefix must not contain newlines or =')
    prefix.mkdir(parents=True, exist_ok=True)
    previous = read_manifest(prefix)
    with tempfile.TemporaryDirectory(prefix='.rlc-install-', dir=prefix) as temporary:
        stage = Path(temporary) / 'new'
        payload = stage / PRIVATE / 'payload'
        unpack(archive, payload)
        launcher = payload / 'usr/bin/rlc'
        metadata = json.loads((payload / 'usr/share/doc/rlc/native-dependencies.json').read_text())
        required = tuple(map(int, metadata['minimum_glibc'].split('.')))
        libc, release = platform.libc_ver()
        if libc != 'glibc' or tuple(map(int, release.split('.'))) < required:
            raise ValueError('this build requires glibc >= ' + metadata['minimum_glibc'])
        # Verify loader/runtime compatibility before replacing an installed file.
        subprocess.run([str(launcher), '--version'], check=True, timeout=20)
        for name, text in {
            'bin/rlc': wrapper([prefix / PRIVATE / 'payload/usr/bin/rlc']),
            'bin/rlc-uninstall': wrapper(['python3', prefix / PRIVATE / 'installer.py', '--uninstall', '--prefix', prefix]),
        }.items():
            path = stage / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
            path.chmod(0o755)
        source = globals().get('_RLC_INSTALLER_SOURCE')
        (stage / PRIVATE / 'installer.py').write_text(source if source is not None else Path(__file__).read_text())
        desktop = (payload / 'usr/share/applications' / (APP_ID + '.desktop')).read_text()
        # GLib checks argv[0] before expanding %% in a prefix. Use a fixed shell
        # executable and pass media as positional args, never interpolate it.
        launch = 'exec ' + shlex.quote(str(prefix / 'bin/rlc')) + ' gui "$@"'
        desktop = re.sub(r'^Exec=.*$', lambda _: 'Exec=/bin/sh -c ' + desktop_quote(launch) + ' rlc %f', desktop, flags=re.M)
        desktop = re.sub(r'^TryExec=.*\n', '', desktop, flags=re.M)
        entry = stage / 'share/applications' / (APP_ID + '.desktop')
        entry.parent.mkdir(parents=True)
        entry.write_text(desktop)
        shutil.copytree(payload / 'usr/share/icons', stage / 'share/icons')
        files = {p.relative_to(stage).as_posix(): sha(p) for p in stage.rglob('*') if p.is_file()}
        for name in set(files) | set(previous):
            target = owned_path(prefix, name)
            if target.exists() and (name not in previous or not target.is_file() or sha(target) != previous[name]):
                raise ValueError('refusing to replace unowned or modified file: ' + str(target))
        manifest = stage / MANIFEST
        manifest.write_text(json.dumps({'schema': 1, 'application': APP_ID, 'files': files}, indent=2) + '\n')
        backup = Path(temporary) / 'backup'
        touched = []
        # Back up only owned files and replace atomically per file; rollback on error.
        try:
            for name in sorted(set(files) | set(previous) | {MANIFEST.as_posix()}):
                target = owned_path(prefix, name)
                if target.exists():
                    saved = backup / name
                    saved.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(target, saved)
                target.parent.mkdir(parents=True, exist_ok=True)
                touched.append(name)
                source = stage / name
                if source.exists():
                    os.replace(source, target)
                elif target.exists():
                    target.unlink()
        except BaseException:
            for name in reversed(touched):
                target = owned_path(prefix, name)
                saved = backup / name
                if saved.exists():
                    os.replace(saved, target)
                elif target.exists():
                    target.unlink()
            raise
    refresh(prefix)
    print('Installed RLC. Open RLC from your application launcher.')
    print('Uninstall: ' + str(prefix / 'bin/rlc-uninstall'))


def uninstall(prefix):
    prefix = prefix.resolve()
    files = read_manifest(prefix)
    if not files:
        raise ValueError('no RLC shell installation found at ' + str(prefix))
    preserved = []
    directories = set()
    for name, digest in files.items():
        target = owned_path(prefix, name)
        if target.is_file() and sha(target) == digest:
            target.unlink()
        elif target.exists():
            preserved.append(name)
        directories.update(p for p in target.parents if p != prefix and p.is_relative_to(prefix))
    owned_path(prefix, MANIFEST.as_posix()).unlink()
    for directory in sorted(directories, key=lambda p: len(p.parts), reverse=True):
        try:
            directory.rmdir()  # Never recursively remove an unowned directory.
        except OSError:
            pass
    refresh(prefix)
    print('RLC removed; configuration and unrelated files preserved.')
    if preserved:
        print('Modified files preserved: ' + ', '.join(preserved))


def refresh(prefix):
    executable = shutil.which('update-desktop-database')
    directory = prefix / 'share/applications'
    if executable and directory.is_dir():
        subprocess.run([executable, str(directory)], check=False, timeout=20)


def release_base_url(value):
    parsed = urlsplit(value)
    if parsed.username or parsed.password or parsed.query or parsed.fragment or not parsed.hostname:
        raise ValueError('invalid release base URL')
    if parsed.scheme != 'https' and not (parsed.scheme == 'http' and parsed.hostname in {'localhost', '127.0.0.1', '::1'}):
        raise ValueError('release downloads require HTTPS (HTTP allowed only for loopback CI)')
    return value.rstrip('/')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--prefix', type=Path, default=Path.home() / '.local')
    parser.add_argument('--archive', type=Path)
    parser.add_argument('--checksums', type=Path)
    parser.add_argument('--version', help='published numeric release version to download; never assumes latest exists')
    parser.add_argument('--release-base-url', default='https://github.com/raman118/rlc/releases/download', help='release server; HTTPS or loopback HTTP for CI')
    parser.add_argument('--uninstall', action='store_true')
    args = parser.parse_args()
    if sys.version_info < (3, 9):
        parser.error('Python 3.9 or later is required')
    if args.uninstall:
        uninstall(args.prefix)
        return
    if platform.system() != 'Linux' or platform.machine().lower() not in {'x86_64', 'amd64'}:
        parser.error('the shell installer currently supports glibc Linux x86_64 only')
    if args.archive:
        if not args.checksums or args.version:
            parser.error('--archive requires --checksums and cannot be combined with --version')
        install(args.archive.resolve(), args.checksums.resolve(), args.prefix)
    elif args.version and re.fullmatch(r'\d+\.\d+\.\d+', args.version):
        with tempfile.TemporaryDirectory(prefix='rlc-download-') as temporary:
            output = Path(temporary)
            name = 'rlc-' + args.version + '-linux-x86_64.tar.gz'
            base = release_base_url(args.release_base_url) + '/v' + args.version + '/'
            for file in [name, 'SHA256SUMS']:
                with urllib.request.urlopen(base + file, timeout=60) as source, (output / file).open('wb') as target:
                    shutil.copyfileobj(source, target)
            install(output / name, output / 'SHA256SUMS', args.prefix)
    else:
        parser.error('supply --archive FILE --checksums FILE, or --version for an existing published release')


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, subprocess.SubprocessError, tarfile.TarError, KeyError) as error:
        print('RLC installer: ' + str(error), file=sys.stderr)
        sys.exit(1)
