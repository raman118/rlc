# VLC reference map

Reference checkout: ../vlc relative to the rlc repository on the initial machine.
Inspected revision: e5aa327883e2724560d20680789ddeb3422468b1.
Paths below are relative to that VLC checkout. This records architectural
inspiration only; rlc uses original Rust and is not a translated VLC port.

| rlc component | VLC reference | Architectural lesson |
| --- | --- | --- |
| rlc-core | include/vlc_es.h, include/vlc_frame.h, include/vlc_tick.h, src/clock/clock.h | Explicit formats/timestamps; distinguish stream and system time. |
| rlc-demux | include/vlc_demux.h, include/vlc_es_out.h, modules/demux, src/input/es_out.h | Demux emits elementary streams; probe and seek are separate controls. |
| rlc-codec | include/vlc_codec.h, modules/codec, src/input/decoder.h and decoder.c | Decoder ownership, output callbacks, explicit drain versus flush. |
| rlc-audio | include/vlc_aout.h, src/audio_output/output.c and dec.c, modules/audio_output | Separate device output from decode/filtering; report device timing. |
| rlc-video | include/vlc_vout.h, src/video_output/video_output.c, display.c and control.c, modules/video_output | Presentation deadlines, lateness decisions and output control. |
| rlc-player | src/input/input_internal.h, input.c, control.c, es_out.c; src/clock/clock.h and clock.c | Input/control separation, track routing, master clock, pause and discontinuity coordination. |
| rlc-subs | src/video_output/vout_subpictures.c, modules/codec/subsdec.c, modules/codec/libass.c | Subtitle cues belong to the presentation timeline. |
| apps/rlc | src/player, modules/gui | User actions control the player through a distinct interface. |

Phase 0 inspection focused on demux control contracts, decoder ownership and
pause/drain contracts, input state/events, clock master/reset/delay contracts,
audio output ownership and video lateness handling. Remaining paths are a map
for later focused reading, not a claim of exhaustive review.

rlc deliberately uses a small static trait-based backend layer instead of VLC's
module loader and C object/callback system. Queue budgets, generation-tagged
seeks and the Rust state machine are rlc design decisions.

Phase 3: decoder send/receive/drain/flush adapters now live in rlc-codec;
rlc-audio owns swresample and cpal, while rlc-player owns workers and controls.
The original generation/cancellation design is exercised by the device test.

Phase 4: rlc-codec now also owns video decode and frame extraction. rlc-video
owns YUV GPU conversion/presentation; rlc-player schedules with a bounded frame
queue, and apps/rlc owns the winit event loop and keyboard commands.

Phase 5: clock scheduling/state types reside in rlc-core; discontinuity, EOF
generations and audio track routing reside in rlc-player. Device stream reset
belongs to rlc-audio, distinct from codec flush in rlc-codec.

Phase 6: apps/rlc/ui.rs maps GUI actions to the same player controls as keyboard
input. The window owns egui input/state and GPU overlay lifetime; these concerns
remain outside codec/demux/output timing internals.

Phase 7: rlc-subs/lib.rs owns SRT parsing and embedded text extraction; render.rs
is the isolated libass FFI boundary. apps/rlc/subtitles.rs owns bounded loading,
source cancellation and egui raster lifetime. Media time comes from rlc-player.

Phase 8: rlc-codec/vaapi.rs is the optional FFmpeg hardware device/format/transfer
FFI boundary; rlc-video still owns GPU presentation. apps/rlc/config.rs and
playlist.rs provide bounded configuration and local playlist parsing. Packaging
and benchmark tooling are project resources, separate from the runtime crates.

Distribution tooling is original RLC infrastructure. `packaging/` and its
platform launcher shells are not copied or translated from VLC packaging;
FFmpeg/libass are independent native dependencies. See DISTRIBUTION.md for
formats, integration points and platform verification status.
