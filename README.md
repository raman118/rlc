# rlc

An original Rust desktop media player inspired by VLC architecture, **not a
port**. No VLC implementation code is copied or mechanically translated.
Licensed under LGPL-2.1-or-later; see [LICENSE](LICENSE).

Status: Phase 7 audio/video playback, graphical controls and SRT/ASS/SSA subtitles.
Linux is the first target; Windows and macOS support is planned, not verified.

## Build

Install stable Rust with rustfmt and clippy, then run:

```sh
cargo run -- info /path/to/media.mkv
cargo run -- play /path/to/movie.mkv
cargo run -- audio /path/to/audio.flac
cargo fmt
cargo clippy -- -D warnings
cargo test
```

Install pkg-config, libclang (including Clang resource headers), ffmpeg and
FFmpeg development libraries (avcodec, avformat, avutil, swresample). For
Debian/Ubuntu: `apt install pkg-config libclang-dev ffmpeg libavcodec-dev
libavformat-dev libavutil-dev libswresample-dev`. The local build uses
ffmpeg-next 9.1 against FFmpeg 9; CI also checks the Ubuntu FFmpeg version.

If Clang is installed outside standard paths, set LIBCLANG_PATH and
BINDGEN_EXTRA_CLANG_ARGS=-resource-dir=/path/to/lib/clang/version.
Audio/video phases also need platform audio and window-system dependencies;
audio/video phases also need platform audio and window-system dependencies.
See [architecture](docs/ARCHITECTURE.md), [VLC map](docs/VLC-MAP.md),
[phase plan](docs/PHASE-PLAN.md) and [local recon](docs/RECON.md).

Every phase gets a commit and pull request. Work continues between phases;
pull requests are left for review rather than automatically merged.

Keyboard controls: Space pauses, Left/Right seeks five seconds, Up/Down changes
volume, q/Esc quits. Use F to toggle fullscreen in the window; the audio command uses terminal controls. Hardware smoke
test (plays a generated tone): `cargo test -p rlc-player --test playback -- --ignored`.

The window provides a seek bar, play/pause/replay, volume, track selectors and
fullscreen. Type a local path and press Open, or drop a file onto the window.
The window remains open at EOF; use `play <file> --exit-at-eof` for smoke tests.
Choose an embedded text subtitle track, use `play <file> --sub <captions.srt>`,
or drop an SRT/ASS/SSA file onto the window. The path entry's Load subtitles
button loads an external subtitle file. Native libass and a font provider are
required (`libass-dev fonts-dejavu-core` on Debian/Ubuntu). Embedded bitmap
subtitle codecs and HDR tone mapping are not supported.
