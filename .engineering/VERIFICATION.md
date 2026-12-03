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

## 2026-12-03 Liquid Glass playback backend

- `cargo test --locked -p rlc-core -p rlc-audio -p rlc-player` passed 18 active tests on Linux x86_64. The new checks cover rate-scaled clocks, complete PCM frames across seek generations, fractional frame stepping, and speed changes across paused seek and EOF. `cargo clippy --locked -p rlc-core -p rlc-audio -p rlc-player --all-targets -- -D warnings` passed. Logs are under `target/liquid-glass/backend/`.
- The two opt-in output-device tests passed. After resuming from a paused seek, the final 1,500 ms of the generated WAV reached detected EOF in 969 ms of wall time at 2×, including audio tail detection. Rate changes preserve the seek generation. Audio pitch follows speed.
- `local_media_seek_pause_and_eof` passed on the read-only `24. Consistent Hashing.mp4` in `/home/raman/system-design/`. The test verified a paused preview, playback and handle closure over the final 1.5 s at 1×. The recorded run showed 9 resumed frames, 1 late drop and 229,715 µs maximum absolute scheduling drift. This late-seek smoke result measures the player scheduler and is separate from the steady-state GUI comparison. [Test output](../target/liquid-glass/backend/real-media.log).

## 2026-12-03 Liquid Glass runtime and performance

- Inspected the captured running player on Linux at 960×540, 370×330 and fullscreen. The review covered welcome and recent entries, drop and file-picker opening, playback and auto-hide, the queue, audio and subtitle selection, settings, bright and dark frames, both appearances, reduced transparency, high contrast and reduced motion. The X11 fullscreen window grew from 960×540 to 1440×900 and restored its original geometry on Escape. [Review captures](../target/liquid-glass/review/).
- Fresh X11 keyboard checks exercised Tab, Shift+Tab, Enter, Space and Escape. Focused controls showed tooltips, the speed menu restored focus on close, and Settings restored focus to its trigger. Playback shortcuts were suppressed with the menu or dialog open. [Keyboard captures and log](../target/liquid-glass/runtime/).
- Reopened the compact playlist, Settings and file picker in the current build at 370×330 with light appearance, High Contrast, Reduced Motion and Reduced Transparency. Inspected control and timeline bounds, playlist selection and text field focus. [Compact captures](../target/liquid-glass/runtime/compact-proof.png).
- Both Weston Wayland runs on Intel Vulkan reached EOF with 359 frames and zero reported drops. One capture in the first run showed horizontal artifacts in the video and chrome. The anomaly did not recur in four captures of the same clip and backend, with the dock visible and hidden. [Recheck captures](../target/liquid-glass/runtime/wayland-recheck-proof.png), [playback log](../target/liquid-glass/runtime/wayland-recheck.log).
- The Linux AT-SPI adapter experiment compiled but introduced three denied RustSec maintenance advisories through AccessKit's D-Bus dependencies. The adapter experiment was removed. Strict `cargo-deny` and `cargo-audit` pass on the retained tree. Platform screen-reader testing remains open. [Dependency logs](../target/liquid-glass/dependencies/).

Three release runs per profile used the same 12-second lecture excerpt, 960×540 Xvfb window, NVIDIA Vulkan adapter and software decode. CPU is a percentage of one logical core. RSS is the maximum resident set per process. Values show median and range across the three runs. [Comparison JSON](../target/liquid-glass/perf-resume/comparison.json).

| Profile | CPU % | Peak RSS KiB | Frames per run | Reported drops per run | First upload observation, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 106.47 (104.73–106.52) | 215,520 (215,104–215,964) | 359 | 0 | 424 (404–445) |
| Dock visible | 106.37 (106.07–106.49) | 214,140 (214,100–267,380) | 359 | 0 | 464 (424–484) |
| Dock auto-hide | 106.22 (106.19–106.64) | 213,988 (213,948–214,240) | 359 | 0 | 445 (444–464) |

The visible profile used pointer motion to keep the dock exposed. First upload is an upper bound observed from the process log. Maximum absolute logged scheduling drift was under 9.81 ms across the nine runs. Median device-latency estimates were about 166 ms. Input-to-display and physical loopback latency were outside the measurement.

## 2026-12-03 continuation and package checks

- `python3 tools/validate.py --device --stress 20 --output target/validation/resume-production` passed all 31 checks, including both feature variants, repeated seek/queue tests and device-output tests. [Validation results](../target/validation/resume-production/results.json).
- The public Linux x86-64 `rlc info` passed its namespace-gated integration test, including missing Bubblewrap and invalid-input rejection. It matched the prior command's output across five generated compatibility files and 35 read-only MP4s. [Media comparison](../target/distribution/resume-probe/corpus/summary.log).
- The existing native package smoke harness passed 26 checks across DEB, RPM, Pacman, tarball and AppImage. DEB, RPM and Pacman advertised the Bubblewrap dependency. Flatpak built from source, installed, produced isolated metadata, rejected invalid input and uninstalled locally. Hosted workflows remain pending. [Native package results](../target/distribution/resume-native-production/smoke/results.json), [Flatpak build](../target/distribution/flatpak-local/build-production.log).
- The installed Flatpak played a two-second audio/video fixture to EOF on Xvfb with NVIDIA Vulkan and 48 kHz stereo output. It reported 48 presented frames and zero drops. The bundle was removed afterward. [Flatpak GUI log](../target/distribution/flatpak-local/gui-playback.log).
- Before deferral, the existing ASS fuzzer with ASan-instrumented libass completed 3,000 cases in 53 s at 458 MiB reported RSS and 10,000 cases in 224 s at 561 MiB, retaining the 1 GiB limit. These runs preserve the earlier failure and leave its cause unresolved. [Campaign logs](../target/security/resume-ass/).
- The 17-test tools suite passed. The test queue persisted a simulated policy blocker, preserved its evidence, kept its dependent task pending and selected independent playback work. A security-scope task stayed outside automatic selection even when marked ready. [Queue test log](../target/engineering/recovery-tests.log).
- The workspace validation rerun after adding the queue tooling passed all 31 checks. [Recovery validation](../target/validation/resume-recovery/results.json).

## 2026-12-03 Liquid Glass polish

- Reviewed screenshots from the release application on Linux under X11 at 960×540, 370×330 and fullscreen. The compact recheck shows both queue entries and all three accessibility controls before scrolling. Reviewed light and dark appearance plus reduced motion, reduced transparency, and high contrast. [Welcome](../target/liquid-glass/polish/welcome.png), [light welcome](../target/liquid-glass/polish/welcome-light.png), [recent media](../target/liquid-glass/polish/recent.png), [queue](../target/liquid-glass/polish/queue.png), [compact queue](../target/liquid-glass/polish/compact-queue.png), [settings](../target/liquid-glass/polish/settings.png), [compact settings](../target/liquid-glass/polish/compact-settings.png).
- Exercised the keyboard file picker, recent media activation, pause, seek preview and commit, queue navigation, overlay reveal and auto-hide, and fullscreen entry and Escape exit. Verified the visible effect of selecting 1.25× speed, changing audio and subtitle tracks and muting. Used Tab, Shift+Tab, Enter, Space and Escape during the desktop checks. [Playback without controls](../target/liquid-glass/polish/playback.png), [controls](../target/liquid-glass/polish/controls.png), [seek preview](../target/liquid-glass/polish/seek-drag.png), [seek committed](../target/liquid-glass/polish/seek-committed.png), [bright frame and subtitles](../target/liquid-glass/polish/controls-bright.png), [selected audio track](../target/liquid-glass/polish/audio-selected.png), [embedded subtitle](../target/liquid-glass/polish/subtitle-selected.png), [interaction log](../target/liquid-glass/polish/functional-review.log).
- Ran the release player under nested Weston Wayland on Intel Vulkan. The 12-second clip reached EOF with 359 presented frames and zero reported drops. Inspected welcome and playback with exposed and hidden controls. [Wayland welcome](../target/liquid-glass/polish/wayland-welcome.png), [Wayland controls](../target/liquid-glass/polish/wayland-controls.png), [Wayland playback](../target/liquid-glass/polish/wayland-playback.png), [Wayland log](../target/liquid-glass/polish/wayland-playback.log).
- `python3 tools/validate.py --device --stress 20 --output target/validation/liquid-glass-polish` passed all 31 checks, including strict Clippy, workspace tests with default and optional features, repeated seek and queue checks, and device-output tests. One earlier GUI attempt lost the default audio device. The repeated GUI review used a per-process ALSA config pinned to the wired PipeWire output. [Validation results](../target/validation/liquid-glass-polish/results.json).
- Changed appearance with Enter and enabled reduced motion with Space in a keyboard-only Settings pass. Verified both changes in the isolated preferences file and focus on the Settings trigger after Escape. The 17-test engineering tools suite passed. [Keyboard toggle](../target/liquid-glass/polish/settings-keyboard-toggle.png), [restored focus](../target/liquid-glass/polish/settings-focus-restored.png), [tools test log](../target/liquid-glass/polish/tools-tests.log).

The pre-polish and polished release builds each ran three times with the dock kept visible and three times with auto-hide. All runs used the same 12-second read-only lecture excerpt, 960×540 Xvfb window, NVIDIA Vulkan adapter, software decode and wired 48 kHz stereo audio route. CPU is a percentage of one logical core. CPU and peak RSS show median and range. [Matched results](../target/liquid-glass/polish/perf/comparison.json).

| Build and dock state | CPU % | Peak RSS KiB | Presented per run | Reported drops per run |
| --- | ---: | ---: | ---: | ---: |
| Before, visible | 103.28 (103.05–103.68) | 214,056 (212,408–269,864) | 359 | 0 |
| Polished, visible | 103.37 (103.20–103.42) | 214,052 (211,692–214,516) | 359 | 0 |
| Before, auto-hide | 103.10 (102.99–103.14) | 213,932 (212,180–214,360) | 359 | 0 |
| Polished, auto-hide | 103.07 (102.90–103.29) | 214,136 (213,336–214,312) | 359 | 0 |

Maximum absolute logged scheduling drift was 9.894 ms across the twelve runs. First upload was observed within 484 ms. The run measures playback scheduling and process resource use. Windows, macOS and native screen-reader execution remain outside this evidence.

## Local Linux launcher icon

The workspace build was missing a per-user desktop entry and themed icon registration. Installed the existing RLC desktop entry and hicolor artwork for the current user, with the entry pointing to the workspace release binary. Desktop file validation passed and GTK resolved the RLC artwork at 24, 64 and 256 pixels. Launching through the desktop entry created a mapped Hyprland window with the matching app ID. [Icon lookup](../target/desktop-icon/icon-lookup.log), [launcher window](../target/desktop-icon/launcher-window.json).

## 2026-12-04 pre-push verification

- `python3 tools/validate.py --device --stress 20 --output target/validation/pre-push-all-changes` passed all 31 checks on Linux x86_64. This includes formatting, strict workspace Clippy, default and `vaapi,pipewire` tests, twenty queue/seek stress repetitions, and ignored audio-device playback tests. Machine-readable results and command logs are under the ignored `target/validation/pre-push-all-changes/` directory.
