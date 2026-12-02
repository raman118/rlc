# Progress

- 2026-12-03: Audited workspace architecture, safety boundaries, CI, dependency gates and prior readiness records. Existing verification/packaging/fuzz tooling is substantial; no duplicate harness was added.
- 2026-12-03: Baseline formatting, workspace tests and strict Clippy passed. Strict dependency gates failed as recorded in [VERIFICATION.md](VERIFICATION.md).
- 2026-12-03: ENG-001 changed the isolated decode sandbox namespace selection. Independent security review found reachable abstract Unix sockets in the first revision; socket creation and outbound calls were then denied. Local decode and expanded denial probes passed; hosted CI remains outstanding.
- 2026-12-03: ENG-002 updated `pin-project-lite` to non-yanked 0.2.19. Strict cargo-audit passes.
- 2026-12-03: ENG-003 removed the crossfont/dwrote path through winit's title-free Wayland decoration feature. Strict cargo-deny and cargo-audit pass; no policy exception was added. The Wayland visual limitation is recorded.
- 2026-12-03: ENG-004 makes disconnected seek enqueue terminal and adds a regression. The full local validation harness passed all 11 checks, including feature variants.
- 2026-12-03: Local checkpoint `62cb2e0` records context, sandbox, dependency and seek changes. Began ENG-005 by reviewing the SEC-02 design and `rlc info` path; native parsing still runs in the caller process. A real isolation step needs a packaged child runtime and bounded IPC, so no preflight-only change was claimed as progress toward closure.
