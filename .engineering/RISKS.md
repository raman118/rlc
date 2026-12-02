# Risks

- Production FFmpeg/libass parsing remains in process. The audit decoder sandbox does not close SEC-02; see [production readiness](../docs/PRODUCTION_READINESS.md).
- Subtitle campaign resource behavior (REL-05) remains unexplained.
- Audio/video latency has no physical loopback measurement here.
- The audit sandbox uses the host network namespace because hosted CI rejected loopback setup. Its seccomp filter denies socket creation and outbound socket calls, including abstract Unix sockets; local denial probes passed. Hosted kernel behavior remains unverified.
- The Wayland client-side decoration no longer draws title text after removing the `crossfont`/`dwrote` dependency path. Window title metadata, controls and borders remain; native Wayland visual verification is pending.
