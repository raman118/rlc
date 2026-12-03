# Blockers

- ENG-001 is deferred. Hosted CI execution on the affected kernel still requires an authorized remote run.
- ENG-005 and REL-05 are deferred pending separate review. The queue retains their unresolved requirements.
- ENG-006 needs native Windows and macOS execution environments.
- UI-006 needs a Linux screen-reader adapter that passes the strict dependency audit. The AccessKit experiment introduced three denied maintenance advisories.

## Linux v0.1.0 release

- RC-008 awaits the separate review of deferred ENG-001, ENG-005 and REL-05.
  Native playback/subtitle isolation, hosted sandbox evidence, and the
  historical subtitle memory failure remain open.
- The distributor inventory still needs reviewed notices for
  `dispatch@0.2.0` and `ffmpeg-sys-next@9.1.1`, plus exact license and source
  obligations for the bundled transitive native libraries.
- RC-004 needs physical audio/display loopback and a 24-hour soak, including
  the existing fault/recovery requirements. Short-run and digital evidence
  is available.
- The working Arch package uses glibc 2.44. Ubuntu 22.04 provided 2.35 in the
  local compatibility check. RC-006 records the deferred distro build and
  clean graphical verification work.
- Hosted candidate CI and signing/attestation evidence remain outstanding.
  All artifacts remain local and the public release remains blocked.
