# Phase 0 environment evidence

Recorded 2026-11-30 on the initial Linux development machine.

| Probe | Observed result |
| --- | --- |
| Rust | rustc 1.100.0 (0ef1bc386 2026-11-09), stable host x86_64-unknown-linux-gnu |
| Cargo | 1.100.0 (3acc79c0c 2026-11-05) |
| Components | rustfmt and clippy installed |
| FFmpeg executable | /usr/bin/ffmpeg, n9.0.2 |
| pkg-config libavcodec | 63.1.102 |
| pkg-config libavformat | 63.1.102 |
| pkg-config libavutil | 61.1.102 |
| pkg-config libswresample | 7.1.102 |
| pkg-config alsa | 1.2.16.1 |
| pkg-config wayland-client / xkbcommon | 1.26.0 / 1.13.2 |
| pkg-config vulkan | 1.4.363 |
| Display environment | XDG_SESSION_TYPE=wayland, WAYLAND_DISPLAY=wayland-1, DISPLAY=:0 |
| GPU device nodes | card1, card2, renderD128, renderD129 present; render nodes read/write accessible |
| GPU diagnostic programs | vulkaninfo and glxinfo not found |
| Audio | wpctl status connects to PipeWire 1.6.9; speaker and HDMI sinks listed |
| GitHub | gh authenticated as raman118; raman118/rlc initially empty |

These establish development prerequisites, not working playback, a working wgpu
adapter, or audible output. No application, decoder binding build, sample
playback, window creation, or GPU presentation was run in Phase 0. FFmpeg's local
build enables GPL/version3 components; redistribution dependencies need review
when preparing packaging. rlc's own intended license remains LGPL-2.1-or-later.

No stack changes selected. FFmpeg 9 binding support is an explicit Phase 2 build
gate. Prefer swresample initially. Keep symphonia optional pending evaluation.

The environment's outer working directory is /home/raman/openso/vlc, while the
actual VLC clone is its vlc/ child. Created only the rlc/ child for project work;
left the reference checkout untouched.

Attempted cargo fmt, cargo clippy -- -D warnings, and cargo test. All failed
because Cargo.toml does not exist; no formatting, lint or test pass is claimed.
Phase 1 introduces the workspace and its first executable validation gates.

## Phase 2 build prerequisite follow-up

The first ffmpeg-next build failed because libclang was missing. Downloaded
clang-libs and clang 23.1.3-4 packages from the configured Arch/Omarchy mirror
and extracted them only into ignored target/toolchain/. This also supplies
Clang resource headers, needed after the initial shared-library-only attempt
failed on limits.h. No system package or external file was modified. Local
build commands set LIBCLANG_PATH and BINDGEN_EXTRA_CLANG_ARGS explicitly.
Reference: https://rust-lang.github.io/rust-bindgen/requirements.html.
