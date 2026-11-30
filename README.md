# rlc

An original Rust desktop media player inspired by VLC architecture, **not a
port**. No VLC implementation code is copied or mechanically translated.
Licensed under LGPL-2.1-or-later; see [LICENSE](LICENSE).

Status: Phase 1 workspace skeleton. Playback and probing are not implemented.
Linux is the first target; Windows and macOS support is planned, not verified.

## Build

Install stable Rust with rustfmt and clippy, then run:

```sh
cargo run -- --help
cargo fmt
cargo clippy -- -D warnings
cargo test
```

Later FFmpeg phases require pkg-config and FFmpeg development libraries;
audio/video phases also need platform audio and window-system dependencies.
See [architecture](docs/ARCHITECTURE.md), [VLC map](docs/VLC-MAP.md),
[phase plan](docs/PHASE-PLAN.md) and [local recon](docs/RECON.md).

Every phase gets a commit and pull request. Work continues between phases;
pull requests are left for review rather than automatically merged.
