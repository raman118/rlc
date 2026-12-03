# RLC release checklist

Release status: **NO-GO** until all release gates close. Never merge, tag, release, publish, or submit packages during this run.

Statuses: [ ] todo; [x] done with evidence; [~] done locally, CI evidence pending; [!] blocked with a five-line root cause.

- [!] T1 CI matrix: ubuntu(old baseline)/windows-latest/macos-14/macos Intel, locked build+tests (no branches filter on pull_request)
- [!] T2 Headless playback smoke test on fixture, all OSes, clean shutdown
- [!] T3 libass ABI test + >=0.17.5 floor on Windows/macOS
- [!] T4 Lower macOS deployment target below 15 (or evidence why not)
- [~] T5 install.sh: network-aware, SHA256 hard-fail, per-user, --uninstall, keep offline mode
- [!] T6 Windows installer: native Start menu, Open With, uninstall and checksum verification remain open. The prototype PowerShell downloader is retired pending verified Windows support.
- [~] T7 CI: run real one-liners per OS against a local fake release, launch, play, uninstall, assert clean
- [~] T8 Generate winget manifest, Homebrew cask/tap, AUR PKGBUILD with real hashes (don't submit)
- [~] T9 Linux release build in old-glibc container; test on Debian 12 + Fedora
- [~] T10 CI assertion: bundled FFmpeg is LGPL only (fail on --enable-gpl/--enable-nonfree)
- [!] T11 Resolve the 57 missing notices; ship THIRD_PARTY_NOTICES + source offer in artifacts
- [~] T12 Tag-triggered release workflow: all platforms, SHA256SUMS, provenance attestation, DRAFT release only
- [~] T13 Sandbox design doc (max 10 lines) for SEC-02
- [!] T14 Implement SEC-02 sandboxed demux/decode child process (after T13)
- [!] T15 REL-05: reproduce ASS fuzz RSS failure with sanitized native libs, fix, rerun same 1024 MiB limit
- [!] T16 Tests: seek/EOF, device removal, stalled FS recovery + scheduled CI soak
- [~] T17 Compatibility corpus (nonzero start, VFR, missing PTS, channel maps, HDR) + fix PTS-less 40ms fallback
- [!] T18 Dependencies job green: upgrade stack pulling paste/ttf-parser, or propose dated ignore in PR body
- [!] T19 Signing hooks (SignPath/Azure, notarytool, cosign) as secret-gated workflow steps, no invented secrets
- [~] T20 Website: fix canonical URL mismatch, add 3 install commands marked "preview"
- [~] T21 Wayland: native Wayland + XWayland, fractional scaling, mixed 144Hz+60Hz monitors, window move between displays
- [~] T22 Hybrid GPU: wgpu adapter selection Intel+NVIDIA (explicit pick, fallback, no crash if dGPU sleeps); VAAPI on Intel, check NVIDIA path
- [~] T23 Audio: cpal on native PipeWire and ALSA via pipewire-alsa; device switch and hotplug

## Execution evidence

### T0
- PR: https://github.com/raman118/rlc/pull/23 (base main).
- Assumptions: preserve existing Karpathy sections; stack each item on its predecessor; Linux host builds are checks only.
- Verification first: verify all four guideline sections, exactly 23 checklist entries, clean bootstrap diff, and GitHub PR creation.
- Existing AGENTS.md contains all four guideline sections; no append required.

### T1
- PR: https://github.com/raman118/rlc/pull/24 (base rel/T0-bootstrap).
- Verification first: `python3 -m unittest discover -s tools/tests -p test_release_matrix.py` failed on the filtered PR trigger before implementation.
- Changes: distribution jobs now cover Ubuntu 22.04, windows-latest, macOS 14 ARM and macOS 15 Intel; locked workspace tests precede builds on every OS. All PRs run the matrix, including stacked PRs.
- Assumptions: existing native build and installer jobs supply dependencies; the current macOS deployment target remains for T4.
- Local evidence: targeted matrix contract passes; no release artifacts built on the host.
- CI evidence pending. Windows artifact: distribution-windows; manually extract portable ZIP, run `rlc.exe play sample.mkv --exit-at-eof`, then install/uninstall EXE and MSI and verify removal.
- CI fix attempt 1: macOS Intel exposed Bash 3.2 nounset failure on empty option arrays in packaging/native/build.sh; use unset-safe array expansion. Verify shell syntax locally and native build in CI.
- Platform blocker observed: macOS 14 job annotation says `The configuration macos-14-arm64-us-default is not supported`; no OS evidence claimed.
- Evidence: Infrastructure checks passed at https://github.com/raman118/rlc/actions/runs/46665341756; Rust check passed at https://github.com/raman118/rlc/actions/runs/46665342394. Neither proves Windows/macOS.
- Separate existing T18 gate: dependencies failed on RUSTSEC-2024-0436 (paste) and RUSTSEC-2026-0192 (ttf-parser); no ignores added.
- CI fix attempt 2: Ubuntu 22.04 packaging tests failed because system Python 3.10 lacks tomllib. First added a failing Python-version contract, then provisioned Python 3.12 with the existing pinned setup action. No tests skipped.

T1 root cause (five lines):
1. Required macOS 14 hosted runner is rejected before any steps execute.
2. Evidence: https://github.com/raman118/rlc/actions/runs/46665341856/job/142705819158 reports unsupported macos-14-arm64-us-default.
3. Two code fixes were attempted: Bash 3.2 array compatibility and Ubuntu 22.04 Python 3.12 provisioning; local checks pass.
4. Required OS evidence is absent; existing dependency audit also fails on paste/ttf-parser (T18). No gate was waived.
5. Needs an available macOS 14 runner or an explicitly revised platform requirement; NO-GO remains.

External state change: GitHub reports raman118 merged T0 PR #23 at 14:15:53 UTC and T1 PR #24 at 14:20:02 UTC on 2026-12-01. This agent issued no merge command. The second T1 fix was pushed after #24 closed and needs a follow-up PR.

### T2
- Verification first: CLI smoke failed because --headless was not recognized before implementation.
- Minimum implementation: `rlc play <file> --headless` drains the existing Player pipeline to EOF and joins workers before reporting success.
- Fixture: five FFV1 frames in Matroska, generated by ffmpeg; video-only avoids CI audio-device requirements. No host FFmpeg is bundled.
- Local evidence: `cargo test --locked -p rlc --test cli` (2 passed); targeted binary/CLI Clippy with -D warnings passed. Test removes display variables, asserts five frames and EOF, and kills the process if playback/shutdown exceeds ten seconds.
- Assumptions: this smoke covers video demux/decode and clean worker shutdown; audio/hotplug remains T23. Windows/macOS evidence pending; never marked done from Linux results.
- Manual Windows smoke: download distribution-windows portable ZIP, run `rlc.exe play fixture.mkv --headless --exit-at-eof`, expect EOF and five frames.
- T1 follow-up draft: https://github.com/raman118/rlc/pull/25.

## Unattended stop checkpoint

- Stop condition met: required CI infrastructure is unavailable in a way no checklist item can fix without changing the requested platform requirement. This is not a claim that the remaining checklist is complete.
- T2 PR: https://github.com/raman118/rlc/pull/26 (draft; base rel/T1-ci-matrix). Local tests and Clippy pass; Windows/macOS evidence pending.
- T2 infrastructure evidence: https://github.com/raman118/rlc/actions/runs/46667452400 passed. This is not platform runtime evidence.
- Repeated runner rejection: https://github.com/raman118/rlc/actions/runs/46667452152/job/142713190233 reports unsupported macos-14-arm64-us-default.
- Hosted-runner catalog checked at actions/runner-images commit b5fe94923bb682f9054a06b78ec6cc91340aaf8d: https://github.com/actions/runner-images/blob/b5fe94923bb682f9054a06b78ec6cc91340aaf8d/README.md lists macOS 15 and newer, no macOS 14. Substituting a newer runner would relax the explicit T1 requirement.
- T3–T23 remain unattempted [ ]; no speculative blockers or completion claims. Existing CI runs may finish after this checkpoint.
- Restored review stack after external merges: https://github.com/raman118/rlc/pull/27 (base main), then https://github.com/raman118/rlc/pull/25, then https://github.com/raman118/rlc/pull/26. All three are drafts. PRs #23 and #24 were externally merged and are historical evidence only.
- Needs user: provide an available macOS 14 runner or explicitly revise the required CI baseline; review draft PRs; resume T3 onward and T2 OS evidence collection. Signing accounts, registry submissions and the release itself remain manual and unauthorized in this run.
- No merge, tag, release, publication, registry submission, secret changes, advisory ignores, test skips or threshold relaxations were performed by this agent.

## Resumed scope (2026-12-01)

User explicitly deferred macOS and requested completion of all remaining independent work. Historical stop checkpoint above is superseded. macOS evidence stays deferred, never claimed as passing; NO-GO remains. macOS distribution job is retained but explicitly disabled by this authorization. Non-macOS collection requires every active packaging/install job to pass.

T4 root cause (five lines):
1. macOS work explicitly deferred by the user on resumption.
2. Deployment target remains 15.0; no compatibility claim is made.
3. macOS 14 hosted configuration was rejected in recorded CI.
4. Linux cannot supply macOS deployment/runtime proof.
5. Resume target reduction and runtime checks when macOS work is authorized again.
- Resumption verification correction: actionlint rejects a constant false job condition; use explicit opt-in repository variable RLC_ENABLE_MACOS instead (unset means deferred). This is not a secret and none was created. Infrastructure checks rerun before pushing.
- Resume PR: https://github.com/raman118/rlc/pull/28; base rel/T2-headless-playback.

### T3
- Verification first: extend native ABI probe to assert header >=0.17.5 and runtime >=0.17.5, then run `cargo test --locked -p rlc-subs --lib abi_tests`. Windows CI must execute the same test; macOS deferred.
- Local evidence: both ABI tests passed (header layout and runtime security floor); infrastructure/actionlint checks passed. Windows native include path exported for the same test in CI; macOS deferred.

### T5
- Verification first: new release transport test failed before release_base_url existed; existing checksum mismatch/offline/uninstall/rollback tests retained.
- Changes: existing versioned network installer and offline entry point retained; add validated HTTPS release-base URL with loopback-only HTTP for real fake-release CI (T7). SHA256 missing/ambiguous/mismatched remains fatal before prefix creation.
- Assumptions: explicit --version avoids guessing an unpublished latest release; per-user ~/.local and ownership-preserving --uninstall already implemented.
- Local verification: packaging installer tests and shell syntax checks; network transport and offline safety tested without publishing or building artifacts.

### T6
- Verification first: added native PowerShell parser and checksum/transport rejection tests before install.ps1. Tests require Windows CI; no PowerShell is installed on this Linux host.
- Changes: versioned HTTPS download (loopback fake-release support), exact single SHA256 match before execution, offline -Archive/-Checksums, per-user -Prefix and -Uninstall. Uses existing NSIS installer for owned files, Start menu and Open With; no privilege escalation. Release script copied into Windows artifacts before checksums.
- Local evidence: workflow/actionlint and whitespace checks pass; native parsing, Start menu, Open With and cleanup remain Windows CI/manual gates.

### T7
- Verification first: define real curl|sh and Invoke-WebRequest|scriptblock smoke against a loopback fake release containing CI-built artifacts; require --version, headless playback, uninstall, integration cleanup, user-data preservation and SHA256 tamper rejection.
- Changes: shared local HTTP release harness invokes actual released installer scripts on Linux/Windows; existing installer safety tests remain. macOS deferred.
- Local evidence: Python compilation, existing installer tests and workflow/actionlint checks pass. Real binary/NSIS one-liner proof requires CI artifacts; no release artifacts built locally. Logs and exit codes uploaded as installer-smoke evidence.
- Assumptions: video-only five-frame fixture from T2 avoids audio-device dependence; NSIS owns Windows Start menu/Open With integration.
- T6 PR: https://github.com/raman118/rlc/pull/31 (initial GitHub GraphQL error recovered on retry).

### T8
- Verification first: existing catalog checksum/refusal tests pass; added Windows-only recipe test requiring exact SHA256 of supplied bytes and no deferred macOS asset requirement.
- Changes: collect Linux AUR and Windows winget recipes from actual CI-built assets without requiring deferred macOS DMGs. Existing Homebrew cask generator preserved for later macOS artifacts; never fabricate hashes.
- Local evidence: targeted catalog/recipe tests pass. CI artifact registry-recipes.tar.gz contains generated manifests and actual hashes when active platform builds pass. No packages submitted; Homebrew runtime/artifact generation deferred.

### T9
- Verification first: assert Linux build job runs inside Ubuntu 22.04 and both Debian 12 and Fedora install/play/remove checks gate collection. Do not build release artifacts on the Arch host.
- Changes: build/packaging runs only in Ubuntu 22.04 CI container, with pinned Rust; Debian 12 and Fedora jobs install actual packages, play a five-frame fixture headlessly and remove them. Both gate artifact collection.
- Local evidence: matrix contract, workflow/actionlint and whitespace checks pass. Container build and runtime evidence pending CI; no host release build or host FFmpeg bundling.

### T10
- Verification first: added negative tests for GPL license, --enable-gpl and --enable-nonfree, plus an allowed LGPL configuration.
- Existing require_lgpl queries the actual native avutil library and rejects host source-manifest drift; Linux/Windows packaging already calls it. Minimum change is regression coverage, executed by infrastructure CI, with real native enforcement retained in distribution CI.
- Local evidence: targeted require_lgpl test passes; no host FFmpeg bundled. Real native library provenance still requires successful distribution artifact jobs.

### T11
- Verification first: reran locked inventory and reproduced exactly 57 missing notice packages. Fetch exact upstream notices only at commits recorded inside published crate archives; retain hashes and URLs and reject provenance/digest drift.
- Changes: curate upstream notices with commit/hash provenance; inventory includes validated curated texts; artifact license directories include factual SOURCE_OFFER.txt with source/rebuild instructions and explicit NO-GO for unresolved obligations.
- Local evidence: rerun inventory recovered 49 exact-commit notices; all curated SHA256 values validated. Remaining: block@0.1.6, dispatch@0.2.0, ffmpeg-sys-next@9.1.1, hexf-parse@0.2.1, malloc_buf@0.0.6, r-efi@6.0.0, winapi-i686-pc-windows-gnu@0.4.0, winapi-x86_64-pc-windows-gnu@0.4.0.

T11 root cause (five lines):
1. Original locked inventory reproduced 57 missing notice packages; 49 now have verified upstream commit/hash notice records.
2. Eight packages still lack published commit metadata or a located standalone notice at that exact commit.
3. SPDX metadata alone was not substituted for package-specific notice obligations.
4. Exact transitive bundled native source/notice obligations remain uncollected; SOURCE_OFFER.txt states this gate explicitly.
5. Needs provenance review for those eight and native transitive source collection before redistribution; NO-GO remains.

### T12
- Verification first: new workflow contract failed before implementation (no tag trigger/reusable build or draft-only enforcement).
- Changes: tag-triggered reusable distribution build; exact tag/version and SHA256SUMS validation; pinned official provenance attestation; release environment gating; gh release create always --draft, no overwrite/publication path. No tags or workflow dispatches performed.
- Local evidence: draft-only workflow contract and actionlint checks pass. macOS deferred; real tag/attestation/draft creation not executed because tagging/releases are prohibited in this run. Native artifact and licensing gates remain prerequisites; NO-GO wording retained.

### T13
- Verification first: require at most ten design lines covering OS enforcement, bounded IPC, ownership, resource budgets and adversarial verification.
- Evidence: docs/SEC-02-DESIGN.md has exactly ten lines and retains SEC-02 NO-GO until full-path proof. User override allows committing the design without waiting for approval.

### T14
- Verification first: verify namespace launch is supported, run existing native audit_decode child against the T2 fixture with read-only media/runtime, no host home/network, 1024 MiB address-space cap, 10-second CPU and 15-second wall limit; require successful reap.
- Changes: Linux fail-closed sandbox decode harness; no fallback without bwrap/prlimit, regular media descriptor only, bounded logs, explicit production_player_isolated=false and sec02_closed=false. This is a reviewable process-isolation experiment, not completion of SEC-02.
- Local evidence: native audit_decode child decoded the real fixture and exited under isolation; adversarial probe could read selected media but could not read a host-private file or reach a host loopback listener. Results: target/sandbox/t14.json and denial.json.

T14 root cause (five lines):
1. The verified Linux harness isolates only the audit decode child, not the production Player pipeline.
2. Production Player still owns native demux/codec parameters and subtitle/font parsing in-process.
3. T13 requires bounded versioned frame/audio/control IPC and syscall allowlists; those are not implemented by the harness.
4. No Windows restricted-token/Job Object implementation or proof exists; substituting process spawning would not meet the design.
5. SEC-02 remains NO-GO; the partial isolation experiment is a draft requiring careful review and completion before adoption.

### T15
- Verification first: preserve the exact REL-05 OOM artifact as an ASS corpus seed, verify ASan symbols in both native libass and avcodec, and rerun the same -runs=3000 -max_len=4096 -timeout=5 -rss_limit_mb=1024 gate.
- Changes: Linux native sanitizer CI campaign with weekly schedule and retained failure artifacts. C/C++ native prefix is built with address sanitizer before Rust fuzzing; no thresholds or corpus limits relaxed.
- CI prerequisite fix: earlier native source fetch failed with HTTP 618 jwt:expired; retry once using uncached URL after no-cache headers, while retaining exact SHA256 validation. No advisory ignore or digest change.
- No clean native-sanitized campaign or RSS root-cause fix is yet proven. Existing single-input passes do not exonerate cumulative retention.

T15 root cause (five lines):
1. Recorded ASS campaign exceeded the unchanged 1024 MiB RSS budget (1626 MiB observed).
2. The saved input alone/repeated previously passed; a cumulative retention root cause is not established.
3. Original native libraries were not instrumented; this PR adds native ASan build and exact failure seed.
4. A passing instrumented campaign and a demonstrated fix remain absent pending CI; no memory limit was increased.
5. Keep REL-05 NO-GO until the same campaign reproduces, the cause is fixed, and the 1024 MiB gate passes.

### T16
- Verification first: existing repeated seek/EOF regression retained; new persistent-device-error/shutdown test plus weekly bounded headless soak. Each test gets an independent fixture to avoid concurrent ffmpeg overwrite.
- Reproduced bug: device-error regression failed because seek still accepted commands after persistent device failure. Minimum fix calls check_error before mutating generation or queues.
- Added weekly 60-second headless EOF soak with bounded deadline and RSS evidence; existing full seek/EOF test retained.

T16 root cause (five lines):
1. Seek/device-error regressions and scheduled decode soak are implemented and locally verified.
2. Actual device hotplug requires a real or controlled removable audio endpoint (T23).
3. Kernel-blocked filesystem reads cannot be preempted by the existing FFmpeg interrupt callback.
4. Guaranteed stalled-filesystem recovery depends on production process cancellation/kill/reap from T14, which remains incomplete.
5. Recovery/hotplug gate remains NO-GO until T14 isolation and real endpoint removal proof close; do not call these tests full stalled-FS recovery.

### T17
- Verification first: 50 fps raw H264 regression reproduced wrong [0,40000,...360000] PTS instead of [0,20000,...180000].
- Changes: prefer actual frame duration, then coded frame rate; never invent 40 ms when timing is unavailable. Added generated corpus for nonzero start, VFR, missing PTS, six-channel maps and real 10-bit PQ/BT.2020 HEVC metadata; generator asserts fixture properties with ffprobe and hashes them.
- Local evidence: PTS-less regression, seek/device regressions and corpus decode/frame-bound validation pass without display/audio devices. HDR fixture metadata verified; this is not physical HDR display or tone-mapping proof. Fixtures are regenerated under target/compatibility, no GPL encoder is bundled.
- T17 verification correction: PQ transfer is present on decoded HEVC frames, not the stream summary on this FFmpeg version. Corpus now verifies decoded-frame metadata; rerun corpus and regressions before accepting the earlier local-evidence line.

### T18
- Verification first: strict audit reproduces the unmaintained paste/ttf-parser gate. Registry metadata for egui-wgpu 0.37.0 identifies wgpu 30.0; attempt coordinated graphics/font-stack upgrade, then locked build/tests and strict audit. No advisory ignore will be added.
- Attempt 1: egui 0.37/wgpu 30 removes paste but retains ttf-parser through Winit Adwaita fonts. Attempt 2: supported Crossfont CSD backend preserves decorations and removes both advisories. Full locked workspace build/tests/Clippy pass, strict cargo-audit passes.
- Remaining policy gate: Crossfont introduces dwrote 0.11.5 (MPL-2.0) on Windows; existing cargo-deny license policy rejects it. No license-policy exception, advisory ignore or threshold change was added. Draft retains the working migration for review.

T18 root cause (five lines):
1. Baseline strict audit rejects paste and ttf-parser as unmaintained.
2. Coordinated egui/wgpu upgrade plus Crossfont eliminates both advisories and passes local locked workspace tests/Clippy.
3. The alternative without Crossfont still pulls ttf-parser; Crossfont introduces MPL-2.0 dwrote 0.11.5.
4. Existing license policy rejects MPL-2.0; changing that policy just to make CI green is not authorized here.
5. Needs dependency/license review or a backend migration without this new grant; no ignores applied. Proposed baseline-only dated advisory fallback is in the PR body, not configuration.

### T19
- Verification first: retain fail-closed configured-provider behavior; verify no raw secret values or fabricated GitHub secret names are introduced. Existing Windows certificate-store and macOS identity hooks already exist.
- Changes: AzureSignTool managed-identity hook signs native binaries before bundling and EXE/MSI after creation, using non-secret vault/certificate configuration. Unknown providers or missing required configuration fail, never fall back unsigned. Optional protected-release OIDC cosign hook signs SHA256SUMS. No signing identity or account was invented/provisioned.
- macOS/notarytool work deferred by explicit instruction; no notarization claim.

T19 root cause (five lines):
1. No configured signing identity/credential binding was supplied for SignPath/Azure, Apple notarization or cosign.
2. Existing certificate-store hooks and new managed-identity/OIDC entry points remain gated by explicit configuration.
3. AzureSignTool/cosign executables and a credentialed protected runner must be provisioned before enabling these hooks.
4. No secret was read, changed, created or replaced with a fabricated value/name; native OS signature verification remains unproven.
5. Signing/account setup and macOS notarization remain manual/deferred release gates; unsigned preview artifacts are not claimed signed.

### T20
- Located existing website in ../rlc-website (raman118/rlc-website); no matching connected Sites existed. Used existing repository, no site created or deployed.
- Verification first: live homepage canonical is https://rlc-website.pages.dev/ and generated homepage/docs/usage routes match; reported mismatch did not reproduce, so no guessed domain change.
- Changes: three explicitly qualified preview commands (Linux network, Windows PowerShell, Linux offline), unpublished-asset/NO-GO wording and responsive wrapping; macOS deferred.
- Local evidence: website build succeeds, existing Playwright suite has 30 passes and six pre-existing platform-specific skips. No tests removed or newly skipped. Website PR is independent because GitHub cannot stack branches across repositories; no deployment performed.

### T21
- Verification first: require native Wayland and forced X11 client identity, actual moves to both 144 Hz/60 Hz monitors, fractional 1.25 scale on the window monitor, clean EOF and exact display restoration.
- Local evidence: tools/desktop_matrix.py passed both real GUI backends on Intel Vulkan; docs/qa/t21-linux.json records monitor routing, window sizes, scale, clean exits and restoration. Original scales/positions restored; no desktop configuration file changed.
- Real GUI regression discovered in T18: Egui 0.37 default fonts are opt-in, leaving controls blank. Enable default_fonts explicitly; update the existing exact font-package license exception to the same reviewed font grants at 0.37.0 (no policy threshold changed).
- Limits: no physical sharpness/color measurement; local Linux evidence only. Windows/macOS claims are not made.
- Website implementation PR: https://github.com/raman118/rlc-website/pull/3; T19 PR: https://github.com/raman118/rlc/pull/44.

### T22
- Verification first: adapter-order regression failed before adapter_priority existed; require explicit NVIDIA preference to win and an unavailable preference to fall back to Intel.
- Changes: try each compatible adapter/device in preference order, integrated by default, warn/fallback after device initialization failure; never unwrap an absent adapter. Add native decoder hardware-state diagnostic for real VAAPI proof.
- Local evidence: regression passes; actual GUI playback on Intel Vulkan and NVIDIA Vulkan plus unavailable-name fallback all reach EOF/exit 0. Intel VAAPI decodes six frames in hardware; NVIDIA VAAPI decodes eight 320x192 H264 frames in hardware. Unsupported 32x32 NVIDIA hardware frames fall back to software without crashing. docs/qa/t22-linux.json records results.
- Limit: unavailable-device fallback is verified, but live dGPU suspend was not forced while a user display/session could depend on it. Physical sleep/wake remains a manual smoke condition.

### T23
- Verification first: inspect actual PipeWire server and controlled null endpoints; verify native PipeWire and ALSA-through-pipewire-alsa callback progress, device selection/switch and removal behavior without audible output or permanent system changes.
- Changes in progress: CPAL 0.18.2, explicit audio host/device selection, opt-in native pipewire feature. Ubuntu 22.04 system PipeWire 0.3.48 is below CPAL native backend minimum 0.3.53, so old-baseline default remains ALSA; newer systems can build native backend explicitly.
- Local evidence: native PipeWire and ALSA/pipewire-alsa each observed a real server stream, switched A→B, survived removal of active B, reached EOF and exited 0. Temporary null sinks removed and default sink unchanged; docs/qa/t23-linux.json records both paths. Fixture is silent: this does not claim acoustic loopback or listening quality.
- New regression verifies CPAL DeviceChanged remains nonfatal while DeviceNotAvailable sets persistent device_error. Five audio unit tests pass. Ubuntu 24 CI now includes native PipeWire dev headers and validates combined vaapi,pipewire features; no old-baseline dependency requirement raised.

## CI repair pass after independent items

- T9 repair attempt 1: actual Ubuntu container failed because archive/security.ubuntu.com HTTP port 80 was unreachable. Switch apt sources to HTTPS, mount host public CA bundle read-only for bootstrap, require apt update errors to fail, and do the same in Debian 12 smoke. Contract failed before this implementation.
- Windows matrix repair attempt 1: actual CI reached locked Rust tests but bindgen emitted conflicting packed/align for Clang AMX tile types included under Windows SDK packing. Preinclude immintrin.h before SDK pragmas; no header/type filtering, ABI test disabling or test removal. Await Windows CI proof.
- T15 repair attempt 1: native-instrumented campaign failed before execution with incompatible ASan runtimes. Pass CC/CXX explicitly to FFmpeg configure and use external-clangrt so native and Rust instrumentation share Clang runtime; original 1024 MiB limit unchanged.
- T9 repair attempt 2: HTTPS bootstrap succeeded, then clean Ubuntu image lacked make (run 46677058690, job 142747717603). Install build-essential in the baseline image; the targeted toolchain contract failed before this change and passes after. Windows/sanitizer runs on the prior branch are preserved rather than canceled.

### T11 provenance follow-up
- Continued while CI ran: r-efi AUTHORS contains its full grant/copyright, so the scanner now recognizes embedded MIT permission in AUTHORS.
- WinAPI imports: rejected the guessed 0.3.9 tag, used publication timestamps to locate source commit 30ed8e3b86f4a8a55e68865843c19800f57bcd7f, and verified 1390/1419 published files. All code/import libraries match exactly; only the manifest publication version stamp differs. Preserved exact upstream MIT notices and recheck every published file digest at inventory time.
- Exact locked Rust sources are now collected as a CI-only crate-sources archive alongside direct native sources; no local release/source artifact build performed. No license-policy exception or advisory ignore added.
- T15 sanitized native CI now passes 3000 runs in 37 seconds at 771 MiB under unchanged 1024 MiB limit: https://github.com/raman118/rlc/actions/runs/46677058399. Both native libraries verified ASan symbols. This does not establish the historical cumulative RSS root cause; REL-05 remains explicitly open.
- Current upgraded-stack inventory: 415 packages; remaining notice queue: accesskit@0.25.2, block2@0.6.2, dispatch@0.2.0, dwrote@0.11.5, ecolor@0.37.0, egui@0.37.0, egui-wgpu@0.37.0, egui-winit@0.37.0, emath@0.37.0, epaint@0.37.0, ffmpeg-sys-next@9.1.1, objc2-avf-audio@0.3.2, objc2-metal@0.3.2, objc2-quartz-core@0.3.2, objc2-ui-kit@0.3.2, spirv@0.4.0+sdk-1.4.341.0. Original 57-package queue has three additional proven recoveries; native transitive source obligations still block redistribution.
- Upgraded-package follow-up recovered seven additional exact-commit notices. Current remaining queue is 9: dispatch@0.2.0, dwrote@0.11.5, ecolor@0.37.0, egui@0.37.0, egui-wgpu@0.37.0, egui-winit@0.37.0, emath@0.37.0, epaint@0.37.0, ffmpeg-sys-next@9.1.1. Egui 0.37 archived commit metadata does not resolve to a GitHub object (HTTP 422); no substitute version notice was fabricated.

### T8 runtime metadata correction
- Verification first: new old-container regression failed because glibc_requirement invented a 2.39 floor and gcc_requirement forced 13 even when actual symbols require 2.35/GCC11.
- Changes: derive glibc minimum only from ELF symbols and extend existing GLIBCXX-to-GCC mapping for baseline-era symbols; retain rejection of unknown future versions. Do not pretend old artifacts support a lower ABI than their real symbols.
- Local evidence: all distribution unit tests pass; GCC ABI mapping checked against https://gcc.gnu.org/onlinedocs/libstdc++/manual/abi.html. This corrects package requirements rather than weakening test/advisory thresholds.

### T17 CI repair attempt 1
- Actual baseline CI reached locked workspace tests, then the corpus Python subprocess failed to load libpython3.12.so.1.0: https://github.com/raman118/rlc/actions/runs/46677932317.
- Cause: native-prefix LD_LIBRARY_PATH assignment discarded setup-python's shared-runtime path. Prepend the native directory while retaining the existing loader path; no test skipped or changed.
- Local verification: matrix contract and actionlint pass; actual interpreter+corpus proof must come from the new baseline CI run.

### T15 retained campaign corpus
- Keep all 43 local retained ASS inputs (19013 bytes, maximum 595) in the reproduced campaign rather than only basic plus the OOM artifact. The original 1024 MiB budget and 3000-run campaign remain unchanged. Passing the reduced seed set at 771 MiB did not establish the historical root cause.

### T11 code-verified release-tag notices
- Egui archived base SHA was unavailable, so matched every published code file against the actual 0.37.0 release tag (841a328ba2dd8f6996beb7189ebb7fc00e668a2a). Four package trees match exactly; egui uses the repository-root README copied by Cargo, and epaint manifest differences are comments only (TOML values identical). Preserved tag MIT notices and every published-file digest for runtime inventory verification.
- dwrote published source matches its recorded upstream commit; preserved its exact three-line MPL notice and source digest. No MPL license-policy allowance was added.
- Current Rust notice queue is now only dispatch@0.2.0 and ffmpeg-sys-next@9.1.1 (415 default-release packages scanned). Native transitive obligations remain open; no complete-licensing claim.

### T14 syscall-profile follow-up
- Continued the Linux isolation experiment: explicit working directory /, no inherited stdin, dropped capabilities, x86_64 seccomp syscall allowlist, no new processes/ptrace/namespaces/non-Unix sockets, same CPU/memory/wall/log budgets.
- Actual native five-frame decode passes under the allowlist. Adversarial probe verifies read-only selected media, hidden private host file, EPERM on Internet socket/fork, NoNewPrivs=1, and 1024 MiB address-space cap; docs/qa/t14-linux.json preserves evidence.
- Rust CI now runs both native decode and denial probes; no unsandboxed fallback. Production Player IPC and Windows confinement remain missing, so SEC-02 is still NO-GO and PR remains NEEDS CAREFUL REVIEW.

### T17 CI repair attempt 2
- Loader-path fix passed; Ubuntu 22.04 host ffmpeg 4.4 does not support -fps_mode (run 46680273420). Use the equivalent long-supported -vsync vfr and retain assertions that generated packet intervals are variable.
- Use 64x64 fixtures to meet baseline HEVC encoder minimum coding-unit requirements; no corpus category, frame count, metadata assertion, decode validation or RSS threshold removed. Verify generator on actual Ubuntu 22.04 in Podman before accepting.
- Actual Ubuntu 22.04 Podman generator verification passed all five categories with distro FFmpeg 4.4. docs/qa/t17-ubuntu22.json records image digest, generation commands, fixture hashes and stream metadata. Only fixture data was generated locally, no release binaries/artifacts.
- Full retained 43-seed sanitized campaign also passed: https://github.com/raman118/rlc/actions/runs/46680273378. Historical cumulative RSS attribution is still unproven; no code fix or full native-font sanitizer proof is claimed.

### T14 bounded-termination correction
- Verification first: an isolated sleeping child must hit the unchanged 15-second deadline and the supervisor must reap or report pending kernel I/O within five further seconds.
- Removed the prototype's unbounded wait after SIGKILL. Uninterruptible kernel I/O cannot be promised forcibly reapable; report unreaped_after_kill rather than hang the supervisor. This limitation is another reason SEC-02/T16 stay open until complete production integration.
- Host FFmpeg 9 removed legacy -vsync, so select the advertised VFR option from ffmpeg -h full: -fps_mode on newer CLI, -vsync on 4.4. This is one compatibility implementation, not a fallback that masks failed fixture generation. Both retain the same VFR assertions.
- Actual sleeping-child verification: deadline enforced at 15.002 seconds, child killed/reaped, exit -9, unreaped_after_kill=false. docs/qa/t14-timeout.json records the observed bound; uninterruptible kernel I/O remains explicitly unproven.

## Resumption audit (2026-12-02, current session)

- Read-only GitHub inspection found no open RLC PRs. PRs #23–#60 were merged externally, many into intermediate stack branches; this does not mean their changes reached main. No merge/tag/release action was issued here.
- Current main is 4a41021; the complete existing tree is retained at 0eb6a44 on rel/T17-baseline-corpus-cli. Continue from that tree and restore its review path to main, preserving the earlier macOS deferral and NO-GO.
- Latest inspected distribution run 46683458236 failed before artifact upload: Linux packaging's Git timestamp lookup rejected checkout ownership; Windows ffmpeg-sys-next generated conflicting packed/aligned __tile1024i_str bindings. Debian/Fedora/package collection therefore did not execute.
- Rust run 46685703667 still rejects dwrote MPL-2.0 under the unchanged license policy. T11's remaining Rust notice queue is dispatch and ffmpeg-sys-next; native transitive obligations remain open. T14/T16 require full production IPC/isolation; T15 has passing instrumented campaigns but no established historical RSS cause. Signing remains unconfigured.

### T9 resumed: exact-path container Git trust
- Verification before implementation: the new workflow contract failed on absent Linux job Git configuration. An actual temporary checkout with simulated different ownership fails with exit 128, then succeeds with exact-path safe.directory configuration.
- Minimum change: Linux job passes safe.directory only for github.workspace to all Git subprocesses, including packaging tests/source collection. No wildcard trust or global host configuration change.
- Local validation: release matrix contract and infrastructure/actionlint pass. No real release artifacts built locally; hosted distribution evidence remains pending. T9 stays [~].

- Restored review path: https://github.com/raman118/rlc/pull/61 (draft, existing work only, base main).

### T1–T3 resumed audit: Windows binding prerequisite
- Restored-stack PR #61 is draft; Linux checkout repair is https://github.com/raman118/rlc/pull/62 (draft, base rel/T17-baseline-corpus-cli).
- Verification before any Windows implementation: retained CI failure 46683458236 shows E0587/E0080 in __tile1024i_str. A minimal bindgen 0.73.2 aligned-vector struct reproduces both errors with the Windows GNU target on Linux, without FFmpeg or Windows SDK headers. docs/qa/t1-binding-reproducer.json preserves the complete source, generated assertions and compiler diagnostics.
- Preloading intrinsics is therefore insufficient. Four additional Clang ABI/extension flag variants retain the failure. No generated field/layout assertion was removed, no dependency source patched, and no speculative workaround committed.

T1 resumed root cause (five lines):
1. Windows distribution compilation fails in generated ffmpeg-sys-next bindings before workspace tests can run.
2. CI evidence: https://github.com/raman118/rlc/actions/runs/46683458236/job/142770856955.
3. Linux reproduces the generator defect independently; this is not native Windows execution evidence.
4. The existing header-preload workaround and four compiler-flag experiments do not fix it; macOS remains explicitly deferred.
5. T1 stays [!] pending a verified binding/toolchain correction and required OS CI evidence; no runner/platform substitution is claimed.

T2 resumed root cause (five lines):
1. The headless regression passes locally, but the requested all-OS gate is not met.
2. The same Windows compilation failure prevents execution of the Windows headless test and artifact upload.
3. No Windows portable artifact was produced by the inspected failing run.
4. macOS remains deferred; Linux results cannot be substituted for either native OS.
5. T2 stays [!] until native CI reaches EOF/shutdown assertions; existing tests remain enabled.

T3 resumed root cause (five lines):
1. Linux libass header/runtime/ABI tests pass, but native Windows evidence is absent.
2. Windows compilation fails before the shared workspace test command can execute the libass probe.
3. The libass >=0.17.5 floor and complete layout assertions remain unchanged.
4. macOS remains deferred; Linux ABI agreement does not prove Windows/macOS layout.
5. T3 stays [!] until native CI executes the existing checks successfully.

- Three consecutive audited items T1/T2/T3 end [!], satisfying the user's stop rule. Stop after recording this checkpoint; remaining items are not represented as completed. NO-GO remains.
- Local follow-up validation: 13 tooling tests pass; 25 packaging tests pass. Infrastructure/actionlint passed. Only synthetic unit fixtures were generated, no real release artifacts built locally.
- Hosted follow-up: distribution 46759920126 and Rust 46759920000 are still running at this checkpoint; Infrastructure 46759919816 passed. Do not infer success from queued/in-progress steps.

- Final hosted update: Rust run https://github.com/raman118/rlc/actions/runs/46759920000 passed the workspace validation harness, then failed isolated decode before denial probes. Downloaded validation-linux/sandbox-decode.json reports `bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted`, exit 1. This is a new hosted sandbox prerequisite failure, not a successful isolation test; no fallback or policy change applied. The dependency job independently rejects dwrote MPL-2.0. Distribution 46759920126 remains in progress.
- Audit evidence PR: https://github.com/raman118/rlc/pull/63 (draft, base rel/T9-resume-ci). Review order is #61, #62, #63; no merge performed.
