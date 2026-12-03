# Engineering state

As of 2026-12-04, RLC 0.1.0 has an unpublished Arch Linux x86-64 candidate
with passed clean Pacman installation/removal and graphical X11 and Wayland
playback. [Production readiness](../docs/PRODUCTION_READINESS.md) remains
**NO-GO**. The package, source archives and checksums are under
`target/release-v0.1.0/candidate/`. The exact source checkpoint is `243f27c`.

The release queue is in [TASKS.md](TASKS.md). [VERIFICATION.md](VERIFICATION.md)
records the executed checks, package hash and remaining coverage. There are no
eligible tasks for automatic continuation. ENG-001, ENG-005 and REL-05 remain
deferred pending separate review. The Linux x86-64 metadata worker passed
package smoke, while playback and subtitle process isolation, hosted sandbox
execution and the historical cumulative subtitle RSS finding remain open.
Distributor obligations, physical A/V loopback, and the 24-hour soak also
remain incomplete. Linux screen-reader support is blocked on the adapter
dependency audit.

Only the current Arch package completed clean desktop qualification. Previous
Flatpak evidence and the current isolated portable installer evidence are
recorded separately. Other distro packages and broader platform coverage
remain pending. [Release notes](../RELEASE_NOTES.md) and
[distribution](../docs/DISTRIBUTION.md) distinguish these scopes.

Architecture: [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md). Product scope:
[README.md](../README.md), [ROADMAP.md](../ROADMAP.md).
