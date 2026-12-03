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
    let generation_ordering = std::sync::atomic::Ordering::Acquire;
    let generation = player.shared().generation.load(generation_ordering);
    player.set_speed(2.0);
    assert_eq!(player.position_us(), 1_500_000);
    assert_eq!(
        player.shared().generation.load(generation_ordering),
        generation
    );
    let resumed = Instant::now();
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(6);
    while !player.finished() && Instant::now() < deadline {
        player.check_error().unwrap();
        thread::sleep(Duration::from_millis(10));
    }
    player.check_error().unwrap();
    assert!(player.finished());
    let elapsed = resumed.elapsed();
    println!("2× playback of the last 1500 ms reached EOF in {elapsed:?}");
    assert!(elapsed < Duration::from_millis(1400));
    assert!(player.position_us() > 2_500_000);
}

#[test]
#[ignore = "requires a real output device; explicitly run with --ignored"]
fn switch_tracks_and_finish_when_audio_is_shorter_than_video() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("multi-audio.mkv");
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=25:duration=3",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:sample_rate=48000:duration=1.5",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-c:v",
            "mpeg4",
            "-c:a",
            "pcm_s16le"
        ])
        .arg(&file)
        .status()
        .unwrap()
        .success());
    let player = rlc_player::Player::open(&file).unwrap();
    assert_eq!(player.selected_audio(), Some(1));
    assert!(player.select_audio(0).is_err());
    player.set_paused(true);
    thread::sleep(Duration::from_millis(50));
    player.select_audio(2).unwrap();
    assert_eq!(player.selected_audio(), Some(2));
    player.seek(500_000).unwrap();
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(7);
    let mut frames = 0;
    while !player.finished() {
        player.check_error().unwrap();
        if let Some(frame) = player.next_video_frame() {
            assert_eq!(
                frame.generation,
                player
                    .shared()
                    .generation
                    .load(std::sync::atomic::Ordering::Acquire)
            );
            assert!(frame.pts_us >= 500_000);
            frames += 1;
        }
        assert!(Instant::now() < deadline, "unequal stream length deadlock");
        thread::sleep(Duration::from_millis(2));
    }
    assert!(frames > 20);
}
