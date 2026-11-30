use rlc_subs::{AssRenderer, Cue, RenderUpdate, SubtitleSource};
use std::{
    path::PathBuf,
    process::Command,
    sync::{atomic::AtomicU64, Arc},
};
#[test]
fn external_and_embedded_srt_ass_obey_timeline() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media/subtitles");
    std::fs::create_dir_all(&dir).unwrap();
    let srt = dir.join("sample.srt");
    let ass = dir.join("sample.ass");
    let media = dir.join("embedded.mkv");
    std::fs::write(
        &srt,
        "1\n00:00:01,000 --> 00:00:02,000\nHello <i>subtitles</i>\n",
    )
    .unwrap();
    std::fs::write(
        &ass,
        rlc_subs::srt_document(&[Cue {
            start_us: 1_000_000,
            end_us: 2_000_000,
            text: "ASS styled cue".into(),
        }]),
    )
    .unwrap();
    assert!(Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=25:duration=3",
            "-i"
        ])
        .arg(&srt)
        .arg("-i")
        .arg(&ass)
        .args([
            "-map", "0:v", "-map", "1:s", "-map", "2:s", "-c:v", "mpeg4", "-c:s:0", "srt",
            "-c:s:1", "ass"
        ])
        .arg(&media)
        .status()
        .unwrap()
        .success());
    let mut sources = vec![
        rlc_subs::load_external(&srt).unwrap(),
        rlc_subs::load_external(&ass).unwrap(),
    ];
    let token = Arc::new(AtomicU64::new(7));
    sources.push(rlc_subs::load_embedded(&media, 1, &token, 7).unwrap());
    sources.push(rlc_subs::load_embedded(&media, 2, &token, 7).unwrap());
    for source in sources {
        let mut renderer = AssRenderer::new(source).unwrap();
        assert!(matches!(
            renderer.render(0, 640, 360).unwrap(),
            RenderUpdate::Clear | RenderUpdate::Unchanged
        ));
        assert!(matches!(
            renderer.render(1_500_000, 640, 360).unwrap(),
            RenderUpdate::Bitmap(_)
        ));
        assert!(matches!(
            renderer.render(2_500_000, 640, 360).unwrap(),
            RenderUpdate::Clear
        ));
        assert!(matches!(
            renderer.render(1_200_000, 640, 360).unwrap(),
            RenderUpdate::Bitmap(_)
        ));
    }
    assert!(rlc_subs::load_embedded(&media, 1, &token, 8).is_err());
    assert!(AssRenderer::new(SubtitleSource::Document(b"invalid".to_vec())).is_err());
}
