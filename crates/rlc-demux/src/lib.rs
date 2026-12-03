//! Demux contracts and the FFmpeg implementation.
//!
//! Metadata inspection does not create an audio device or a window:
//!
//! ```no_run
//! use std::path::Path;
//! use rlc_demux::{Demuxer, FfmpegDemuxer};
//!
//! # fn main() -> rlc_core::Result<()> {
//! let demux = FfmpegDemuxer::open(Path::new("local-media.mkv"))?;
//! println!("{}: {} streams", demux.info().container, demux.info().streams.len());
//! # Ok(())
//! # }
//! ```
#![forbid(unsafe_code)]
use ffmpeg_next as ffmpeg;
use rlc_core::{MediaError, MediaInfo, Packet, Result, StreamInfo, StreamKind, TimeBase};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
const OPERATION_TIMEOUT: Duration = Duration::from_secs(10);
// Only self-contained media: no manifests, concat scripts or image sequences.
const FORMATS: &str =
    "mov,matroska,webm,avi,ogg,wav,flac,mp3,aac,aiff,asf,ape,au,ac3,eac3,mpeg,mpegts,h264,hevc";
struct Deadline {
    origin: Instant,
    limit_us: AtomicU64,
}
impl Deadline {
    fn arm(&self) {
        self.limit_us.store(
            self.elapsed_us()
                .saturating_add(OPERATION_TIMEOUT.as_micros() as u64),
            Relaxed,
        );
    }
    fn elapsed_us(&self) -> u64 {
        self.origin.elapsed().as_micros().min(u64::MAX as u128) as u64
    }
    fn expired(&self) -> bool {
        self.elapsed_us() >= self.limit_us.load(Relaxed)
    }
}

/// A single-owner source of backend-owned packets and stream metadata.
///
/// Timestamps retain their stream time base. Seeking takes signed microseconds
/// and tags subsequent packets with the caller's discontinuity generation.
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
    deadline: Arc<Deadline>,
}
impl FfmpegDemuxer {
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with_interrupt(path, || false)
    }
    /// Cancellation is polled by FFmpeg between I/O/probe operations. It cannot
    /// preempt a blocking kernel filesystem read or an arbitrary native codec.
    pub fn open_with_interrupt<F>(path: &Path, cancelled: F) -> Result<Self>
    where
        F: FnMut() -> bool + Send + 'static,
    {
        // Check before opening (notably FIFOs) and again on the opened handle.
        // A hostile concurrent filesystem replacement remains outside this boundary.
        let metadata = std::fs::metadata(path).map_err(|e| MediaError::Backend(e.to_string()))?;
        if !metadata.is_file() {
            return Err(MediaError::Invalid(
                "media input must be a regular file".into(),
            ));
        }
        let file = std::fs::File::open(path).map_err(|e| MediaError::Backend(e.to_string()))?;
        if !file
            .metadata()
            .map_err(|e| MediaError::Backend(e.to_string()))?
            .is_file()
        {
            return Err(MediaError::Invalid(
                "media input must be a regular file".into(),
            ));
        }
        Self::open_regular_file(file, cancelled)
    }

    /// Probe an owned read-only handle whose caller has verified it is a regular file.
    pub fn open_regular_file<F>(file: std::fs::File, mut cancelled: F) -> Result<Self>
    where
        F: FnMut() -> bool + Send + 'static,
    {
        ffmpeg::init().map_err(backend)?;
        let deadline = Arc::new(Deadline {
            origin: Instant::now(),
            limit_us: AtomicU64::new(0),
        });
        deadline.arm();
        let clock = deadline.clone();
        let io = ffmpeg::format::context::StreamIo::from_read_seek(file).map_err(backend)?;
        let mut options = ffmpeg::Dictionary::new();
        // The top-level handle is already open. No native protocol is needed;
        // deny all secondary URLs, including file:, http:, pipe: and concat:.
        options.set("protocol_whitelist", "NONE");
        options.set("format_whitelist", FORMATS);
        options.set("probesize", "5242880");
        options.set("analyzeduration", "5000000");
        options.set("max_streams", "128");
        options.set("max_probe_packets", "2500");
        let input =
            ffmpeg::format::input_from_stream_with_interrupt(io, None, Some(options), move || {
                cancelled() || clock.expired()
            })
            .map_err(backend)?;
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
            deadline,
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
        self.deadline.arm();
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
        self.deadline.arm();
        self.input
            .seek(position_us, ..position_us)
            .map_err(backend)?;
        self.generation = generation;
        Ok(())
    }
}
