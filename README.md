<p align="center"><img src="packaging/assets/io.github.raman118.rlc.svg" width="96" height="96" alt=""></p>

# RLC

RLC is an open-source desktop player for local video and music, written in Rust. Drop a film onto the window, choose an audio or subtitle track, and switch to fullscreen. The playback controls fade while you watch.

[Project website](https://rlc-website-d8s.pages.dev/) · [User guide](docs/USER_GUIDE.md) · [Supported media](docs/MEDIA_FORMATS.md)

| Platform | Availability |
| --- | --- |
| Linux x86-64 | Development preview. Build from source using the steps below. |
| Windows | Launching soon |
| macOS | Launching soon |

## Install on Linux

Use an X11 or Wayland desktop with working graphics and audio. RLC 0.1.0 is an unpublished package candidate. You can install the player from a source checkout today.

1. Install Git, Cargo and the native development libraries for your distribution. The [Linux setup guide](docs/DEVELOPMENT.md#linux-development-setup) lists the tested Rust version, Ubuntu dependencies and Arch equivalents.
2. Clone the repository. If your distribution needs the bundled libass build, run the setup guide’s libass commands from inside this checkout, in the same shell.

   ```sh
   git clone https://github.com/raman118/rlc.git
   cd rlc
   ```

3. Install the binaries into your Cargo bin directory and start the desktop player.

   ```sh
   cargo install --locked --path apps/rlc --bins
   rlc gui
   ```

   With Cargo’s default install location, you can also launch the player with `~/.cargo/bin/rlc gui`. If you built libass under the checkout, keep that directory and export the setup guide’s `LD_LIBRARY_PATH` when launching from a new shell. To remove this installation, run `cargo uninstall rlc`.

If a maintainer supplied an Arch package, AppImage or portable archive, follow the [package installation and checksum instructions](docs/DISTRIBUTION.md#linux).

## Playback

- Open a file with **Ctrl+O**. Use **Space** to pause or resume and **F** for fullscreen.
- Switch audio tracks, select embedded text subtitles, or open an external SRT or ASS/SSA file.
- Open a local M3U or M3U8 playlist and move between entries with the previous and next controls.
- Adjust playback speed, contrast, motion and transparency from the player.

For playback or setup problems, start with [troubleshooting](docs/TROUBLESHOOTING.md).

## Development

See the [developer guide](docs/DEVELOPMENT.md) for build dependencies and tests, and the [architecture overview](docs/ARCHITECTURE.md) for the playback pipeline. Contributions follow the [contributor guide](CONTRIBUTING.md). Report bugs through [GitHub Issues](https://github.com/raman118/rlc/issues) and security concerns through the [security policy](SECURITY.md).

RLC is licensed under [LGPL-2.1-or-later](LICENSE).
