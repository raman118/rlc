# Changelog

Significant user-visible changes are collected here. No GitHub releases were
published as of the 2026-12-01 infrastructure inspection. `0.1.0` is the current
workspace development version; the entries below do not imply a released binary.

## Unreleased

### Added

- Rust workspace with local media probing, audio/video playback, audio-master
  scheduling, seeking, pause/volume controls and graphical controls.
- Local playlists, read-only configuration, embedded/external SRT and ASS text
  subtitles, and optional Linux VAAPI decoding.
- Desktop launch entry points and original application icons.
- Distribution tooling for Linux AppImage/Flatpak/DEB/RPM/AUR, Windows portable
  ZIP/EXE/MSI/WinGet and Intel/ARM macOS app bundles/DMGs/Homebrew recipes.
- Per-user verified shell installation, native Pacman packages, repository
  staging, an original play-orbit icon with reproducible exports, optional
  Windows desktop shortcuts and a user-first installation README.
- Contribution, conduct, security and governance policies; issue/PR templates,
  dependency update configuration and locally validated infrastructure automation.

### Changed

- Playback and native frame boundaries include generation checks, bounded queues,
  interruption/deadline handling and validation described in the readiness audit.

### Known limitations

- Production release remains NO-GO. Native parsing isolation, the failed aggregate
  subtitle resource campaign, wider device/sync testing and strict dependency
  maintenance warnings remain unresolved; see [the audit](docs/PRODUCTION_READINESS.md).
- Only Linux has execution evidence. Windows/macOS runtime compatibility,
  Flatpak execution, signing/notarization and complete redistribution compliance
  remain unverified; see [distribution status](docs/DISTRIBUTION.md).
- New GitHub settings and community channels require the documented activation
  steps; adding these files does not enable them remotely.
