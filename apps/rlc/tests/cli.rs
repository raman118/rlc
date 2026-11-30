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
