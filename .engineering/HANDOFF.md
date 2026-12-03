# Resume

Read [STATE.md](STATE.md), [TASKS.md](TASKS.md), [PROGRESS.md](PROGRESS.md),
[BLOCKERS.md](BLOCKERS.md) and [VERIFICATION.md](VERIFICATION.md). Inspect
`git status --short --branch` and run
`python3 scripts/engineering/tasks.py next`. The Linux release mission is
recorded on `rel/resume-blocker-audit`. Preserve historical checkpoints and
validation evidence. Push, publication, tagging and deployment require explicit
authorization.

The local Arch x86-64 candidate is in `target/release-v0.1.0/candidate/`.
It was built from `243f27c` using the native prefix verified by the existing
packager. The full check report is in
`target/release-v0.1.0/validation-candidate/results.json`. Clean Arch install,
desktop, and removal logs are in `target/release-v0.1.0/`, screenshots in
`target/release-screenshots/captures/`, and detailed runtime QA in
`target/final-release/playback/`. Website download metadata is in
`target/release-v0.1.0/website.json` with visibility disabled.

Before publication, resolve and independently verify deferred ENG-001, ENG-005
and REL-05 only after their separate review. Keep existing security controls.
Complete the exact distributor source/notice obligations for the released
payload, arrange hosted and independent release verification, and close the
physical A/V and 24-hour soak gates. The production audit lists the broader
signing, platform and failure-injection requirements. The release queue records
the separate cross-distro clean-install work.

Use `git -C target/release-v0.1.0/package-worktree rev-parse HEAD` to identify the
package worktree. Candidate artifacts are ignored build outputs. Check
`sha256sum -c SHA256SUMS` from their directory; rebuild and requalify any
artifact whose source, runtime inputs or bytes change.
