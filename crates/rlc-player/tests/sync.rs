use rlc_core::PlayerState;
use rlc_player::Player;
use std::{
    path::PathBuf,
    process::Command,
    sync::atomic::Ordering::Acquire,
    thread,
    time::{Duration, Instant},
};
fn video_fixture() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!(
        "seek-stress-{}.mkv",
        thread::current().name().unwrap_or("main")
    ));
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=25",
            "-t",
            "4",
            "-c:v",
            "mpeg4",
            "-g",
            "10"
        ])
        .arg(&path)
        .status()
        .unwrap()
        .success());
    path
}
#[test]
fn repeated_seeks_interrupt_full_queues_and_allow_paused_preview() {
    let player = Player::open(&video_fixture()).unwrap();
    player.set_paused(true);
    thread::sleep(Duration::from_millis(100)); // Let packet/frame queues fill.
    assert_eq!(player.state(), PlayerState::Paused);
    for target in [2_000_000, 600_000, 2_800_000, 0, 1_200_000] {
        player.seek(target).unwrap();
        let generation = player.shared().generation.load(Acquire);
        let deadline = Instant::now() + Duration::from_secs(2);
        let frame = loop {
            player.check_error().unwrap();
            if let Some(frame) = player.next_video_frame() {
                break frame;
            }
            assert!(Instant::now() < deadline, "no frame after seek to {target}");
            thread::sleep(Duration::from_millis(2));
        };
        assert_eq!(frame.generation, generation);
        assert!(frame.pts_us >= target);
        assert!(frame.pts_us < target + 80_000);
        assert!(player.next_video_frame().is_none());
        assert_eq!(player.position_us(), target);
    }
    player.seek(3_600_000).unwrap();
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(3);
    while !player.finished() {
        player.check_error().unwrap();
        let _ = player.next_video_frame();
        assert!(Instant::now() < deadline, "EOF deadlock");
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(player.state(), PlayerState::Ended);
}

#[test]
fn device_error_is_persistent_and_drop_reaps_workers() {
    use std::sync::atomic::Ordering::Release;
    let player = Player::open(&video_fixture()).unwrap();
    player.shared().device_error.store(true, Release);
    assert_eq!(player.state(), PlayerState::Error);
    assert!(player.check_error().is_err());
    assert!(player.seek(0).is_err());
    let start = Instant::now();
    drop(player);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "worker shutdown stalled after device error"
    );
}
