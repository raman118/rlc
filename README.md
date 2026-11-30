# rlc

An original Rust desktop media player inspired by VLC architecture, **not a
port**. No VLC implementation code is copied or mechanically translated.
Licensed under LGPL-2.1-or-later; see [LICENSE](LICENSE).

Linux playback is implemented: local audio/video, audio-based synchronization,
pause, volume, seek, audio track switching, graphical controls, fullscreen,
file drop, playlists, and external/embedded SRT and ASS/SSA text subtitles.
Optional VAAPI decoding is available behind a feature flag. This is an early
player; Windows/macOS builds and playback have not been verified.

## Installation

Distribution tooling provides Linux AppImage, Flatpak, DEB, RPM and AUR recipes;
Windows portable ZIP, EXE/MSI installers and a WinGet manifest; and native Intel/
Apple Silicon macOS app bundles, DMGs and a Homebrew cask. Users install prebuilt
packages without compiling RLC. Only Linux AppImage/DEB/RPM payload playback has
been exercised locally; other platforms and publishing remain unverified.

When an approved release is published, download your platform asset from
[GitHub Releases](https://github.com/raman118/rlc/releases), verify its checksum,
and launch the AppImage, run the Windows installer, or drag RLC.app from the DMG
into Applications. AUR, WinGet, Homebrew and Flathub entries have not been submitted.
See [distribution instructions](docs/DISTRIBUTION.md) for installation/removal,
system requirements, local artifacts, CI, signing and outstanding release gates.

Run `rlc` or `rlc gui` to open an empty player, then enter a file path or drop a
media file onto the window. `rlc gui FILE` opens media through desktop integration.

## Build and run

Follow the [developer guide](docs/DEVELOPMENT.md) for the tested Rust 1.100.0
toolchain, FFmpeg/libass and platform build dependencies. The development machine
uses FFmpeg 9 and libass 0.17.5. Build commands below run from the repository root.

```sh
cargo run --locked --release -- info /path/to/movie.mkv
cargo run --locked --release -- play /path/to/movie.mkv
cargo run --locked --release -- play /path/to/movie.mkv --sub /path/to/captions.srt
cargo run --locked --release -- playlist /path/to/list.m3u
cargo run --locked --release -- audio /path/to/audio.flac
cargo run --locked --release -- play /path/to/movie.mkv --config config.example.toml
```

The window has play/pause/replay, a seek bar, volume and track selectors.
Use the path entry's Open or Load subtitles button, or drop a media/subtitle file
onto the window. Space pauses, Left/Right seek five seconds, Up/Down adjust
volume, F toggles fullscreen and Q/Esc quits (when text input is not focused).
The `audio` command uses terminal controls. M3U/M3U8 playlists resolve relative
local paths and advance at EOF; `repeat` enables looping. The window stays open
at final EOF; `--exit-at-eof` exits for smoke tests and benchmarking.

Config is read-only: an explicit `--config` file, or the platform's rlc config
path. Defaults work without one. See [config.example.toml](config.example.toml).

```sh
RLC_VAAPI_DEVICE=/dev/dri/renderD129 cargo run --locked --release --features vaapi -- play movie.mp4
```

VAAPI falls back to software when device/codec initialization is unavailable.
It downloads hardware frames before GPU presentation; it is not zero-copy.

## Validation

```sh
python3 tools/validate.py --output target/validation --stress 20
```

The [developer guide](docs/DEVELOPMENT.md) covers targeted/opt-in tests,
warning-denied API documentation and local infrastructure checks. The separate
strict dependency-health gate currently fails on unmaintained dependencies; see
the dated audit rather than assuming all CI is green. No alert is waived here.

Tests generate tiny media fixtures with ffmpeg lavfi under ignored target/.
Native-device tests are opt-in. Working playback, seeking and rendering have
been exercised on Linux, including actual 1080p30 and 1552x840p24 files. This
is not a claim of exhaustive format, subtitle-conformance or synchronization
coverage. Hardware loopback latency has not been measured. Bitmap subtitles,
HDR tone mapping, and zero-copy rendering are not implemented. Embedded text
tracks are loaded by a bounded background scan of a separate demux context.

See [architecture](docs/ARCHITECTURE.md), [VLC map](docs/VLC-MAP.md),
[phase plan](docs/PHASE-PLAN.md), [benchmarks](docs/BENCHMARKS.md), and
[packaging](docs/PACKAGING.md). Build a local staging archive without installing
anything using `packaging/stage-linux.sh`. For bundled native libraries and
platform installers, use [distribution tooling](docs/DISTRIBUTION.md).

Production status: **not approved for production release**. See
[the readiness audit](docs/PRODUCTION_READINESS.md) for scores, security findings,
reproducible checks, benchmark evidence and remaining release gates.

## Contributing and community

Start with [CONTRIBUTING.md](CONTRIBUTING.md), the [documentation index](docs/README.md)
and [roadmap](ROADMAP.md). [Issues](https://github.com/raman118/rlc/issues) are the
current public support/planning channel; Discussions is not yet enabled. Read
[SECURITY.md](SECURITY.md) before reporting a vulnerability and the
[code of conduct](CODE_OF_CONDUCT.md) before participating. Both explain the
current limitations of confidential reporting routes.

[Governance](GOVERNANCE.md), [maintainers](MAINTAINERS.md),
[changelog](CHANGELOG.md) and [project management](docs/PROJECT_MANAGEMENT.md)
describe responsibilities, decisions and acceptance criteria. GitHub settings
and channel activation still require the [manual setup checklist](docs/REPOSITORY_SETTINGS.md);
local configuration files do not establish live branch protection or publishing.
