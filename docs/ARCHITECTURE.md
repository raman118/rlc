# rlc architecture

Status: Phase 1 workspace skeleton; no playback implementation or verification yet.
rlc is an original Rust media player inspired by VLC architecture, not a port.
VLC source is read-only reference; do not copy or mechanically translate it.
Project license: LGPL-2.1-or-later (see LICENSE and workspace Cargo metadata).

## Scope and dependencies

Linux first, with portable interfaces for Windows and macOS. Local audio/video,
seek, pause, volume, and subtitles are the initial product scope.
Use a stable Rust Cargo workspace, edition 2021 or newer. Keep FFmpeg behind
Demuxer and audio/video Decoder traits. Start by building ffmpeg-next against the
installed libraries; evaluate ffmpeg-the-third if that fails. Neither binding's
compatibility with this machine's FFmpeg 9 is verified yet. Do not select a
binding based only on its name or assumed version support.

Keep cpal, winit + wgpu, thiserror in libraries, anyhow in the binary, and tracing.
Start with swresample for channel/sample format/rate conversion. Consider rubato
only if a concrete need arises. Evaluate symphonia as an optional audio backend
in Phase 3: compare format coverage, timestamp/seek behavior, dependencies, and
maintenance cost; it is not required for initial playback. Start with keyboard
controls; integrate egui after the pipeline is stable.

## Crate boundaries

- rlc-core: backend-independent stream IDs, signed timestamps and rational time
  bases, Packet/Frame metadata, MediaClock, PlayerState, commands/events, errors.
- rlc-demux: Demuxer trait, probing, stream discovery, packet reads, seeking;
  one worker owns the format context.
- rlc-codec: Decoder traits and FFmpeg adapters; separate audio/video workers
  own their respective contexts, receive packets, drain and flush explicitly.
- rlc-audio: resampling, device negotiation, bounded sample ring, cpal callback,
  volume and device timing observations.
- rlc-video: plane uploads, YUV-to-RGB shader, aspect ratio and presentation;
  preserve plane strides and color range/matrix metadata.
- rlc-player: state machine, worker lifecycle, stream selection, synchronization,
  queue budgets, error handling and command coordination.
- rlc-subs: subtitle timelines, parsers, embedded/external track handling and
  rendering hooks; no dependency on the player orchestration.
- apps/rlc: CLI, window event loop on main thread, input mapping and later egui.

Dependencies point toward core; player composes the backend crates. Core must
not expose FFmpeg types. Determine an explicit owned buffer/codec-parameter
adapter before implementing the backend, retaining timing metadata and avoiding
unnecessary pixel copies. Traits cover actual backend needs, not a VLC plugin
system. Any FFI unsafe code must be isolated and documented.

## Data flow and control

Local file -> demux worker -> bounded audio/video packet queues -> separate
codec workers -> bounded PCM ring / bounded video-frame queue -> outputs.
The main thread services window events and video presentation. No unbounded
queues. Bound packet buffering by bytes as well as count; bound PCM by duration
and video by frame count/bytes. Set initial budgets in the playback phases,
then measure stalls, latency and memory before tuning them.

Player commands travel separately from media data. Full packet queues must not
prevent seek, stop or shutdown: workers need interruptible sends and control
checks. Keep a fixed small command capacity, coalesce repetitive seeks/volume
updates, and preserve stop/flush delivery. Never block the audio callback: no
allocation, locking, logging, resampling or decoder work there. On underrun,
write silence and report it through bounded/atomic observations.

States: Idle -> Opening -> Playing <-> Paused; Seeking returns to the requested
playing/paused state. Draining -> Ended occurs only after decoder and output
drains. Fatal errors enter Error; stop cancels work and joins all workers.
The UI submits commands and observes events; it does not mutate codecs.

## Clock and synchronization

Store timestamps with explicit time bases, preserve unknown PTS and negative
start times, and use checked conversion to a common signed media timeline.
Use audio as master when present. Estimate audible position from consumed media
samples and output latency/device callback timing, not demux progress or samples
merely enqueued. Silence during underrun does not count as consumed media.
Freeze the clock on pause; resume by rebasing the monotonic anchor. Video-only
playback uses a monotonic master. Audio ending before video needs a continuous
handoff to that master.

Schedule video PTS against the master: hold the current frame when early, drop
sufficiently late frames to catch up, and log signed drift and drop counts.
Thresholds will be measured and tested rather than copied from VLC. Audio drift
correction must remain separate from video scheduling; begin with accurate
sample/latency accounting before adding adaptive resampling.

## Seek, discontinuities and EOF

Each seek/track change increments a generation carried by packets, frames and
PCM blocks. Cancel blocked production, quiesce consumers, clear output queues,
flush codecs/resampler, seek demux to a preceding keyframe and acknowledge the
new generation before resuming. Decode preroll, discard video before target and
trim audio to target. Consumers reject obsolete generations, including partially
consumed PCM. Already submitted hardware samples cannot be retracted merely by
clearing the ring: reset/drain the device as supported and explicitly measure
residual latency. Never claim stale-audio-free seeking without testing it.

EOF is distinct from error: drain codecs, then resampler, then output buffers.
Corrupt packets may be skipped with diagnostics where the backend permits;
unrecoverable I/O/device failures become player events. Shutdown must wake all
blocked workers. Subtitle cues obey the same seek generation and media clock.

## Validation

Use deterministic clock/state tests with synthetic time, bounded queue and
cancellation tests, generated FFmpeg samples, and measured playback checks.
Test pause/resume, repeated seeks while full/paused, EOF, missing PTS, nonzero
start times, audio-only/video-only media, unequal track lengths, device underrun,
and corrupt input. Keep automated assertions distinct from manual observation.
See PHASE-PLAN.md for delivery gates and RECON.md for this machine's evidence.
