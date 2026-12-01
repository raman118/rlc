use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};
#[test]
fn pts_less_video_uses_coded_rate_instead_of_forty_milliseconds() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media/pts-less");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rate50.h264");
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=size=16x16:rate=50",
            "-frames:v",
            "10",
            "-c:v",
            "libx264",
            "-bf",
            "0",
            "-f",
            "h264"
        ])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let player = rlc_player::Player::open(&file).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut pts = Vec::new();
    while !player.finished() {
        player.check_error().unwrap();
        if let Some(frame) = player.next_video_frame() {
            pts.push(frame.pts_us);
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(pts, (0..10).map(|n| n * 20_000).collect::<Vec<_>>());
}
