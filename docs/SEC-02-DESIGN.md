SEC-02: Native demux/decode and subtitle/font parsing run only in a dedicated child, never in the GUI process.
The parent opens one regular media file and passes a read-only handle; the child cannot reopen arbitrary paths or use the network.
Linux uses user/mount/network namespaces plus no-new-privileges and a syscall allowlist; missing isolation fails closed.
Windows uses a restricted token, a kill-on-close Job Object with memory/CPU limits, and an explicit inherited-handle list.
macOS implementation and proof are deferred by user request; do not claim that platform is sandboxed.
A versioned IPC protocol has bounded message/frame sizes, checked dimensions/strides, generation IDs and explicit EOF/error messages.
The parent owns audio/display devices and rejects malformed IPC before allocating; seek/track commands retain generation semantics.
Every child has memory, wall-time and queue budgets; cancellation closes IPC, waits a bounded interval, then kills/reaps the child.
Verify actual interactive and headless playback, seeks, EOF, crash containment, denied filesystem/network access and malformed IPC on each active OS.
SEC-02 remains NO-GO until both OS isolation profiles, the complete playback path and adversarial integration tests pass CI review.

On Linux x86-64, `rlc info <file>` starts the same executable in Bubblewrap or a nested Flatpak sandbox, passes the selected read-only file on stdin, and validates a versioned response of at most 32 KiB. The worker blocks filesystem opens, sockets and process creation with seccomp before entering FFmpeg. Its address-space limit is 1 GiB, its CPU limit is 8 seconds, and the parent enforces a 12-second wall-time limit. Native packages load private shared libraries inside this worker. Run the namespace integration check with `cargo test --locked -p rlc --test isolated_info -- --ignored` on a Linux x86-64 host with Bubblewrap, FFmpeg and working namespaces. Distribution workflows exercise valid and invalid inputs through the packaged command.

Linux x86-64 playback and subtitle parsing still run in-process. Metadata inspection on other platforms and the Windows sandbox profile remain open.
