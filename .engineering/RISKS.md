# Risks

- Linux x86-64 metadata inspection uses the isolated worker. Playback and subtitle parsing remain in-process and SEC-02 remains open. [Production readiness](../docs/PRODUCTION_READINESS.md).
- Subtitle campaign resource behavior (REL-05) remains unexplained.
- Audio/video latency has no physical loopback measurement here.
- The audit sandbox uses the host network namespace because hosted CI rejected loopback setup. Its seccomp filter denies socket creation and outbound socket calls, including abstract Unix sockets; local denial probes passed. Hosted kernel behavior remains unverified.
- The Wayland client-side decoration no longer draws title text after removing the `crossfont`/`dwrote` dependency path. Hyprland reported the window title and negotiated server-side decoration, leaving the client-side fallback visually unverified.
