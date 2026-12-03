#!/usr/bin/env python3
"""Build local distribution artifacts. This tool never installs or publishes them."""
import argparse
import ctypes
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tarfile
import uuid
import zipfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / 'target/distribution'
APP_ID = 'io.github.raman118.rlc'
NAMESPACE = uuid.UUID('41d967e7-e678-51c8-9269-382db4561e7e')
EXTENSIONS = ['mp4', 'mkv', 'webm', 'mov', 'avi', 'mpeg', 'ts', 'mp3', 'flac', 'wav', 'ogg', 'aac', 'm4a', 'm3u', 'm3u8']
SYSTEM_ELF = re.compile(r'^(ld-linux|lib(c\.|m\.|dl\.|pthread\.|rt\.|resolv\.|util\.|nss_|gcc_s\.|stdc\+\+\.|asound\.|udev\.|GL|EGL|OpenGL|vulkan|drm\.|gbm\.|X11\.|Xau\.|Xdmcp\.|xcb|wayland|xkbcommon))')
SYSTEM_DLL = {'kernel32.dll', 'user32.dll', 'gdi32.dll', 'advapi32.dll', 'shell32.dll', 'ole32.dll', 'oleaut32.dll', 'ws2_32.dll', 'bcrypt.dll', 'ntdll.dll', 'secur32.dll', 'crypt32.dll', 'shlwapi.dll', 'comdlg32.dll', 'comctl32.dll', 'winmm.dll', 'version.dll', 'imm32.dll', 'dwmapi.dll', 'uxtheme.dll', 'setupapi.dll', 'cfgmgr32.dll', 'hid.dll', 'opengl32.dll', 'd3d11.dll', 'd3d12.dll', 'dxgi.dll', 'dwrite.dll', 'd2d1.dll', 'dcomp.dll', 'propsys.dll', 'avrt.dll', 'powrprof.dll', 'msvcrt.dll', 'ucrtbase.dll', 'msimg32.dll', 'winspool.drv', 'normaliz.dll', 'iphlpapi.dll', 'dnsapi.dll', 'psapi.dll', 'userenv.dll', 'netapi32.dll', 'winhttp.dll', 'wintrust.dll', 'wtsapi32.dll', 'dbghelp.dll', 'usp10.dll', 'shcore.dll', 'bcryptprimitives.dll', 'msasn1.dll', 'mfplat.dll', 'd3dcompiler_47.dll'}


def run(command, **kwargs):
    print('+', ' '.join(map(str, command)), flush=True)
    return subprocess.run(list(map(str, command)), check=True, **kwargs)


def version():
    import tomllib
    value = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
    if not re.fullmatch(r'\d+\.\d+\.\d+', value):
        raise ValueError('distribution requires a three-part numeric workspace version')
    return value


def sha256(path):
    h = hashlib.sha256()
    with Path(path).open('rb') as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest()


def fresh(path):
    path = path.resolve()
    if not path.is_relative_to(WORK.resolve()) or path == WORK.resolve():
        raise ValueError('generated staging directories must be below target/distribution')
    if path.exists():
        shutil.rmtree(path)
    path.mkdir(parents=True)
    return path


def copy(source, destination):
    destination = Path(destination)
    if not destination.resolve().is_relative_to(WORK.resolve()):
        raise ValueError('package copies must stay below target/distribution')
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, destination)


def licenses(destination, native):
    output = WORK / 'licenses'
    run(['python3', ROOT / 'tools/license_inventory.py', '--output', output, '--native-info', native / 'sources.json'])
    shutil.copytree(output, destination, dirs_exist_ok=True)
    copy(ROOT / 'LICENSE', destination / 'RLC-LICENSE.txt')
    copy(ROOT / 'packaging/SOURCE_OFFER.txt', destination / 'SOURCE_OFFER.txt')
    for item in json.loads((native / 'sources.json').read_text()).values():
        archive = WORK / 'downloads' / item['url'].rsplit('/', 1)[1]
        # Exact direct native source archives accompany every package; transitive
        # libraries/notices are also inventoried below and require release review.
        copy(archive, destination / 'sources' / archive.name)
    for name in ['ffmpeg-config.log', 'libass-config.log']:
        copy(native / name, destination / name)
    copy(ROOT / 'packaging/NATIVE-LICENSES.md', destination / 'NATIVE-LICENSES.md')


def require_lgpl(native):
    if not (native / 'sources.json').is_file():
        raise ValueError('build the pinned native prefix first (packaging/native/build.sh)')
    expected = json.loads((ROOT / 'packaging/native/sources.json').read_text())
    if json.loads((native / 'sources.json').read_text()) != expected:
        raise ValueError('native source manifest does not match the reviewed lock')
    candidates = list((native / 'lib').glob('libavutil.so*')) + list((native / 'lib').glob('libavutil*.dylib')) + list((native / 'bin').glob('avutil-*.dll'))
    if not candidates:
        raise ValueError('native avutil shared library is missing')
    # Query the actual linked native build, not the host ffmpeg CLI configuration.
    handle = ctypes.CDLL(str(candidates[0].resolve()))
    handle.avutil_license.restype = ctypes.c_char_p
    license_name = handle.avutil_license().decode()
    handle.avutil_configuration.restype = ctypes.c_char_p
    configuration = handle.avutil_configuration().decode()
    if not license_name.startswith('LGPL') or '--enable-gpl' in configuration or '--enable-nonfree' in configuration:
        raise ValueError(f'refusing non-LGPL FFmpeg build: {license_name}')
    return {'license': license_name, 'configuration': configuration}


def elf_dependencies(path, library_path=None):
    env = dict(os.environ)
    if library_path is not None:
        env['LD_LIBRARY_PATH'] = str(library_path.resolve())
    result = subprocess.run(['ldd', str(path)], text=True, capture_output=True, check=True, env=env)
    dependencies = []
    for line in result.stdout.splitlines():
        if 'not found' in line:
            raise ValueError(f'unresolved native dependency: {line.strip()}')
        match = re.search(r'^\s*(\S+)\s+=>\s+(/.*?)\s+\(', line)
        if match:
            dependencies.append((Path(match[1]).name, Path(match[2])))
    return dependencies


def bundle_elf(binary, destination, native):
    pending = [binary]
    seen = set()
    records = []
    while pending:
        for name, path in elf_dependencies(pending.pop(), native / 'lib'):
            if name in seen:
                continue
            seen.add(name)
            if name.startswith(('libavcodec.', 'libavformat.', 'libavutil.', 'libswscale.', 'libswresample.', 'libass.')) and not path.resolve().is_relative_to(native.resolve()):
                raise ValueError(f'refusing a host FFmpeg/libass library: {path}')
            if SYSTEM_ELF.match(name):
                records.append({'name': name, 'bundled': False})
                continue
            copy(path.resolve(), destination / name)
            records.append({'name': name, 'bundled': True, 'sha256': sha256(path)})
            pending.append(path)
    return records


def archive_tree(source, output):
    epoch = int(os.environ.get('SOURCE_DATE_EPOCH', subprocess.check_output(['git', 'log', '-1', '--format=%ct'], cwd=ROOT, text=True).strip()))
    with output.open('wb') as raw, gzip.GzipFile(filename='', mode='wb', fileobj=raw, mtime=epoch) as zipped, tarfile.open(fileobj=zipped, mode='w') as tar:
        for path in sorted(source.rglob('*')):
            info = tar.gettarinfo(str(path), arcname=str(path.relative_to(source)))
            info.uid = info.gid = 0
            info.uname = info.gname = ''
            info.mtime = epoch
            if path.is_file():
                with path.open('rb') as stream:
                    tar.addfile(info, stream)
            else:
                tar.addfile(info)


def glibc_requirement(paths):
    versions = []
    for path in paths:
        text = subprocess.check_output(['readelf', '--version-info', str(path)], text=True)
        versions += [tuple(map(int, v.split('.'))) for v in re.findall(r'GLIBC_(\d+\.\d+)', text)]
    return '.'.join(map(str, max(versions)))


def gcc_requirement(paths):
    required = 5
    # Highest GLIBCXX symbol versions introduced by each supported GCC major.
    thresholds = {22: 6, 23: 7, 24: 7, 25: 8, 26: 9, 27: 9, 28: 9, 29: 11, 30: 12, 31: 13, 32: 13, 33: 14, 34: 15, 35: 16}
    for path in paths:
        text = subprocess.check_output(['readelf', '--version-info', str(path)], text=True)
        for revision in map(int, re.findall(r'GLIBCXX_3\.4\.(\d+)', text)):
            if revision > max(thresholds):
                raise ValueError(f'unreviewed GLIBCXX symbol version: 3.4.{revision}')
            required = max(required, thresholds.get(revision, 5))
    return required


def deb(root, output, glibc, gcc=13):
    control = fresh(WORK / 'deb-control')
    size = sum(p.stat().st_size for p in root.rglob('*') if p.is_file()) // 1024
    (control / 'control').write_text(f'''Package: rlc
Version: {version()}
Section: video
Priority: optional
Architecture: amd64
Maintainer: RLC contributors <raman118@users.noreply.github.com>
Homepage: https://github.com/raman118/rlc
Installed-Size: {size}
Depends: libc6 (>= {glibc}), libstdc++6 (>= {gcc}), libgcc-s1, libasound2t64 | libasound2, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0, libegl1, libvulkan1, fontconfig-config, fonts-dejavu-core, desktop-file-utils, hicolor-icon-theme, bubblewrap
Description: Rust desktop media player
 Local audio/video playback, seeking and text subtitles.
''')
    archive_tree(control, WORK / 'control.tar.gz')
    archive_tree(root, WORK / 'data.tar.gz')
    # Standard Debian ar format, validated independently with dpkg-deb in CI.
    with output.open('wb') as stream:
        stream.write(b'!<arch>\n')
        for name, data in [('debian-binary', b'2.0\n'), ('control.tar.gz', (WORK / 'control.tar.gz').read_bytes()), ('data.tar.gz', (WORK / 'data.tar.gz').read_bytes())]:
            header = f'{name + "/":<16}{0:<12}{0:<6}{0:<6}{"100644":<8}{len(data):<10}`\n'
            stream.write(header.encode('ascii'))
            stream.write(data)
            if len(data) % 2:
                stream.write(b'\n')


def linux(args):
    native_info = require_lgpl(args.native)
    stage = fresh(WORK / 'linux-root')
    private = stage / 'usr/lib/rlc'
    copy(args.binary, private / 'rlc')
    records = bundle_elf(private / 'rlc', private / 'lib', args.native)
    glibc = glibc_requirement([private / 'rlc', *(private / 'lib').iterdir()])
    gcc = gcc_requirement([private / 'rlc', *(private / 'lib').iterdir()])
    launcher = stage / 'usr/bin/rlc'
    launcher.parent.mkdir(parents=True)
    launcher.write_text('''#!/bin/sh
set -eu
rlc_prefix=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
rlc_private="$rlc_prefix/lib/rlc"
export LD_LIBRARY_PATH="$rlc_private/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
exec "$rlc_private/rlc" "$@"
''')
    launcher.chmod(0o755)
    share = stage / 'usr/share'
    copy(ROOT / 'packaging/rlc.desktop', share / 'applications' / f'{APP_ID}.desktop')
    for size in ['scalable', *[f'{n}x{n}' for n in [16, 24, 32, 48, 64, 128, 256, 512]]]:
        suffix = 'svg' if size == 'scalable' else 'png'
        source = ROOT / f'packaging/assets/{APP_ID}.svg' if size == 'scalable' else ROOT / f'packaging/assets/icons/{size.split("x")[0]}.png'
        copy(source, share / 'icons/hicolor' / size / 'apps' / f'{APP_ID}.{suffix}')
    copy(ROOT / f'packaging/assets/{APP_ID}.metainfo.xml', share / 'metainfo' / f'{APP_ID}.metainfo.xml')
    licenses(share / 'doc/rlc/third-party', args.native)
    copy(ROOT / 'LICENSE', share / 'licenses/rlc/LICENSE')
    copy(ROOT / 'README.md', share / 'doc/rlc/README.md')
    (share / 'doc/rlc/native-dependencies.json').write_text(json.dumps(dict(ffmpeg=native_info, dependencies=records, minimum_glibc=glibc, minimum_gcc=gcc), indent=2) + '\n')
    output = WORK / 'artifacts'
    output.mkdir(exist_ok=True)
    name = f'rlc-{version()}-linux-x86_64'
    archive_tree(stage, output / f'{name}.tar.gz')
    deb(stage, output / f'{name}.deb', glibc, gcc)
    copy(share / "doc/rlc/native-dependencies.json", output / f"rlc-{version()}-linux-build.json")
    if args.pacman:
        from pacman import build
        build(stage, output, glibc, gcc)
    if args.rpm:
        rpm_root = fresh(WORK / 'rpm')
        for directory in ['BUILD', 'BUILDROOT', 'RPMS', 'SOURCES', 'SPECS', 'SRPMS', 'tmp']:
            (rpm_root / directory).mkdir()
        copy(output / f'{name}.tar.gz', rpm_root / 'SOURCES/payload.tar.gz')
        spec = (ROOT / 'packaging/linux/rlc.spec').read_text().replace('@VERSION@', version()).replace('@GLIBC@', glibc).replace('@GCC@', str(gcc))
        (rpm_root / 'SPECS/rlc.spec').write_text(spec)
        run(['rpmbuild', '-bb', '--define', f'_topdir {rpm_root}',
             '--define', f'_tmppath {rpm_root / "tmp"}', rpm_root / 'SPECS/rlc.spec'])
        for path in (rpm_root / 'RPMS').rglob('*.rpm'):
            copy(path, output / f'{name}.rpm')
    if args.appimagetool:
        appdir = fresh(WORK / 'RLC.AppDir')
        shutil.copytree(stage / 'usr', appdir / 'usr')
        copy(ROOT / 'packaging/linux/AppRun', appdir / 'AppRun')
        (appdir / 'AppRun').chmod(0o755)
        copy(ROOT / 'packaging/rlc.desktop', appdir / f'{APP_ID}.desktop')
        copy(ROOT / f'packaging/assets/{APP_ID}.png', appdir / f'{APP_ID}.png')
        copy(ROOT / f'packaging/assets/{APP_ID}.png', appdir / '.DirIcon')
        run([args.appimagetool, '--runtime-file', args.runtime, appdir, output / f'{name}.AppImage'], env=dict(os.environ, ARCH='x86_64', APPIMAGE_EXTRACT_AND_RUN='1'))
    print(stage)


def pe_dependencies(path, objdump):
    text = subprocess.check_output([str(objdump), '-p', str(path)], text=True)
    return re.findall(r'DLL Name:\s*(\S+)', text)


def bundle_pe(binary, destination, directories, objdump):
    pending = [binary]
    known = {}
    for directory in directories:
        for path in directory.glob('*.dll'):
            # Reviewed native FFmpeg/libass must win over system fallback DLLs.
            known.setdefault(path.name.lower(), path)
    seen = set()
    records = []
    while pending:
        for name in pe_dependencies(pending.pop(), objdump):
            key = name.lower()
            if key in seen:
                continue
            seen.add(key)
            if key in SYSTEM_DLL or key.startswith(('api-ms-', 'ext-ms-')):
                records.append({'name': name, 'bundled': False})
                continue
            source = known.get(key)
            if source is None:
                raise ValueError(f'non-system DLL is unresolved: {name}')
            copy(source, destination / name)
            records.append({'name': name, 'bundled': True, 'sha256': sha256(source)})
            pending.append(source)
    return records


def windows(args):
    dll_handles = []
    if os.name == 'nt':
        dll_handles = [os.add_dll_directory(str(p.resolve())) for p in [args.native / 'bin', args.dll_directory]]
    native_info = require_lgpl(args.native)
    stage = fresh(WORK / 'windows-portable')
    copy(args.binary, stage / 'rlc.exe')
    copy(args.launcher, stage / 'rlc-launcher.exe')
    records = bundle_pe(args.binary, stage, [args.native / 'bin', args.dll_directory], args.objdump)
    records += bundle_pe(args.launcher, stage, [args.native / 'bin', args.dll_directory], args.objdump)
    copy(ROOT / 'packaging/assets/rlc.ico', stage / 'rlc.ico')
    licenses(stage / 'licenses', args.native)
    sign_windows([p for p in stage.iterdir() if p.suffix.lower() in {'.exe', '.dll'}])
    (stage / 'native-dependencies.json').write_text(json.dumps(dict(ffmpeg=native_info, dependencies=records), indent=2) + '\n')
    output = WORK / 'artifacts'
    output.mkdir(exist_ok=True)
    name = f'rlc-{version()}-windows-x86_64'
    shutil.make_archive(str(output / f'{name}-portable'), 'zip', stage)
    from windows_installer import build_installers
    build_installers(stage, output, version(), args.makensis, args.wix)
    sign_windows([output / f'{name}-setup.exe', output / f'{name}.msi'])


def sign_windows(paths):
    provider = os.environ.get('RLC_WINDOWS_SIGN_PROVIDER')
    if provider:
        if provider != 'azure-managed-identity':
            raise ValueError('unsupported Windows signing provider; refusing silent unsigned fallback')
        vault = os.environ.get('RLC_AZURE_VAULT_URL')
        certificate = os.environ.get('RLC_AZURE_CERTIFICATE')
        if not vault or not certificate:
            raise ValueError('Azure signing requires a configured vault, certificate and runner managed identity')
        for path in paths:
            run(['AzureSignTool', 'sign', '-kvm', '-kvu', vault, '-kvc', certificate,
                 '-fd', 'sha256', '-tr', 'https://timestamp.digicert.com', '-td', 'sha256', path])
        return
    thumbprint = os.environ.get('RLC_WINDOWS_CERT_THUMBPRINT')
    if thumbprint:
        for path in paths:
            run([os.environ.get('RLC_SIGNTOOL', 'signtool.exe'), 'sign', '/sha1', thumbprint,
                 '/fd', 'SHA256', '/tr', os.environ.get('RLC_TIMESTAMP_URL', 'http://timestamp.digicert.com'),
                 '/td', 'SHA256', path])


def macho_dependencies(path):
    lines = subprocess.check_output(['otool', '-L', str(path)], text=True).splitlines()[1:]
    return [line.strip().split(' (compatibility version')[0] for line in lines]


def bundle_macho(binary, destination, search=()):
    pending = [(binary, binary)]
    copied = {}
    records = []
    while pending:
        target, original = pending.pop()
        rpaths = re.findall(r'cmd LC_RPATH\s+cmdsize \d+\s+path (.*?) \(offset',
                            subprocess.check_output(['otool', '-l', str(original)], text=True))
        # Process IDs are not dependencies; otool -L includes a dylib's own ID.
        for name in macho_dependencies(target):
            if name.startswith(('/System/Library/', '/usr/lib/')) or (target.parent == destination and name == f'@rpath/{target.name}'):
                continue
            if name.startswith('@loader_path/') and (original.parent / name.removeprefix('@loader_path/')).exists():
                source = (original.parent / name.removeprefix('@loader_path/')).resolve()
            elif name.startswith('@rpath/'):
                directories = [original.parent, *search]
                directories += [Path(p.replace('@loader_path', str(original.parent)).replace('@executable_path', str(binary.parent))) for p in rpaths]
                source = next((p / name[7:] for p in directories if (p / name[7:]).is_file()), None)
                if source is None:
                    raise ValueError(f'unresolved Mach-O rpath {name}: {original}')
                source = source.resolve()
            elif name.startswith('@'):
                if name.startswith('@executable_path/../Frameworks/'):
                    continue
                raise ValueError(f'unresolved Mach-O install name {name}: {target}')
            else:
                source = Path(name).resolve()
            new = destination / source.name
            if source.name in copied and copied[source.name] != source:
                raise ValueError(f'colliding dylib basenames: {source.name}')
            if source.name not in copied:
                copied[source.name] = source
                copy(source, new)
                run(['chmod', 'u+w', new])
                run(['install_name_tool', '-id', f'@rpath/{new.name}', new])
                records.append({'name': new.name, 'sha256_before_relocation': sha256(source)})
                pending.append((new, source))
            replacement = f'@executable_path/../Frameworks/{new.name}'
            run(['install_name_tool', '-change', name, replacement, target])
    return records


def macos(args):
    native_info = require_lgpl(args.native)
    stage = fresh(WORK / f'macos-{args.arch}')
    app = stage / 'RLC.app'
    contents = app / 'Contents'
    core = contents / 'MacOS/rlc'
    copy(args.binary, core)
    resources = contents / 'Resources'
    resources.mkdir(parents=True)
    copy(ROOT / 'packaging/assets/rlc.icns', resources / 'rlc.icns')
    plist = {
        'CFBundleIdentifier': APP_ID, 'CFBundleName': 'RLC', 'CFBundleDisplayName': 'RLC',
        'CFBundleExecutable': 'RLC', 'CFBundlePackageType': 'APPL', 'CFBundleIconFile': 'rlc.icns',
        'CFBundleShortVersionString': version(), 'CFBundleVersion': version(),
        'LSMinimumSystemVersion': '15.0', 'NSHighResolutionCapable': True,
        'CFBundleDocumentTypes': [{'CFBundleTypeName': 'Local media', 'CFBundleTypeRole': 'Viewer',
          'LSHandlerRank': 'Alternate', 'CFBundleTypeExtensions': EXTENSIONS, 'LSItemContentTypes': ['public.movie', 'public.audio', 'public.m3u-playlist']}],
    }
    (contents / 'Info.plist').write_bytes(plistlib.dumps(plist))
    swift_target = f'{args.arch}-apple-macos15.0'
    run(['swiftc', '-O', '-target', swift_target, ROOT / 'packaging/macos/Launcher.swift', '-o', contents / 'MacOS/RLC'])
    frameworks = contents / 'Frameworks'
    frameworks.mkdir()
    brew_lib = Path(subprocess.check_output(['brew', '--prefix'], text=True).strip()) / 'lib'
    records = bundle_macho(core, frameworks, [args.native / 'lib', brew_lib])
    licenses(resources / 'licenses', args.native)
    (resources / 'native-dependencies.json').write_text(json.dumps(dict(ffmpeg=native_info, dependencies=records), indent=2) + '\n')
    identity = os.environ.get('RLC_MAC_SIGN_IDENTITY', '-')
    sign_options = ['--timestamp'] if identity != '-' else []
    for library in sorted(frameworks.iterdir()):
        run(['codesign', '--force', '--sign', identity, '--options', 'runtime', *sign_options, library])
    # Permit users to replace LGPL dylibs even with hardened runtime enabled.
    run(['codesign', '--force', '--sign', identity, '--options', 'runtime', *sign_options,
         '--entitlements', ROOT / 'packaging/macos/entitlements.plist', core])
    run(['codesign', '--force', '--sign', identity, '--options', 'runtime', *sign_options, app])
    run(['codesign', '--verify', '--deep', '--strict', app])
    for binary in [core, contents / 'MacOS/RLC', *frameworks.iterdir()]:
        architectures = subprocess.check_output(['lipo', '-archs', binary], text=True).split()
        if args.arch not in architectures:
            raise ValueError(f'wrong architecture in {binary}: {architectures}')
    output = WORK / 'artifacts'
    output.mkdir(exist_ok=True)
    stem = f'rlc-{version()}-macos-{args.arch}'
    run(['ditto', '-c', '-k', '--keepParent', app, output / f'{stem}.zip'])
    copy(ROOT / 'LICENSE', stage / 'LICENSE.txt')
    (stage / 'Applications').symlink_to('/Applications')
    run(['hdiutil', 'create', '-volname', 'RLC', '-srcfolder', stage, '-ov', '-format', 'UDZO', output / f'{stem}.dmg'])
    print(app)


def checksums(args):
    paths = sorted(p for p in args.directory.iterdir() if p.is_file() and p.name != 'SHA256SUMS')
    (args.directory / 'SHA256SUMS').write_text(''.join(f'{sha256(p)}  {p.name}\n' for p in paths))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    for name in ['linux', 'windows', 'macos']:
        p = sub.add_parser(name)
        p.add_argument('--binary', type=Path, required=True)
        p.add_argument('--native', type=Path, default=WORK / 'native')
        p.set_defaults(function=globals()[name])
    p = sub.choices['linux']
    p.add_argument('--rpm', action='store_true')
    p.add_argument('--pacman', action='store_true')
    p.add_argument('--appimagetool', type=Path)
    p.add_argument('--runtime', type=Path)
    p = sub.choices['windows']
    p.add_argument('--launcher', type=Path, required=True)
    p.add_argument('--dll-directory', type=Path, required=True)
    p.add_argument('--objdump', type=Path, required=True)
    p.add_argument('--makensis', type=Path, required=True)
    p.add_argument('--wix', type=Path, required=True)
    p = sub.choices['macos']
    p.add_argument('--arch', choices=['x86_64', 'arm64'], required=True)
    p = sub.add_parser('checksums')
    p.add_argument('directory', type=Path)
    p.set_defaults(function=checksums)
    p = sub.add_parser('version')
    p.set_defaults(function=lambda args: print(version()))
    args = parser.parse_args()
    args.function(args)

if __name__ == '__main__':
    main()
