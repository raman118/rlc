#!/usr/bin/env python3
"""Prepare an offline, source-built Flatpak manifest with vendored Cargo crates."""
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
from distribute import WORK, APP_ID, fresh, copy


def prepare(vendor=True):
    base = fresh(WORK / 'flatpak-input')
    source = base / 'source'
    source.mkdir()
    paths = subprocess.check_output(['git', 'ls-files', '-co', '--exclude-standard', '-z'], cwd=ROOT).split(b'\0')
    for relative in sorted(set(paths)):
        if not relative:
            continue
        path = Path(relative.decode())
        if path.parts[0] in {'target', '.git', 'fuzz'}:
            continue
        original = ROOT / path
        if original.is_file():
            copy(original, source / path)
    if vendor:
        subprocess.run(['cargo', 'vendor', '--locked', '--versioned-dirs', str(source / 'vendor')], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    config = source / '.cargo/config.toml'
    config.parent.mkdir(exist_ok=True)
    config.write_text('[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "vendor"\n')
    locked = json.loads((ROOT / 'packaging/native/sources.json').read_text())
    modules = []
    for name in ['ffmpeg', 'libass']:
        item = locked[name]
        options = ['--disable-static', '--enable-shared']
        if name == 'ffmpeg':
            options += ['--disable-gpl', '--disable-nonfree', '--disable-version3', '--disable-autodetect', '--disable-x86asm', '--disable-doc', '--disable-programs', '--disable-network', '--disable-avdevice', '--disable-avfilter']
        module = {'name': name, 'sources': [{'type': 'archive', 'url': item['url'], 'sha256': item['sha256']}]}
        if name == 'ffmpeg':
            module.update(buildsystem='simple', **{'build-commands': [
                './configure --prefix=/app ' + ' '.join(options),
                'make -j$FLATPAK_BUILDER_N_JOBS', 'make install']})
        else:
            module.update(buildsystem='autotools', **{'config-opts': options})
        modules.append(module)
    modules.append({'name': 'rlc', 'buildsystem': 'simple', 'build-commands': [
        'cargo build --frozen --offline --release -p rlc --bin rlc',
        'install -Dm755 target/release/rlc /app/bin/rlc',
        f'install -Dm644 packaging/rlc.desktop /app/share/applications/{APP_ID}.desktop',
        f'install -Dm644 packaging/assets/{APP_ID}.svg /app/share/icons/hicolor/scalable/apps/{APP_ID}.svg',
        f'install -Dm644 packaging/assets/{APP_ID}.metainfo.xml /app/share/metainfo/{APP_ID}.metainfo.xml',
        'install -Dm644 LICENSE /app/share/licenses/rlc/LICENSE',
        'python3 tools/license_inventory.py --output target/notices --native-info packaging/native/sources.json',
        'mkdir -p /app/share/doc/rlc && cp -a target/notices /app/share/doc/rlc/third-party',
    ], 'sources': [{'type': 'dir', 'path': 'source'}]})
    manifest = {'app-id': APP_ID, 'runtime': 'org.freedesktop.Platform', 'runtime-version': '25.08',
                'sdk': 'org.freedesktop.Sdk', 'sdk-extensions': ['org.freedesktop.Sdk.Extension.rust-stable', 'org.freedesktop.Sdk.Extension.llvm20'],
                'command': 'rlc', 'finish-args': ['--share=ipc', '--socket=wayland', '--socket=fallback-x11', '--socket=pulseaudio', '--device=dri', '--filesystem=host:ro'],
                'build-options': {'append-path': '/usr/lib/sdk/rust-stable/bin:/usr/lib/sdk/llvm20/bin',
                                  'env': {'LIBCLANG_PATH': '/usr/lib/sdk/llvm20/lib', 'CARGO_HOME': '/run/build/rlc/cargo-home', 'RLC_ASS_INCLUDE': '/app/include'}},
                'cleanup': ['/include', '/lib/pkgconfig', '*.la', '*.a'], 'modules': modules}
    target = base / f'{APP_ID}.json'
    target.write_text(json.dumps(manifest, indent=2) + '\n')
    print(target)
    return target

if __name__ == '__main__':
    prepare()
