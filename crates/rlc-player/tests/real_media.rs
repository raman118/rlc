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
    let path = path.canonicalize().unwrap();
    #[cfg(target_os = "linux")]
    let initial_media_handles = media_handles(&path);
    let player = rlc_player::Player::open(&path).unwrap();
    #[cfg(target_os = "linux")]
    assert!(media_handles(&path) > initial_media_handles);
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
    thread::sleep(Duration::from_millis(150));
    assert_eq!(
        player.position_us(),
        target,
        "paused playback clock advanced"
    );
    player.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut resumed_frames = 0;
    let mut max_abs_drift_us = 0;
    while !player.finished() {
        player.check_error().unwrap();
        if let Some(frame) = player.next_video_frame() {
            assert_eq!(frame.generation, generation);
            resumed_frames += 1;
            max_abs_drift_us = max_abs_drift_us.max(player.sync_metrics().0.unsigned_abs());
        }
        assert!(Instant::now() < deadline, "EOF deadline exceeded");
        thread::sleep(Duration::from_millis(2));
    }
    player.check_error().unwrap();
    assert!(
        player.position_us() > target,
        "resumed playback clock did not advance"
    );
    let (_, dropped_frames) = player.sync_metrics();
    println!("resumed_frames={resumed_frames} max_abs_drift_us={max_abs_drift_us} dropped_frames={dropped_frames}");
    drop(player);
    #[cfg(target_os = "linux")]
    assert_eq!(
        media_handles(&path),
        initial_media_handles,
        "media handle leaked"
    );
}

#[cfg(target_os = "linux")]
fn media_handles(path: &std::path::Path) -> usize {
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter(|target| target == path)
        .count()
}
