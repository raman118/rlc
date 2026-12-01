#[cfg(unix)]
#[test]
fn non_utf8_media_path_reports_error_without_panicking() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media/cli");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(OsString::from_vec(b"invalid-\xff.wav".to_vec()));
    std::fs::write(&file, b"not media").unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_rlc"))
        .arg("audio")
        .arg(file)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("panicked"));
}

#[test]
fn headless_playback_reaches_eof_and_shuts_down() {
    use std::{
        process::Command,
        thread,
        time::{Duration, Instant},
    };
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media/headless");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fixture.mkv");
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=size=16x16:rate=10",
            "-frames:v",
            "5",
            "-c:v",
            "ffv1"
        ])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let mut child = Command::new(env!("CARGO_BIN_EXE_rlc"))
        .arg("play")
        .arg(file)
        .args(["--headless", "--exit-at-eof"])
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            let output = child.wait_with_output().unwrap();
            panic!(
                "headless playback or shutdown timed out: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("Headless playback reached EOF; frames=5")
    );
}
