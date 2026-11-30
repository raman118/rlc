//! Explicit opt-in test for local media that is never copied into the repository.
use std::{
    path::PathBuf,
    sync::atomic::Ordering::Acquire,
    thread,
    time::{Duration, Instant},
};
#[test]
#[ignore = "requires RLC_TEST_MEDIA and an audio device"]
fn local_media_seek_pause_and_eof() {
    let path = PathBuf::from(std::env::var_os("RLC_TEST_MEDIA").expect("set RLC_TEST_MEDIA"));
    let player = rlc_player::Player::open(&path).unwrap();
    player.set_volume(0.1);
    thread::sleep(Duration::from_millis(150));
    player.check_error().unwrap();
    player.set_paused(true);
    let duration = player
        .duration_us
        .expect("known duration required for EOF test");
    let target = (duration - 1_500_000).max(0);
    player.seek(target).unwrap();
    let generation = player.shared().generation.load(Acquire);
    let deadline = Instant::now() + Duration::from_secs(6);
    let preview = loop {
        player.check_error().unwrap();
        if let Some(frame) = player.next_video_frame() {
            break frame;
        }
        assert!(Instant::now() < deadline, "no preview after seek");
        thread::sleep(Duration::from_millis(2));
    };
    assert_eq!(preview.generation, generation);
    assert!(preview.pts_us >= target);
    assert!(preview.pts_us <= target + 100_000);
    assert_eq!(player.position_us(), target);
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(6);
    while !player.finished() {
        player.check_error().unwrap();
        let _ = player.next_video_frame();
        assert!(Instant::now() < deadline, "EOF deadline exceeded");
        thread::sleep(Duration::from_millis(2));
    }
    player.check_error().unwrap();
}
