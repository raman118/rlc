# API guide

The workspace libraries are development APIs, not a published stable SDK. There
is no semver compatibility commitment across unreleased changes. Rustdoc is built
from source; do not assume a docs.rs page exists for these crates.

```sh
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps
# Open target/doc/rlc_core/index.html locally.
```

The Rust CI check builds warning-denied documentation and uploads
`api-documentation`; that is a CI artifact, not a published documentation site.
The [developer setup](DEVELOPMENT.md) applies to documentation builds too because
FFmpeg bindings need their native build prerequisites.

| Crate | Entry points / contracts |
| --- | --- |
| rlc-core | MediaError/Result, TimeBase, MediaInfo/StreamInfo, Packet, VideoFrame, PlaybackShared, MediaClock, PlayerState and presentation decisions. |
| rlc-demux | Demuxer trait; FfmpegDemuxer::open/open_with_interrupt. `read` returns owned backend packets, `seek` takes microseconds and a generation. |
| rlc-codec | Decoder trait and FFmpeg audio/video decoders; explicit send/receive/flush behavior and video-frame conversion. |
| rlc-audio | AudioOutput and its owned ring producer; Resampler for decoded frames. The callback consumes bounded PCM and updates observations. |
| rlc-video | Renderer::new/upload/present/resize and render-pass integration. Creation needs a native window/GPU; public frames are validated before upload. |
| rlc-player | Player::open, control methods, position/state/errors, due video frames and sync metrics. Owns pipeline workers and output lifecycle. |
| rlc-subs | parse_srt/srt_document, load_external/load_embedded and AssRenderer; timing, bounded loading and native rendering. |

For metadata-only inspection from Rust:

```rust
use std::path::Path;
use rlc_demux::{Demuxer, FfmpegDemuxer};

fn inspect(path: &Path) -> rlc_core::Result<()> {
    let demux = FfmpegDemuxer::open(path)?;
    println!("{}: {} streams", demux.info().container, demux.info().streams.len());
    Ok(())
}
```

`Packet` timestamps retain their time base; `_us` values are signed microseconds.
Unknown timestamps/durations use Option where specified. Seek and track changes
advance generations; consumers must not present stale-generation output. Public
VideoFrame planes/strides/dimensions must satisfy `validate` before GPU use.
`Player` uses interior mutability for output/presentation state and is not a
thread-shared control service; keep it on its owner thread. Do not assume it is
Sync, bypass its methods by mutating shared fields, or call UI/native window APIs
from arbitrary workers. Audio-bearing Player::open requires an available device.

`Player::next_video_frame` returns a due frame, not every decoded frame; repeated
calls and polling cadence affect presentation. `sync_metrics` reports scheduling
drift/drop observations, not display or acoustic loopback. Poll `check_error`
while driving playback. Dropping Player cancels and joins workers; account for
that lifecycle in embedding code rather than abandoning active handles.

The architecture document and source rustdoc own detailed invariants. Keep the
safety boundaries in demux/native-video/subtitle FFI intact. An embedding example
is not a sandbox for hostile files. Extend rustdoc when adding or changing public
APIs and validate the resulting docs with the command above.
