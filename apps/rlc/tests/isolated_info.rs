#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::{fs, process::Command};

#[test]
#[ignore = "requires Bubblewrap, working Linux namespaces, and FFmpeg"]
fn info_reports_metadata_and_rejects_invalid_media() {
    let directory = std::env::temp_dir().join(format!("rlc-info-test-{}", std::process::id()));
    fs::create_dir(&directory).unwrap();
    let fixture = directory.join("sample.wav");
    let invalid = directory.join("invalid.wav");

    let result = (|| {
        let ffmpeg = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=48000:cl=mono",
                "-t",
                "0.1",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&fixture)
            .status()?;
        let binary = env!("CARGO_BIN_EXE_rlc");
        let metadata = Command::new(binary).arg("info").arg(&fixture).output()?;
        let unavailable = Command::new("/usr/bin/bwrap")
            .args([
                "--ro-bind",
                "/",
                "/",
                "--tmpfs",
                "/usr/bin",
                "--",
                binary,
                "info",
            ])
            .arg(&fixture)
            .output()?;
        fs::write(&invalid, b"ordinary invalid media fixture\n")?;
        let rejected = Command::new(binary).arg("info").arg(&invalid).output()?;
        Ok::<_, std::io::Error>((ffmpeg, metadata, unavailable, rejected))
    })();

    fs::remove_dir_all(directory).unwrap();
    let (ffmpeg, metadata, unavailable, rejected) = result.unwrap();
    assert!(ffmpeg.success());
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    assert_eq!(
        metadata.stdout,
        b"Container: wav\nDuration: 0.100 s\nStream #0: Audio, codec=pcm_s16le, time_base=1/48000\n"
    );
    assert!(!unavailable.status.success());
    assert!(unavailable.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unavailable.stderr)
        .contains("launch isolated probe worker via /usr/bin/bwrap"));
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());
}
