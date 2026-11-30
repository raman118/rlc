use rlc_codec::{Decoder, FfmpegVideoDecoder};
use rlc_demux::{Demuxer, FfmpegDemuxer};
#[test]
fn corrupt_packet_does_not_prevent_flushed_decoder_reuse() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-media/corruption.mkv");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    assert!(std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=10",
            "-t",
            "0.5",
            "-c:v",
            "mpeg4"
        ])
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let mut demux = FfmpegDemuxer::open(&path).unwrap();
    let mut decoder = FfmpegVideoDecoder::new(demux.parameters(0).unwrap()).unwrap();
    let corrupt = ffmpeg_next::Packet::copy(&[0; 32]);
    assert!(matches!(
        decoder.send(&corrupt),
        Err(rlc_core::MediaError::Corrupt(_))
    ));
    decoder.flush();
    let mut count = 0;
    while let Some(packet) = demux.read().unwrap() {
        decoder.send(&packet.payload).unwrap();
        while decoder.receive().unwrap().is_some() {
            count += 1;
        }
    }
    decoder.drain().unwrap();
    while decoder.receive().unwrap().is_some() {
        count += 1;
    }
    assert_eq!(count, 5);
}
