# Delivery phases

After every implementation phase: run cargo fmt, cargo clippy -- -D warnings,
and cargo test; fix failures, commit, push a phase branch and open a pull request.
Report what exists, what was actually verified, and what comes next, then
continue to the next phase without requesting permission (updated user
instruction). Never merge a PR without authorization.
The user authorized pushes and PR creation on 2026-11-30.

Phase 0 has no Cargo workspace: attempt the requested checks and record that
no manifest exists rather than claiming a pass. An empty repository needs one
empty bootstrap commit on main so the documentation branch can open a PR.

| Phase | Deliverable | Validation gate |
| --- | --- | --- |
| 0 | Architecture, VLC map, local recon, phase plan | Read reference and run environment probes; no application code. |
| 1 | Workspace/crates, CI, README, LGPL-2.1-or-later LICENSE and metadata, gitignore | fmt, warning-free clippy, tests; CI mirrors these commands. |
| 2 | rlc info, demux traits/backend | Compile binding against installed FFmpeg; generate tiny lavfi fixture in tests; assert streams/duration and error cases. |
| 3 | Audio decode/resample/cpal, terminal pause/volume/seek | Sample accounting and resampling tests, cancellation/seek tests, actual playback; evaluate symphonia. |
| 4 | Video decode/winit/wgpu, audio-master presentation | Timing decisions and color/stride checks, actual A/V and video-only playback. |
| 5 | Sync/seek/EOF/stream switching/corruption hardening | Stress full queues, repeated seeks, decoder drain; signed drift metric and measured playback. |
| 6 | egui controls, tracks, fullscreen, file drop | Exercise controls against real playback and state events. |
| 7 | External/embedded SRT then ASS/SSA | Cue timing/parser tests and seek/render checks; choose ASS renderer after evaluating fidelity. |
| 8 | Optional VAAPI, playlist, config, packaging, benchmarks | Feature-on/off builds; same-file CPU/drop measurements against installed mpv/VLC, report hardware and limitations. |

Keep architecture/map current. Do not substitute an untested stub for a phase
feature. If display, hardware or fixtures prevent validation, document precisely
what was not exercised. Cross-platform support is a target until built/tested.
