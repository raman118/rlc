use std::{
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};
#[test]
#[ignore = "requires a real output device; explicitly run with --ignored"]
fn device_play_pause_seek_and_eof() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("audio-smoke.wav");
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100",
            "-t",
            "3",
            "-c:a",
            "pcm_s16le"
        ])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let player = rlc_player::Player::open(&file).unwrap();
    thread::sleep(Duration::from_millis(300));
    player.check_error().unwrap();
    assert!(player.position_us() > 0);
    player.set_paused(true);
    thread::sleep(Duration::from_millis(100));
    let frozen = player.position_us();
    thread::sleep(Duration::from_millis(150));
    assert_eq!(player.position_us(), frozen);
    player.set_volume(0.25);
    player.seek(1_500_000).unwrap();
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(6);
    while !player.finished() && Instant::now() < deadline {
        player.check_error().unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    player.check_error().unwrap();
    assert!(player.finished());
    assert!(player.position_us() > 2_500_000);
}
