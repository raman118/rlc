#!/usr/bin/env python3
"""Generate publishable registry recipes from real, checksummed release files."""
import argparse
import json
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
from distribute import version, sha256, fresh, WORK


def generate(artifacts, output, platforms=("linux", "windows", "macos")):
    ver = version()
    base = f'https://github.com/raman118/rlc/releases/download/v{ver}'
    suffixes = {'linux': ['linux-x86_64.tar.gz'], 'windows': ['windows-x86_64-setup.exe'],
                'macos': ['macos-arm64.dmg', 'macos-x86_64.dmg']}
    required = {name: artifacts / f'rlc-{ver}-{name}' for platform in platforms for name in suffixes[platform]}
    for path in required.values():
        if not path.is_file():
            raise ValueError(f'missing release asset: {path.name}; never generate placeholder hashes')
    output.mkdir(parents=True, exist_ok=True)
    if 'linux' in platforms:
        aur = output / 'aur/rlc-bin'
        aur.mkdir(parents=True, exist_ok=True)
        linux = required['linux-x86_64.tar.gz']
        native = json.loads((artifacts / f'rlc-{ver}-linux-build.json').read_text())
        glibc = native['minimum_glibc']
        depends = [f'glibc>={glibc}', f'gcc-libs>={native.get("minimum_gcc", 13)}', 'alsa-lib', 'libx11', 'libxcb', 'wayland', 'libxkbcommon', 'libglvnd', 'vulkan-icd-loader', 'ttf-dejavu', 'desktop-file-utils', 'hicolor-icon-theme']
        pkg = f'''# Generated from actual release checksums; review before AUR submission.
    pkgname=rlc-bin
    pkgver={ver}
    pkgrel=1
    pkgdesc='Rust desktop media player (prebuilt binary)'
    arch=('x86_64')
    url='https://github.com/raman118/rlc'
    license=('LGPL-2.1-or-later')
    depends=({' '.join(repr(s) for s in depends)})
    provides=('rlc')
    conflicts=('rlc')
    options=('!strip' '!debug')
    source=('{base}/{linux.name}')
    sha256sums=('{sha256(linux)}')
    package() {{
      cp -a usr "$pkgdir/"
    }}
    '''
        (aur / 'PKGBUILD').write_text(pkg.replace('\n    ', '\n').strip() + '\n')
        src = [f'pkgbase = rlc-bin', f'\tpkgdesc = Rust desktop media player (prebuilt binary)', f'\tpkgver = {ver}', '\tpkgrel = 1', '\turl = https://github.com/raman118/rlc', '\tarch = x86_64', '\tlicense = LGPL-2.1-or-later']
        src += [f'\tdepends = {s}' for s in depends]
        src += ['\tprovides = rlc', '\tconflicts = rlc', '\toptions = !strip', '\toptions = !debug', f'\tsource = {base}/{linux.name}', f'\tsha256sums = {sha256(linux)}', '', 'pkgname = rlc-bin']
        (aur / '.SRCINFO').write_text('\n'.join(src) + '\n')

    if 'macos' in platforms:
        cask = output / 'homebrew/Casks'
        cask.mkdir(parents=True, exist_ok=True)
        (cask / 'rlc.rb').write_text(f'''cask "rlc" do
      arch arm: "arm64", intel: "x86_64"
      version "{ver}"
      sha256 arm: "{sha256(required['macos-arm64.dmg'])}",
             intel: "{sha256(required['macos-x86_64.dmg'])}"
      url "https://github.com/raman118/rlc/releases/download/v#{{version}}/rlc-#{{version}}-macos-#{{arch}}.dmg"
      name "RLC"
      desc "Rust desktop media player"
      homepage "https://github.com/raman118/rlc"
      depends_on macos: ">= :sequoia"
      app "RLC.app"
      binary "#{{appdir}}/RLC.app/Contents/MacOS/rlc", target: "rlc"
      zap trash: "~/Library/Application Support/rlc"
    end
    ''')

    if 'windows' in platforms:
        winget = output / 'winget/r/Raman118/RLC' / ver
        winget.mkdir(parents=True, exist_ok=True)
        installer = required['windows-x86_64-setup.exe']
        # JSON is valid YAML and conforms to WinGet's singleton manifest shape.
        manifest = {'PackageIdentifier': 'Raman118.RLC', 'PackageVersion': ver,
                    'PackageLocale': 'en-US', 'Publisher': 'RLC contributors', 'PackageName': 'RLC',
                    'License': 'LGPL-2.1-or-later', 'LicenseUrl': f'https://github.com/raman118/rlc/blob/v{ver}/LICENSE',
                    'ShortDescription': 'Play local audio and video', 'PackageUrl': 'https://github.com/raman118/rlc',
                    'InstallerType': 'nullsoft', 'Scope': 'user', 'InstallModes': ['interactive', 'silent', 'silentWithProgress'],
                    'InstallerSwitches': {'Silent': '/S', 'SilentWithProgress': '/S'},
                    'MinimumOSVersion': '10.0.19041.0', 'UpgradeBehavior': 'install',
                    'Installers': [{'Architecture': 'x64', 'InstallerUrl': f'{base}/{installer.name}', 'InstallerSha256': sha256(installer).upper()}],
                    'ManifestType': 'singleton', 'ManifestVersion': '1.6.0'}
        (winget / 'Raman118.RLC.yaml').write_text(json.dumps(manifest, indent=2) + '\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('artifacts', type=Path)
    parser.add_argument('--output', type=Path, default=WORK / 'catalog')
    parser.add_argument('--platform', choices=['linux', 'windows', 'macos'], action='append', help='generate only selected platform recipes')
    args = parser.parse_args()
    generate(args.artifacts, args.output, args.platform or ('linux', 'windows', 'macos'))
