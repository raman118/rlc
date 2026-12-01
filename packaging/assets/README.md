# RLC application identity

The original **play orbit** mark combines a rounded navy tile, a blue/teal open
ring and a white play symbol. It is drawn in `io.github.raman118.rlc.svg`; no VLC
branding or third-party artwork is used. Assets follow the repository's
LGPL-2.1-or-later license. The design remains legible at launcher/taskbar sizes.

To regenerate all exports on a builder with librsvg and ImageMagick:

```sh
python3 packaging/assets/generate.py
```

PNG exports cover 16–1024 pixels. ICO contains six 32-bit DIB entries (16–128) and a PNG-backed 256px entry
for Windows resources/shortcuts and installer compiler compatibility. ICNS contains 16/32/64/128/256/512/1024 entries.
`rlc-32.rgba` is the raw window icon embedded by Rust; it must be 4096 bytes.
The canonical PNG is 256×256. SVG is the design source; generated files are
committed so users/builders do not need graphics conversion tools to run RLC.

`packaging/tests/test_installation.py` checks image dimensions and native-container
structure. Linux packages install hicolor icons at common sizes and a scalable
SVG. Windows embeds ICO resources and registers shortcut/default icons; macOS
bundles ICNS. Native Windows/macOS shell rendering remains unverified until those
platforms are actually exercised. Exported bytes can vary with renderer versions.
