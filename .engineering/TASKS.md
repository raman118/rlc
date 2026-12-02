# Task queue

Priority order is P0 build/security failures, P1 playback correctness, P2 core architecture, P3 performance/platforms, P4 distribution/docs. Dependencies refer to task IDs here. Existing broader work remains in [ROADMAP.md](../ROADMAP.md) and [production readiness](../docs/PRODUCTION_READINESS.md).

| ID | Priority / risk | Objective and components | Dependencies | Acceptance / verification | Status and evidence |
| --- | --- | --- | --- | --- | --- |
| ENG-001 | P0 / high | Restore isolated decode CI on kernels that reject network loopback setup; `tools/sandbox_decode.py` | none | Decode succeeds and `tools/sandbox_probe.py` proves socket/fork denial; hosted CI succeeds | Local implementation done; both probes pass 2026-12-03. Hosted check pending. |
| ENG-002 | P0 / medium | Resolve yanked `pin-project-lite` without weakening strict audit; lockfile/dependencies | none | `cargo-audit audit --deny warnings --db target/advisory-db` passes | Done 2026-12-03; 0.2.19 locked, strict audit and workspace tests pass. |
| ENG-003 | P0 / medium | Remove the `dwrote` MPL-2.0 dependency path without weakening license policy; Wayland decorations | none | `cargo-deny check licenses sources` and strict audit pass; title limitation documented | Done 2026-12-03; winit `wayland-csd-adwaita-notitle` retains controls/borders and compositor title metadata. Native Wayland visual check remains open. |
| ENG-004 | P1 / medium | Make seek control enqueue failure leave a consistent player state; `rlc-player` | none | Disconnected-channel regression and workspace tests pass; full-queue preflight preserves state | Done 2026-12-03; failed enqueue persistently stops playback. |
| ENG-005 | P1 / high | Bound production native parser failure and resource use; FFmpeg/libass/player | none | Process isolation plus malformed input and resource tests | Open; isolated audit example is not production player isolation. |
| ENG-006 | P3 / high | Establish measured playback and install evidence on Windows/macOS | none | Native platform reports with playback, seek, subtitle, install tests | Blocked by unavailable platform hardware here. |
