# Verification evidence

2026-12-03, Linux x86_64, working tree initially clean:

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Pass |
| `cargo test --locked --workspace` | Pass (default tests; ignored hardware/media tests excluded) |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Pass |
| `target/audit-tools/bin/cargo-deny check licenses sources` | Fail: `dwrote 0.11.5` MPL-2.0 rejected; sources pass |
| `target/audit-tools/bin/cargo-audit audit --deny warnings --db target/advisory-db` | Fail: yanked `pin-project-lite 0.2.18`; no vulnerability reported |
| `python3 tools/sandbox_decode.py target/test-media/headless/fixture.mkv --output target/validation/sandbox-decode-current.json` | Pass after ENG-001 |
| `python3 tools/sandbox_probe.py --output target/validation/sandbox-denial-current.json` | Pass after ENG-001: file isolation, read-only mount, Internet/Unix socket and fork denial, limits |

`tools/validate.py` and `.github/workflows/ci.yml` remain the full reproducible validation gates. Feature-matrix, release, fuzz and platform checks were not rerun in this session.

## 2026-12-03 autonomous cycle

- `python3 tools/validate.py --output target/validation/autonomous-2026-12-03`: all 11 checks passed, including locked format, strict Clippy, workspace tests and `vaapi,pipewire` feature variants. Machine-readable results and logs are under the ignored target directory.
- `target/audit-tools/bin/cargo-deny check licenses sources`: pass; no MPL policy change.
- `target/audit-tools/bin/cargo-audit audit --deny warnings --db target/advisory-db`: pass, 422 packages scanned.
- `python3 tools/sandbox_probe.py --output target/validation/sandbox-denial-current.json` and `python3 tools/sandbox_decode.py target/test-media/headless/fixture.mkv --output target/validation/sandbox-decode-current.json`: pass locally.
- `python3 tools/license_inventory.py --output target/licenses/autonomous-2026-12-03`: generated 407-package inventory; corresponding notice files remain missing for `dispatch@0.2.0` and `ffmpeg-sys-next@9.1.1` (existing release work).
- Hosted CI, Wayland visual execution, Windows/macOS execution and production native parser isolation remain unverified.
