//! Demux contracts and the FFmpeg implementation.
#![forbid(unsafe_code)]
use ffmpeg_next as ffmpeg;
use rlc_core::{MediaError, MediaInfo, Packet, Result, StreamInfo, StreamKind, TimeBase};
use std::path::Path;

pub trait Demuxer {
    type Payload: Send;
    fn info(&self) -> &MediaInfo;
    fn read(&mut self) -> Result<Option<Packet<Self::Payload>>>;
    fn seek(&mut self, position_us: i64, generation: u64) -> Result<()>;
}

fn backend(error: ffmpeg::Error) -> MediaError {
    if error == ffmpeg::Error::InvalidData {
        MediaError::Corrupt(error.to_string())
    } else {
        MediaError::Backend(error.to_string())
    }
}
fn timestamp(value: i64) -> Option<i64> {
    (value != i64::MIN).then_some(value)
}

pub struct FfmpegDemuxer {
    input: ffmpeg::format::context::Input,
    info: MediaInfo,
    generation: u64,
}
impl FfmpegDemuxer {
    pub fn open(path: &Path) -> Result<Self> {
        // Accept local files only; do not interpret user input as an FFmpeg URL.
        let path = std::fs::canonicalize(path).map_err(|e| MediaError::Backend(e.to_string()))?;
        ffmpeg::init().map_err(backend)?;
        let input = ffmpeg::format::input(&path).map_err(backend)?;
        let streams = input
            .streams()
            .map(|stream| {
                let tb = stream.time_base();
                let time_base = TimeBase {
                    numerator: tb.numerator(),
                    denominator: tb.denominator(),
                };
                let parameters = stream.parameters();
                StreamInfo {
                    index: stream.index(),
                    kind: match parameters.medium() {
                        ffmpeg::media::Type::Audio => StreamKind::Audio,
                        ffmpeg::media::Type::Video => StreamKind::Video,
                        ffmpeg::media::Type::Subtitle => StreamKind::Subtitle,
                        _ => StreamKind::Other,
                    },
                    codec: parameters.id().name().to_owned(),
                    time_base,
                    duration_us: timestamp(stream.duration()).and_then(|t| time_base.to_micros(t)),
                    start_us: timestamp(stream.start_time()).and_then(|t| time_base.to_micros(t)),
                    language: stream.metadata().get("language").map(str::to_owned),
                }
            })
            .collect();
        let info = MediaInfo {
            container: input.format().name().to_owned(),
            duration_us: timestamp(input.duration()).filter(|d| *d >= 0),
            streams,
        };
        Ok(Self {
            input,
            info,
            generation: 0,
        })
    }
    /// Backend-only bootstrap data; core contracts contain no FFmpeg types.
    pub fn parameters(&self, index: usize) -> Result<ffmpeg::codec::Parameters> {
        self.input
            .stream(index)
            .map(|s| s.parameters().clone())
            .ok_or_else(|| MediaError::Invalid(format!("stream {index}")))
    }
}
impl Demuxer for FfmpegDemuxer {
    type Payload = ffmpeg::Packet;
    fn info(&self) -> &MediaInfo {
        &self.info
    }
    fn read(&mut self) -> Result<Option<Packet<Self::Payload>>> {
        let mut payload = ffmpeg::Packet::empty();
        match payload.read(&mut self.input) {
            Ok(()) => {
                let stream = payload.stream();
                let time_base = self
                    .info
                    .streams
                    .iter()
                    .find(|s| s.index == stream)
                    .ok_or_else(|| MediaError::Backend("packet has unknown stream".into()))?
                    .time_base;
                Ok(Some(Packet {
                    stream,
                    pts: payload.pts(),
                    dts: payload.dts(),
                    time_base,
                    generation: self.generation,
                    payload,
                }))
            }
            Err(ffmpeg::Error::Eof) => Ok(None),
            Err(error) => Err(backend(error)),
        }
    }
    fn seek(&mut self, position_us: i64, generation: u64) -> Result<()> {
        if position_us < 0 {
            return Err(MediaError::Invalid("negative seek target".into()));
        }
        self.input
            .seek(position_us, ..position_us)
            .map_err(backend)?;
        self.generation = generation;
        Ok(())
    }
}
