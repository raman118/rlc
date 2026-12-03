# Progress

- 2026-12-03: Audited workspace architecture, safety boundaries, CI, dependency gates and prior readiness records. Existing verification/packaging/fuzz tooling is substantial; no duplicate harness was added.
- 2026-12-03: Baseline formatting, workspace tests and strict Clippy passed. Strict dependency gates failed as recorded in [VERIFICATION.md](VERIFICATION.md).
- 2026-12-03: ENG-001 changed the isolated decode sandbox namespace selection. Independent security review found reachable abstract Unix sockets in the first revision; socket creation and outbound calls were then denied. Local decode and expanded denial probes passed; hosted CI remains outstanding.
- 2026-12-03: ENG-002 updated `pin-project-lite` to non-yanked 0.2.19. Strict cargo-audit passes.
- 2026-12-03: ENG-003 removed the crossfont/dwrote path through winit's title-free Wayland decoration feature. Strict cargo-deny and cargo-audit pass; no policy exception was added. The Wayland visual limitation is recorded.
- 2026-12-03: ENG-004 makes disconnected seek enqueue terminal and adds a regression. The full local validation harness passed all 11 checks, including feature variants.
- 2026-12-03: Local checkpoint `62cb2e0` records context, sandbox, dependency and seek changes. Began ENG-005 by reviewing the SEC-02 design and `rlc info` path; native parsing still runs in the caller process. A real isolation step needs a packaged child runtime and bounded IPC, so no preflight-only change was claimed as progress toward closure.
- 2026-12-03: Recovered the Liquid Glass implementation, runtime captures and release comparison. Added keyboard tooltips, menu/dialog focus restoration and shortcut handling. Strict dependency checks passed after removing the AccessKit experiment. The Linux screen-reader bridge remains open.
- 2026-12-03: Enabled the isolated Linux x86-64 metadata worker for public `rlc info`. Verified fail-closed launcher behavior and native and Flatpak packages. Preserved remaining isolation requirements in the deferred tasks.
- 2026-12-03: Added a persistent blocker recovery protocol and queue selector. ENG-001, ENG-005 and REL-05 require separate review. The selector skips their work and advances independent UI, playback, accessibility, testing, performance, packaging and documentation tasks in that order.
- 2026-12-03: Finished the Linux visual review, matched release comparison, Wayland capture recheck and installed Flatpak playback smoke. Verified the selector and retained ordinary blockers for the Linux accessibility bridge and Windows/macOS runtime evidence.
- 2026-12-03, UI-008: Refined the welcome lens and identity, grouped the open action and shortcut, and aligned recent media names with format metadata. Reviewed clean and populated welcome states.
- 2026-12-03, UI-008: Tightened the playback dock, added a seek preview and stable time fields, adjusted track menu placement, and fitted the playlist to its entries. The compact iteration now shows both entries of a two-item playlist.
- 2026-12-03, UI-008: Reworked Settings with a segmented appearance selector and accessible switch rows. Refined reading-surface tint and shadow, checked the compact layout and preserved shortcut priority and focus restoration.
- 2026-12-03, UI-008: Completed the Linux desktop review and 31-check validation. All twelve matched release runs presented 359 frames with zero reported drops. Recorded the launch captures and verification results, and prepared the local polish checkpoint.
- 2026-12-04: Established the Linux v0.1.0 release queue and pre-publication
  draft. Fixed recoverable open errors for media and playlists. Declared missing
  Fontconfig and dynamic X11 dependencies and added Pacman's file integrity
  manifest.
- 2026-12-04: Verified the source checkpoint in the full local harness,
  recorded original-media and generated fixture results, and captured eight
  authentic release screenshots. Ran clean Arch package install, X11 and
  Wayland playback and uninstall, and checked the candidate asset hashes.
- 2026-12-04: Updated release and distribution documentation, including website
  asset metadata. Preserved public release blockers and left publication
  disabled.
