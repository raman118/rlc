# RLC 0.1.0 release notes

**Status: blocked for public release.** This is the first Linux release draft.
The current [engineering state](docs/PRODUCTION_READINESS.md) and [verification
record](docs/PRODUCTION_READINESS.md#linux-verification-follow-up-2026-12-04) track the remaining requirements.

## Highlights

- Open local video and audio from a file picker, a drop, your file manager,
  or the command line.
- Use the Liquid Glass controls to seek, adjust speed and volume, switch audio
  tracks, show text subtitles and enter fullscreen.
- Play a local M3U/M3U8 playlist, revisit recently played files and save
  appearance and accessibility preferences.

## Installation and compatibility

The target is an installable Linux x86-64 desktop application. The [installation
guide](docs/DISTRIBUTION.md#linux) covers candidate packages, runtime requirements,
desktop launch and removal. See [media formats](docs/MEDIA_FORMATS.md), the
[user guide](docs/USER_GUIDE.md), and [troubleshooting](docs/TROUBLESHOOTING.md).
The Arch Linux x86-64 package passed dependency-resolved installation and
removal in disposable Arch containers. The installed player launched from its
desktop entry and through Thunar, played audio and video, and passed seek and
fullscreen checks on X11. Playback also reached EOF in nested Wayland.

## Known limitations

- Playback is for readable local files. Network streams, remote playlists,
  optical discs, bitmap subtitles, and HDR tone mapping are outside this
  release’s scope.
- Embedded text subtitles can take time to appear on large files. Playback speed
  changes also change audio pitch.
- Native Linux screen-reader support awaits a dependency that passes the
  project’s audit. Keyboard navigation is available.
- Native playback and subtitle process isolation and subtitle memory
  verification remain open release gates. See the [readiness
  audit](docs/PRODUCTION_READINESS.md).
- Distributor notices and corresponding-source review, the 24-hour soak and
  physical A/V measurement remain open.
- Windows, macOS and Linux ARM binaries are outside this Linux x86-64 draft.

## GitHub release description draft

**Title:** RLC 0.1.0 for Linux

RLC plays local video and audio on your Linux desktop. Launch RLC, choose a
local file or drop it onto the window. The Liquid Glass player gives you
seeking, speed controls, audio tracks, text subtitles, fullscreen and a local
playlist.

Use the installation guide to choose the package for your system, compare its
SHA-256 checksum and find removal instructions. See the user guide for keyboard
shortcuts and subtitle formats.

- [Installation and system requirements](https://github.com/raman118/rlc/blob/v0.1.0/docs/DISTRIBUTION.md#linux)
- [User guide](https://github.com/raman118/rlc/blob/v0.1.0/docs/USER_GUIDE.md)
- [Media formats](https://github.com/raman118/rlc/blob/v0.1.0/docs/MEDIA_FORMATS.md)
- [Troubleshooting](https://github.com/raman118/rlc/blob/v0.1.0/docs/TROUBLESHOOTING.md)

## Website integration metadata

| Field | Value |
| --- | --- |
| Product | RLC |
| Version | `0.1.0` |
| Intended tag | `v0.1.0` |
| Target platform | Linux x86-64 |
| Desktop app ID | `io.github.raman118.rlc` |
| License | `LGPL-2.1-or-later` |
| Release status | Blocked, unpublished |
| Download visibility | Disabled until release approval and asset verification |
| Intended release URL | `https://github.com/raman118/rlc/releases/tag/v0.1.0` |
| Intended asset URL prefix | `https://github.com/raman118/rlc/releases/download/v0.1.0/` |

Packaging uses these filenames. An approved release should list only files
that passed the applicable checks and are covered by the final checksum manifest.

| Download or accompanying metadata | Filename |
| --- | --- |
| Arch Linux x86-64 package | `rlc-bin-0.1.0-1-x86_64.pkg.tar.zst` |
| Debian/Ubuntu amd64 package | `rlc-0.1.0-linux-x86_64.deb` |
| Fedora x86-64 package | `rlc-0.1.0-linux-x86_64.rpm` |
| Flatpak x86-64 bundle | `rlc-0.1.0-linux-x86_64.flatpak` |
| AppImage x86-64 | `rlc-0.1.0-linux-x86_64.AppImage` |
| Portable archive x86-64 | `rlc-0.1.0-linux-x86_64.tar.gz` |
| Per-user installer | `rlc-0.1.0-install.sh` |
| System runtime requirements | `rlc-0.1.0-linux-build.json` |
| Checksums | `SHA256SUMS` |
| Corresponding sources | `rlc-0.1.0-source.tar.gz`, `rlc-0.1.0-crate-sources.tar.gz`, `ffmpeg-9.0.2.tar.xz`, `libass-0.17.5.tar.xz` |

### Screenshots

Local release screenshots were captured from the running application with
generated media. The files are staged in
[`target/release-screenshots/captures/`](target/release-screenshots/captures/).

| File | Dimensions | View |
| --- | --- | --- |
| `rlc-welcome.png` | 960 × 540 | Welcome with the file picker action |
| `rlc-recent.png` | 960 × 540 | Welcome with recently played media |
| `rlc-playback.png` | 960 × 540 | Playback controls over a video |
| `rlc-playback-clean.png` | 960 × 540 | Playback after the controls hide |
| `rlc-playlist.png` | 960 × 540 | Playlist panel |
| `rlc-settings.png` | 960 × 540 | Appearance and accessibility settings |
| `rlc-fullscreen.png` | 1200 × 800 | Fullscreen playback |
| `rlc-compact.png` | 370 × 330 | Compact window |
