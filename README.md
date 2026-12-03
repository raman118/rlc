<p align="center">
  <img src="packaging/assets/io.github.raman118.rlc.svg" width="128" height="128" alt="RLC play orbit logo">
</p>

<h1 align="center">RLC</h1>
<p align="center">Local media. A focused desktop player.</p>

[![License: LGPL-2.1-or-later](https://img.shields.io/badge/license-LGPL--2.1--or--later-2962a8)](LICENSE)
[![Status: development preview](https://img.shields.io/badge/status-development_preview-f0b429)](docs/PRODUCTION_READINESS.md)
[![Rust CI](https://github.com/raman118/rlc/actions/workflows/ci.yml/badge.svg)](https://github.com/raman118/rlc/actions/workflows/ci.yml)

RLC is an original Rust desktop player for local video and audio, inspired by
VLC’s architecture.

**RLC 0.1.0 is an unpublished Linux candidate.** The Arch Linux x86-64 package
passed clean installation, desktop playback on X11 and Wayland, and removal.
Public release remains blocked on native isolation, reliability, and distributor
verification. See the [release notes](RELEASE_NOTES.md), [current verification
record](docs/PRODUCTION_READINESS.md#linux-verification-follow-up-2026-12-04), and [production readiness audit](docs/PRODUCTION_READINESS.md).

## Install

Use the [Linux installation instructions](docs/DISTRIBUTION.md#linux) if you
received a verified development candidate from a maintainer. Prebuilt packages
require no Rust, Cargo or source checkout. The [GitHub Releases
page](https://github.com/raman118/rlc/releases) is the intended home for approved
downloads. Package formats and their current verification are listed in the
[distribution guide](docs/DISTRIBUTION.md#available-formats-and-verification).

## Play something

Launch **RLC**, click **Open file**, and choose a video or audio file. You can drop
a local file onto the window, reopen recently played media or use your file
manager’s **Open With → RLC** after desktop installation.

- Play, pause, replay, seek and adjust volume, mute or playback speed.
- Choose available audio tracks and embedded text subtitles, or load SRT or
  ASS/SSA subtitle files.
- Use fullscreen, local M3U/M3U8 playlists and Previous/Next controls.
- Adjust appearance, motion, transparency and contrast in Settings.

Use **Ctrl+O** to open a file, **Space** to pause or resume, the arrow keys to
seek or change volume, and **F** to toggle fullscreen. See the [user
guide](docs/USER_GUIDE.md), [media formats](docs/MEDIA_FORMATS.md) and
[troubleshooting](docs/TROUBLESHOOTING.md).

## Build or contribute

Users of prebuilt candidates do not need Rust. Developers should follow the
[setup and validation guide](docs/DEVELOPMENT.md) for native prerequisites, then:

```sh
cargo build --locked --release -p rlc --bins
cargo run --locked --release -- gui
```

Start with [CONTRIBUTING.md](CONTRIBUTING.md), [documentation](docs/README.md),
[architecture](docs/ARCHITECTURE.md), [API guide](docs/API.md) and [roadmap](docs/ROADMAP.md).
Report ordinary bugs/questions through [Issues](https://github.com/raman118/rlc/issues).
Read [SECURITY.md](SECURITY.md) before sharing vulnerability details and follow the
[code of conduct](CODE_OF_CONDUCT.md). Current private-reporting limitations and
manual GitHub setup are documented; Discussions is not yet enabled.

Licensed under **LGPL-2.1-or-later**. See [LICENSE](LICENSE),
[changelog](CHANGELOG.md), [governance](docs/GOVERNANCE.md) and [maintainers](docs/MAINTAINERS.md).
