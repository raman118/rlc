# Changelog

## 0.1.0 (unreleased)

### Playback

- Open local media from the graphical picker, by dropping a file, through the
  desktop’s Open With action, or from the command line.
- Play, pause, replay, seek, change volume or mute, adjust playback speed, and
  select audio tracks. Add external SRT or ASS/SSA subtitles or select an
  embedded text track.
- Play local M3U/M3U8 playlists with automatic advance, Previous and Next, and an
  optional repeat setting.

### Desktop

- Liquid Glass welcome screen, playback controls, playlist and settings with
  keyboard navigation and a fullscreen mode.
- Recently played files and saved appearance preferences, including reduced
  motion, reduced transparency and high contrast.
- Original desktop icon, application launcher entry and Linux file
  associations.

### Distribution

- Linux x86-64 candidate tooling for Pacman, DEB, RPM, Flatpak, AppImage and
  portable tarball packages, plus a per-user shell installer.
- Native packages bundle FFmpeg and libass and provide license notices and
  build metadata. Package formats have different levels of installation
  evidence. See [distribution status](docs/DISTRIBUTION.md).
- Public release remains blocked. See [release notes](RELEASE_NOTES.md) for
  scope and [engineering state](docs/PRODUCTION_READINESS.md) for gate status.

### Development

- Added infrastructure for package signing and release workflows, Windows and
  macOS package generation, contribution policies and dependency checks.
- Added generation checks, bounded queues, interruption and deadline handling
  at native media boundaries. See the [readiness audit](docs/PRODUCTION_READINESS.md).
