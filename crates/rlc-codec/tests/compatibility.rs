use rlc_codec::{Decoder, FfmpegAudioDecoder, FfmpegVideoDecoder};
use rlc_core::StreamKind;
use rlc_demux::{Demuxer, FfmpegDemuxer};
#[test]
fn compatibility_corpus_decodes_without_devices() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = root.join("target/compatibility");
    assert!(std::process::Command::new("python3")
        .arg(root.join("tools/compatibility_corpus.py"))
        .arg(&output)
        .status()
        .unwrap()
        .success());
    for file in [
        "nonzero-start.mkv",
        "vfr.mkv",
        "missing-pts.h264",
        "channel-map.mkv",
        "hdr.mkv",
    ] {
        let mut demux = FfmpegDemuxer::open(&output.join(file)).unwrap();
        let stream = demux.info().streams[0].clone();
        let parameters = demux.parameters(stream.index).unwrap();
        let mut count = 0;
        if stream.kind == StreamKind::Audio {
            let mut decoder = FfmpegAudioDecoder::new(parameters).unwrap();
            while let Some(packet) = demux.read().unwrap() {
                decoder.send(&packet.payload).unwrap();
                while let Some(frame) = decoder.receive().unwrap() {
                    assert_eq!(frame.channels(), 6);
                    count += 1;
                }
            }
            decoder.drain().unwrap();
            while decoder.receive().unwrap().is_some() {
                count += 1;
            }
        } else {
            let mut decoder = FfmpegVideoDecoder::new(parameters).unwrap();
            while let Some(packet) = demux.read().unwrap() {
                decoder.send(&packet.payload).unwrap();
                while let Some(frame) = decoder.receive().unwrap() {
                    rlc_codec::video_frame(&frame, 0, 0)
                        .unwrap()
                        .validate(8192)
                        .unwrap();
                    count += 1;
                }
            }
            decoder.drain().unwrap();
            while let Some(frame) = decoder.receive().unwrap() {
                rlc_codec::video_frame(&frame, 0, 0)
                    .unwrap()
                    .validate(8192)
                    .unwrap();
                count += 1;
            }
        }
        assert!(count > 0, "no decoded frames for {file}");
    }
}
