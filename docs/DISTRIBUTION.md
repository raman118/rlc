# Distribution

RLC remains LGPL-2.1-or-later and VLC-inspired, not a port. Distribution tooling
builds downloadable packages; users do not need Rust or a C compiler. Nothing in
this change uploads a package, creates a remote release, or submits a registry
entry. The repository's production-readiness findings still apply.

## Available formats and verification

| Platform | Implemented output | Verification on 2026-12-01 |
| --- | --- | --- |
| Linux x86_64 | AppImage, DEB, RPM, relocatable tar.gz | Built locally; 13 format/extraction/probe/playback checks passed on this Arch Linux desktop. Extracted payloads removed afterward. |
| Linux x86_64 | Flatpak bundle and offline Cargo build manifest | Manifest preparation tested; Flatpak/SDK unavailable locally. Build, install and probe workflow added, not executed remotely. |
| Arch Linux x86_64 | AUR `rlc-bin` PKGBUILD + .SRCINFO | Generator tests pass with fixture assets; actual recipe requires all platform release assets. No AUR submission or makepkg installation. |
| Windows x64 | Portable ZIP, NSIS EXE, WiX MSI, WinGet manifest | Generators tested on Linux; native compilation, installer execution, launch and playback unverified. |
| macOS Intel and Apple Silicon | Separate native RLC.app ZIPs and DMGs, Homebrew cask | Bundle/relocation generator tests pass; native build, Finder launch, signing and playback unverified. |

Local Linux artifacts were built on glibc 2.44; they are **not portable to older
glibc systems**. Every Linux package records its measured glibc and libstdc++
requirements in `rlc-VERSION-linux-build.json`. CI builds on Ubuntu 24.04 to target
an older baseline; that build has not run here. AppImage still needs compatible
host C/C++ runtimes, ALSA, graphics drivers and fonts. Linux ARM builds are not
implemented. macOS builds target macOS 15 or later. Windows CI targets Windows
Server 2022/x64; a Windows 10/11 support claim requires actual device testing.

## Install and remove

After an approved release, download the asset for your architecture from
[GitHub Releases](https://github.com/raman118/rlc/releases). These instructions
describe the generated packages; they do not assert that a release is published.
Check `SHA256SUMS` against the downloaded assets (`sha256sum -c SHA256SUMS` on
Linux, `shasum -a 256 FILE` on macOS, `Get-FileHash FILE -Algorithm SHA256` in
PowerShell). Checksums detect corruption; authenticated signatures are separate.

### Linux

```sh
chmod +x rlc-VERSION-linux-x86_64.AppImage
./rlc-VERSION-linux-x86_64.AppImage
# On systems without FUSE:
./rlc-VERSION-linux-x86_64.AppImage --appimage-extract-and-run

sudo apt install ./rlc-VERSION-linux-x86_64.deb
sudo apt remove rlc

sudo dnf install ./rlc-VERSION-linux-x86_64.rpm
sudo dnf remove rlc

flatpak install --user ./rlc-VERSION-linux-x86_64.flatpak
flatpak run io.github.raman118.rlc
flatpak uninstall --user io.github.raman118.rlc
```

Flatpak requires the Freedesktop 25.08 runtime, available through Flathub.
Configure its remote as described in the [Flatpak installation documentation](https://docs.flatpak.org/en/latest/first-build.html).
The generated sandbox has read-only host file access so path entry and drag/drop
work without a document portal; it has audio and GPU access and no network
permission. Portal-based selection is future work. Flathub review/publication is
separate from generating a single-file bundle.

DEB/RPM/AUR install `rlc`, a desktop entry, original application icons, AppStream
metadata and license notices. Choose RLC in your desktop's **Open With** menu.
Packages do not forcibly change your default player. AppImage runs standalone;
use an AppImage integration tool for launcher registration, or run it directly.
Remove the AppImage file to uninstall it. The tar.gz contains `usr/`; it can be
extracted into a private directory and run with `./usr/bin/rlc`.

AUR recipes are generated from real artifact hashes in `registry-recipes.tar.gz`.
Until a maintainer submits `rlc-bin`, use its reviewed PKGBUILD locally with
`makepkg -si` (packages precompiled RLC; does not compile RLC). Remove it with
`sudo pacman -R rlc-bin`. Do not advertise an AUR listing before it exists.

### Windows

Run `rlc-VERSION-windows-x86_64-setup.exe` or install the MSI. Both install for the
current user under `%LOCALAPPDATA%\Programs\RLC`, add a Start menu shortcut and
register supported media extensions under Open With. Install **one installer
format at a time**; changing formats requires uninstalling the previous one.
Silent installation: `setup.exe /S` or `msiexec /i rlc.msi /qn`.

The portable executable is distributed in a ZIP **with its DLLs**. Extract the
whole ZIP; launch `rlc-launcher.exe` for the graphical app or use `rlc.exe` for
CLI commands. A single EXE without FFmpeg/libass DLLs is not self-contained.
Portable use does not register file associations or an uninstaller.

Remove an installed package in Windows Settings > Apps (or its uninstaller;
MSI: `msiexec /x rlc.msi`). Remove a portable extraction directory to uninstall.
Installers remove only owned files and registrations, preserving unrelated files
in the installation directory and user configuration. Extensions are registered
without replacing the user's chosen default player.

After the generated manifest is accepted in microsoft/winget-pkgs:

```powershell
winget install --exact --id Raman118.RLC
winget uninstall --exact --id Raman118.RLC
```

This ID is proposed, not a claim of availability. Validate real manifests with
`winget validate --manifest PATH`, then test install, upgrade and uninstall before
submitting, following [Microsoft's manifest documentation](https://learn.microsoft.com/en-us/windows/package-manager/package/manifest).

### macOS

Download the DMG matching your CPU (`x86_64` for Intel, `arm64` for Apple Silicon),
open it and drag RLC.app to Applications. Open local media through Finder's Open
With menu or the app's path entry/drop target. The native Swift shell receives
Finder document events and starts the Rust player. Remove RLC.app from Applications
to uninstall. The ZIP is an alternative native application bundle.

The generated Homebrew cask selects the architecture automatically and installs
the prebuilt app plus a CLI symlink. Once an approved tap hosts the generated
`homebrew/Casks/rlc.rb`, use `brew install --cask OWNER/TAP/rlc` and
`brew uninstall --cask rlc`. No tap has been created or published. Development
artifacts are ad-hoc signed and are not notarized; they are not ready for ordinary
Gatekeeper-protected distribution. Do not disable Gatekeeper to work around this.

Uninstallation preserves configuration on all platforms. RLC currently reads,
but does not write, configuration: Linux `$XDG_CONFIG_HOME/rlc/config.toml`
(default `~/.config/rlc/config.toml`), Windows `%APPDATA%/rlc/config.toml`, macOS
`~/Library/Application Support/rlc/config.toml`. Delete only your own RLC config
if you explicitly want to reset it.

## Maintainer builds

All generated material stays under `target/distribution/`. Python >= 3.12, Rust
1.100, native compilers, pkg-config and libclang are required on builders, not
end-user machines. Linux additionally needs ALSA development files. libass uses
FreeType, FriBidi and HarfBuzz; Linux uses Fontconfig; libunibreak is optional.
See workflow dependency steps for apt, MSYS2 and Homebrew packages.

```sh
bash packaging/native/build.sh
# Linux build environment (do not apply these loader paths to system ffmpeg):
export PKG_CONFIG_PATH="$PWD/target/distribution/native/lib/pkgconfig"
export LIBRARY_PATH="$PWD/target/distribution/native/lib"
export LD_LIBRARY_PATH="$LIBRARY_PATH"
export RLC_ASS_INCLUDE="$PWD/target/distribution/native/include"
cargo build --locked --release -p rlc --bins
python3 packaging/native/fetch-appimage.py
python3 packaging/distribute.py linux --binary target/release/rlc --rpm \
  --appimagetool target/distribution/tools/appimagetool-x86_64.AppImage \
  --runtime target/distribution/tools/runtime-x86_64
python3 packaging/distribute.py checksums target/distribution/artifacts
```

`native/sources.json` pins FFmpeg 9.0.2 and libass 0.17.5 archives by SHA-256.
FFmpeg builds shared with GPL, nonfree, version3, external autodetection, network
and unused devices/filters disabled. Software decoding of local media remains;
optional external codecs and hardware acceleration are not enabled in these
release builds. The packager queries avutil's actual license/configuration and
rejects GPL/nonfree builds or a mismatched source lock. It does not substitute
the development system's GPL-enabled FFmpeg.

Linux resolves ELF dependencies recursively and bundles application libraries,
leaving OS runtimes/graphics/audio drivers on the host. RPM format 4 preserves
compatibility with pre-RPM-6 tooling. Windows resolves PE imports case-insensitively,
rejects missing non-system DLLs and bundles compiler runtime DLLs where required.
macOS recursively copies dylibs, resolves rpaths, rewrites install names into
Contents/Frameworks, verifies architectures and signs nested code before the app.
Windows resource icons and macOS icns files accompany the Linux SVG/PNG icon;
these are original RLC assets, not VLC branding.

Prepare Flatpak's local source tree, vendored Cargo dependencies and manifest:

```sh
python3 packaging/flatpak/prepare.py
# Build/install/bundle steps are in .github/workflows/flatpak.yml.
```

Vendor preparation needs network; the Cargo build inside Flatpak runs frozen and
offline. Runtime/SDK/toolchain extensions and system font libraries can change;
record their exact revisions before a public release. Deterministic tar ordering,
owner fields and timestamps do not imply bit-for-bit reproducible binaries or
installers. AppImage continuous URLs are hash-locked; an upstream replacement
fails closed and requires a reviewed hash update.

## CI and authorized releases

- `distribution.yml`: Linux, Windows, Intel macOS and ARM macOS builds; Linux
  extracted playback tests, native Windows EXE/MSI installation/removal probes,
  macOS DMG mount/copy/probe/removal, and Fedora container RPM install/removal.
  Collects `release-candidate`, SHA256SUMS and real-hash registry recipes.
- `flatpak.yml`: source build, bundle generation, user installation, media probe
  and uninstall. Produces `flatpak-candidate`.
- `publish-release.yml`: **manual only**, with tag, both successful build run IDs
  and the exact confirmation `PUBLISH`. Checks tag/version/commit agreement,
  workflow identity, successful non-PR provenance and both checksum files before
  creating a versioned GitHub Release. Never overwrites a release or submits to
  AUR, Homebrew, WinGet or Flathub. Configure required reviewers on the `release`
  environment before enabling this workflow.

Tag pushes only build artifacts. Do not push a tag, run a remote workflow, submit
a package, or publish a release without the repository owner's permission.
After permission, dispatch the publication workflow **on the release tag**, using
reviewed build run IDs for that same tag commit. GitHub documents manual workflow
invocation [here](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow).
CI definitions have been validated locally where stated below, but no remote run
has been dispatched in this task. Artifact-only builds have no signing secrets.

Before authorizing publication, review the existing production-readiness gates,
execute all native workflows, complete physical-device playback and upgrade tests,
review native licenses/source requirements, and supply signed/notarized artifacts
when required. Successful probe tests alone do not certify playback compatibility.

## Signing, notarization and license review

Windows: obtain an Authenticode code-signing certificate or authorized signing
service. On a secure Windows builder import the certificate into the current
user's certificate store and set `RLC_WINDOWS_CERT_THUMBPRINT` and, if needed,
`RLC_SIGNTOOL` (Windows SDK signtool path). Packaging signs staged EXE/DLLs before
archiving, then signs EXE/MSI installers with SHA-256 and RFC3161 timestamping.
Unsigned builds remain useful test artifacts; SmartScreen reputation and
certificate-backed distribution are not verified here. Never expose signing
credentials to pull-request jobs. Keep certificates/keys outside the repository.

macOS: an Apple Developer membership and Developer ID Application certificate
are needed. Import signing credentials on an authorized Mac, set
`RLC_MAC_SIGN_IDENTITY`, and rebuild. The Rust executable carries the hardened
runtime entitlement permitting replacement of LGPL shared libraries. Submit the
signed DMG with `bash packaging/macos/notarize.sh FILE.dmg KEYCHAIN_PROFILE`;
the helper submits, staples and assesses the DMG. This contacts Apple and requires
separate authorization. Validate the mounted app with Gatekeeper on a clean Mac.
Regenerate the app ZIP from the reviewed signed bundle if applicable, and always
regenerate checksums and catalog recipes **after** signing/stapling changes bytes.
See [Apple's notarization documentation](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).

Linux: sign RPMs with an authorized RPM/GPG identity if distributing through an
RPM repository, and sign APT repository metadata for a hosted DEB repository.
Flatpak repositories need an approved GPG signing/hosting process. AppImage and
SHA256SUMS detached signatures can be supplied separately. None is configured or
published automatically here.

Every package includes the RLC license, Cargo SPDX inventory and available crate
notices, direct FFmpeg/libass source archives and native configure logs (Flatpak
uses its source-build manifest and notices). Release collection includes RLC and
direct native source archives. Shared libraries remain replaceable. This follows
[FFmpeg's documented LGPL distribution approach](https://ffmpeg.org/legal.html).

**Licensing release gate remains open:** the inventory reports missing crate
notice files. Distro/Homebrew/MSYS2 libraries copied transitively also require
exact license texts and, where applicable, corresponding source. The generic
native notice is not a substitute. Review those against each final artifact,
add missing notices/sources and AppImage runtime obligations, and preserve the
ability to modify/relink LGPL components. RLC's own source license is unchanged.
Do not publish artifacts on the basis of inventory generation alone.

## Local evidence and remaining gates

`target/distribution/artifacts/` contains local Linux AppImage, DEB, RPM and tar.gz.
`target/distribution/smoke/results.json` records all 13 passing checks: DEB/RPM
format inspection, extraction, version, probe, windowed A/V playback to EOF;
AppImage extracted-runtime version/probe/windowed playback. The fixture is
`target/test-media/av-smoke.mkv`. Temporary extraction trees were removed; no host
DEB/RPM package-manager install/uninstall was performed. FUSE mounting itself was
not tested. Playback exit success does not measure visual correctness or sync.

`target/distribution/validation-host/results.json` records successful formatting,
Clippy with warnings denied, and workspace tests with and without VAAPI using
the development system libraries. Packaged playback used the isolated LGPL
libraries. An initial validation attempt with the distribution loader path failed:
the host ffmpeg CLI needed symbols absent from the reduced bundled FFmpeg build.
The host validation was rerun without that path and passed. Do not put the
reduced prefix in a global loader configuration.

Local verification also passed 12 packaging regression tests, actionlint 1.7.12
for all workflows (ShellCheck integration disabled because ShellCheck is not
installed), Python compilation, shell syntax and desktop-entry validation.
Workspace tests passed 29 tests (4 ignored) normally and 30 (4 ignored) with
VAAPI. The AppImage's empty GUI created an X11 window and exited with status 0
on WM_DELETE_WINDOW; pixels were not visually inspected. Machine-readable
summary: [distribution/linux-2026-12-01.json](distribution/linux-2026-12-01.json).

Additional blockers: no Windows/macOS execution host, no local Flatpak/SDK,
Docker daemon access denied (so no container package-manager tests here), no
signing credentials and no registry publication. Native playback, install,
uninstall, upgrades, clean-machine dependency resolution, WinGet schema validation,
Homebrew auditing and Flathub review remain unverified until actually run.
These limitations prevent a verified cross-platform release verdict.
