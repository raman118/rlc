# User guide

RLC plays local media. Installable package status and removal instructions live
in [DISTRIBUTION.md](DISTRIBUTION.md). Only Linux has playback execution evidence;
packaging definitions do not certify Windows/macOS compatibility. The current
player is not approved for production or hostile-media use.

## Open and control media

Launch the desktop entry, `rlc`, or `rlc gui` to see the welcome screen. Choose
**Open file** to browse local folders or enter a path. You can also drop a media
file onto the window or reopen a recently played title.
`rlc gui /path/to/movie.mkv` is the desktop integration entry point.

```sh
rlc info /path/to/movie.mkv
rlc play /path/to/movie.mkv
rlc play /path/to/movie.mkv --sub /path/to/captions.srt
rlc playlist /path/to/list.m3u
rlc audio /path/to/music.flac
rlc --help
rlc --version
```

On Linux x86-64, `rlc info` runs metadata inspection in a sandboxed child.
Native installations need Bubblewrap and user namespaces. Flatpak uses its
session portal. The command returns an error if the sandbox cannot start.

The floating dock provides playback, a timeline, five-second skip buttons,
volume and mute, playback speed, audio tracks, subtitles, and fullscreen. It
hides after inactivity while media is playing. Move the pointer or use a playback
shortcut to reveal it. Seek commits when you release the timeline. Playback speed
ranges from 0.5× to 2×, with audio pitch following speed. The window stays open at
the end for replay. `--exit-at-eof` closes it after completion for smoke tests and
benchmarks.

| Key | Action |
| --- | --- |
| Ctrl+O or Command+O on macOS | Open file |
| Tab / Shift+Tab | Move focus between controls |
| Space | Activate the focused control, or pause/resume playback |
| Left / Right | Seek backward/forward five seconds |
| Up / Down | Lower/raise volume |
| F | Toggle fullscreen |
| Escape | Dismiss a dialog, menu, or playlist. Exit fullscreen or quit when no overlay is open. |
| Q | Quit |

Graphical keyboard shortcuts respect text-entry focus. The `audio` command uses
terminal input and supports pause, seek, volume and quit; fullscreen is a window
control. It requires an interactive terminal. Its current implementation does not
apply configuration settings to terminal playback, even though config is parsed.

On Wayland compositors that use client-side decorations, the window controls and
border remain, but the decoration does not draw title text. The window title is
still sent to the compositor for its task switcher and window management.

## Subtitles and tracks

For an external SRT or ASS/SSA file, use `play --sub FILE`, drop the subtitle file,
or choose **Load subtitle file** in the dock’s **Subtitles** menu. Select embedded
text tracks in the same menu. Embedded loading scans a separate demux
context with bounded event/font collection, so it can take time on large files.
Bitmap subtitles are unsupported. Fonts and libass affect shaping/rendering;
complete ASS conformance has not been established.

Use the audio selector for available audio tracks. Track changes reset the seek
timeline and audio output. The player does not implement video-track selection.

## Playlists and configuration

M3U/M3U8 files contain UTF-8 local paths, one per entry. Relative entries resolve
against the playlist directory; network URLs are rejected. Blank lines/comments
are ignored. Limits are 1 MiB and 5,000 entries. Playback advances at EOF;
Open the playlist from the top-right actions to choose an entry or use Previous
and Next. The `repeat` configuration setting permits looping.

Settings offers System, Light and Dark appearance, plus Reduce motion, Reduce
transparency, and High contrast. RLC saves these preferences and up to six
recent paths locally in `recent.toml`, next to the default config file.
**Clear recently played** removes the stored paths. An explicit `[interface]`
section in the loaded config overrides saved appearance preferences on launch.

RLC reads `config.toml` without rewriting it. It rejects unknown keys, invalid
ranges, nonregular files, and configuration larger than 64 KiB.
`play` and `playlist` accept `--config /path/to/config.toml`. The `gui`
command loads the default path.

| System | Default path |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/rlc/config.toml`, otherwise `~/.config/rlc/config.toml` |
| Windows | `%APPDATA%/rlc/config.toml` |
| macOS | `~/Library/Application Support/rlc/config.toml` |

See [config.example.toml](../config.example.toml): volume 0–2 (default 1),
start_paused/repeat booleans, window_width 160–8192 (default 960), and
window_height 120–8192 (default 540). The GUI requests a minimum of 360×320
logical points from the window manager. Adjusting volume above 1 may clip audio.
Optional VAAPI builds use `RLC_VAAPI_DEVICE` to select a Linux render device;
frames still pass through CPU memory. See distribution and benchmark docs for
what has actually been tested and the [troubleshooting guide](TROUBLESHOOTING.md)
for diagnostics.

### Linux audio backends

The default build uses ALSA, including `pipewire-alsa` when the system routes ALSA to PipeWire. Build with `--features pipewire` for CPAL native PipeWire (requires PipeWire >=0.3.53 development libraries; Ubuntu 22.04 default release builds keep ALSA for baseline compatibility).

Set `RLC_AUDIO_HOST=PipeWire` or `RLC_AUDIO_HOST=ALSA` to select an available backend. `RLC_AUDIO_DEVICE` selects an output device by its reported name. Without a device override, the default stream can follow server device changes; a specifically selected device disappearing is reported as a device error. Unknown hosts/devices fail with an explicit error.
