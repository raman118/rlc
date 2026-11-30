use rlc_core::StreamKind;
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::{path::PathBuf, process::Command};

#[test]
fn probe_packets_seek_and_errors() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-media");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("demux.mkv");
    let status = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
            "-t",
            "1",
            "-c:v",
            "mpeg4",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let mut demux = FfmpegDemuxer::open(&file).unwrap();
    assert!(demux.info().container.contains("matroska"));
    assert!((900_000..=1_100_000).contains(&demux.info().duration_us.unwrap()));
    assert_eq!(demux.info().streams.len(), 2);
    assert_eq!(demux.info().streams[0].kind, StreamKind::Video);
    assert_eq!(demux.info().streams[1].codec, "pcm_s16le");
    let mut packets = 0;
    while let Some(packet) = demux.read().unwrap() {
        assert_eq!(packet.generation, 0);
        assert!(packet.pts.is_some());
        packets += 1;
    }
    assert!(packets > 10);
    assert!(demux.read().unwrap().is_none());
    assert!(demux.seek(-1, 1).is_err());
    demux.seek(0, 2).unwrap();
    assert_eq!(demux.read().unwrap().unwrap().generation, 2);
    assert!(demux.parameters(999).is_err());
    assert!(FfmpegDemuxer::open(&dir.join("missing")).is_err());
    let invalid = dir.join("invalid.bin");
    std::fs::write(&invalid, b"not a media file").unwrap();
    assert!(FfmpegDemuxer::open(&invalid).is_err());
}
