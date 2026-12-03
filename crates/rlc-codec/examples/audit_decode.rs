//! Bounded headless native decode target for out-of-process mutation testing.
use rlc_codec::{Decoder, FfmpegAudioDecoder, FfmpegVideoDecoder};
use rlc_core::{Result, StreamKind};
use rlc_demux::{Demuxer, FfmpegDemuxer};
fn run() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| rlc_core::MediaError::Invalid("file required".into()))?;
    let mut demux = FfmpegDemuxer::open(std::path::Path::new(&path))?;
    let video = demux
        .info()
        .streams
        .iter()
        .find(|s| s.kind == StreamKind::Video)
        .map(|s| (s.index, s.time_base));
    let audio = demux
        .info()
        .streams
        .iter()
        .find(|s| s.kind == StreamKind::Audio)
        .map(|s| s.index);
    let mut vd = video
        .map(|(i, _)| FfmpegVideoDecoder::new(demux.parameters(i)?))
        .transpose()?;
    let mut ad = audio
        .map(|i| FfmpegAudioDecoder::new(demux.parameters(i)?))
        .transpose()?;
    let mut video_frames = 0usize;
    let mut hardware_video = false;
    for _ in 0..512 {
        let Some(p) = demux.read()? else { break };
        if p.payload.size() > 4 * 1024 * 1024 {
            break;
        }
        if let Some(decoder) = vd
            .as_mut()
            .filter(|_| video.is_some_and(|(i, _)| i == p.stream))
        {
            decoder.send(&p.payload)?;
            for _ in 0..256 {
                let Some(frame) = decoder.receive()? else {
                    break;
                };
                video_frames += 1;
                hardware_video |= decoder.is_hardware_accelerated();
                rlc_codec::video_frame(&frame, 0, 0)?.validate(8192)?;
            }
        }
        if let Some(decoder) = ad.as_mut().filter(|_| audio == Some(p.stream)) {
            decoder.send(&p.payload)?;
            for _ in 0..256 {
                if decoder.receive()?.is_none() {
                    break;
                }
            }
        }
    }
    eprintln!("decoded_video_frames={video_frames} hardware_video={hardware_video}");
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
