# rlc

An original Rust desktop media player inspired by VLC architecture, **not a
port**. No VLC implementation code is copied or mechanically translated.
Licensed under LGPL-2.1-or-later; see [LICENSE](LICENSE).

Linux playback is implemented: local audio/video, audio-based synchronization,
pause, volume, seek, audio track switching, graphical controls, fullscreen,
file drop, playlists, and external/embedded SRT and ASS/SSA text subtitles.
Optional VAAPI decoding is available behind a feature flag. This is an early
player; Windows/macOS playback and packaging have not been tested.

## Build and run

Install stable Rust with rustfmt/clippy, pkg-config, libclang plus its resource
headers, FFmpeg development libraries (avcodec, avformat, avutil, swresample,
swscale), ALSA development files, libass >= 0.17.5 and fonts. See
[packaging notes](docs/PACKAGING.md) for native dependencies and platform details.
The development machine uses Rust 1.100, FFmpeg 9 and libass 0.17.5.

```sh
cargo run --release -- info /path/to/movie.mkv
cargo run --release -- play /path/to/movie.mkv
cargo run --release -- play /path/to/movie.mkv --sub /path/to/captions.srt
cargo run --release -- playlist /path/to/list.m3u
cargo run --release -- audio /path/to/audio.flac
cargo run --release -- play /path/to/movie.mkv --config config.example.toml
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
RLC_VAAPI_DEVICE=/dev/dri/renderD129 cargo run --release --features vaapi -- play movie.mp4
```

VAAPI falls back to software when device/codec initialization is unavailable.
It downloads hardware frames before GPU presentation; it is not zero-copy.

## Validation

```sh
cargo fmt
cargo clippy -- -D warnings
cargo test
cargo clippy --features vaapi -- -D warnings
cargo test --features vaapi
# Explicitly plays generated audio on a real device:
cargo test -p rlc-player --test playback -- --ignored
# Explicitly tests a local file without copying it into the repo:
RLC_TEST_MEDIA=/path/to/movie.mp4 cargo test -p rlc-player --test real_media -- --ignored
```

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
anything using `packaging/stage-linux.sh`. Changes are delivered through phase
pull requests; PR merging is left to the repository owner.

Production status: **not approved for production release**. See
[the readiness audit](docs/PRODUCTION_READINESS.md) for scores, security findings,
reproducible checks, benchmark evidence and remaining release gates.
