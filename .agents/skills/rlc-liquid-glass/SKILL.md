---
name: rlc-liquid-glass
description: Design, implement, and verify RLC desktop GUI changes using the project's content-first Liquid Glass system. Apply to playback controls, window chrome, welcome, playlist, dialogs, accessibility, and rendering effects. Playback and CLI changes with no GUI impact use the normal engineering workflow.
---

# RLC Liquid Glass

Make the video the largest and most visually prominent surface. Maintain its original aspect ratio through resizing and fullscreen. Float controls over the video, leaving the picture clear when the controls hide. Use glass selectively for functional surfaces and keep content, rows, and the individual widgets inside a surface visually quiet. The empty canvas can feature an original RLC play lens, with text and recent items organized around the open action. Use Apple’s material behavior as inspiration and use original or appropriately licensed assets. [Apple’s materials guidance](https://developer.apple.com/design/human-interface-guidelines/materials) and [Meet Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/).

## Design tokens

Use the material tokens in `apps/rlc/src/glass.rs` and the shared UI layout and style in `apps/rlc/src/ui.rs`. These values describe the visual roles and nominal scale. Keep color, spacing and motion adjustments shared across the GUI.

| Token | Design value and usage |
| --- | --- |
| Stage | `#060D18`, a dark blue-black canvas. Media letterboxing remains black. |
| Dark material | `#0D1726` base, `#1A293B` directional light and `#B8E0FA` rim. |
| Light material | `#E4F0FA` base, `#F8FCFF` directional light and `#4A6A85` rim. |
| Action | `#80E8F6` in dark appearance and `#00526E` in light appearance. Reserve accent for the primary action, active timeline or focus. |
| Space | 4 / 8 / 12 / 16 / 24 / 32 logical points. Align content and controls to shared edges. |
| Corners | 12 points for compact controls and rows, 22–26 points for floating surfaces. Use concentric inner and outer radii where practical. |
| Type | One sans-serif family, 14–15 points for controls, 12–13 for secondary content and 32–44 for the welcome headline. Use stable-width playback times. |
| Input | Aim for 36–44 point desktop hit targets and a visible focus ring at least 2 points wide. Preserve semantic labels when an icon is the only visible content. |

## Materials and components

- Paint layered material with depth cues. Sample a coarse version of the content beneath floating controls where available. Blur the sample, adapt the tint to keep a stable foreground contrast, and add a soft shadow and a directional edge highlight. Approximate refraction with a subtle displacement toward curved edges when affordable. Keep playback imagery, subtitles and text sharp.
- Reserve the clearest material for the transport dock and small actions that sit directly over video. Use greater opacity for reading surfaces such as playlists, settings, menus and dialogs. For solid modes and unsupported hardware, preserve shape, edge hierarchy and action states with a contrast-safe fill and border.
- Retain platform window decorations and window-manager affordances. A compact in-canvas header can hold a file name and navigation actions. Keep a clear path to open media, including from the keyboard.
- Put the timeline across the transport dock, with elapsed and remaining time. Group play/pause and skip together and place secondary actions around them, using popovers where useful. Seek once on drag release. Keep the dock open while paused, during direct interaction and while an overlay or a focused control needs it. Reveal it after pointer motion or relevant keyboard input. Keep the subtitle region clear when the dock is exposed.
- Keep playlist titles left aligned and identify the current entry with shape, text or a symbol in addition to color. Settings, popovers, and dialogs should have clear labels, keyboard dismissal, and predictable focus when closed. Tooltips should remain available on focus and avoid covering the trigger or primary content.
- Give the welcome view one focal point. Present the open action and file-drop instruction together, expose real recently played entries as simple rows, and omit that group when history is empty.

## Motion and accessibility

- Prefer a damped spring with short travel for revealing controls and changing panel geometry. Target roughly 150–250 ms for ordinary transitions and keep the button response immediate. Drive animation from input or a state change and stop requesting animation frames after it settles. Keep fullscreen behavior under native window management.
- Reduced Motion should remove spring travel, zoom, and animation-dependent cues. Reduced Transparency should suppress sampled blur and use solid materials. High Contrast should strengthen foreground and boundaries. Follow system light/dark appearance when available and keep app-level controls for preferences the platform may not expose.
- Aim for at least 4.5:1 text contrast and 3:1 contrast on essential icons and control boundaries, including over a white or rapidly changing frame. Keep clear focus indicators and names, roles and states visible to accessibility APIs where the platform supports them. Exercise Tab, Shift+Tab, Enter, Space, Escape and the feature’s shortcuts. Menu, dialog and text-entry focus should take precedence over playback shortcuts.

## Performance and verification

- Keep glass rendering separate from playback scheduling, decoding and the audio callback. Use the existing egui/winit/wgpu architecture. Bound sampling and compositing by overlay size or a fixed coarse resolution. Reuse resources, skip work when surfaces are hidden or effects disabled, and avoid full-frame blur, GPU readback and extra full-resolution video uploads. Measure any new render pass before making it mandatory.
- Launch the actual application. Capture changed views in `target/` and inspect them at normal and compact sizes. Review bright and dark video, both appearances, keyboard focus, reduced transparency, high contrast and reduced motion. Inspect layering around subtitles, tooltips, popovers and fullscreen. Fix observed clipping or contrast issues and recapture affected views.
- Use the existing `tools/validate.py` harness. For effects on the video path, compare the original and new UI on the same read-only media, backend, window size and playback interval with matched build profiles. Exercise visible and idle controls and report presented/dropped frames, CPU and resident memory. Report timing as measured, distinguish a playback clock metric from input latency, and state which platforms ran. Record executed evidence and screenshot paths in `.engineering/VERIFICATION.md`.
