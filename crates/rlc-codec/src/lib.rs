//! Decoder interfaces with explicit packet, drain and flush operations.
#![deny(unsafe_code)]
#[cfg(all(feature = "vaapi", target_os = "linux"))]
#[allow(unsafe_code)]
mod vaapi;
use ffmpeg_next as ffmpeg;
use rlc_core::{MediaError, Result};

pub trait Decoder {
    type Packet;
    type Frame;
    fn send(&mut self, packet: &Self::Packet) -> Result<()>;
    fn receive(&mut self) -> Result<Option<Self::Frame>>;
    fn drain(&mut self) -> Result<()>;
    fn flush(&mut self);
}
fn backend(e: ffmpeg::Error) -> MediaError {
    if e == ffmpeg::Error::InvalidData {
        MediaError::Corrupt(e.to_string())
    } else {
        MediaError::Backend(e.to_string())
    }
}
fn receive_result<T>(
    result: std::result::Result<(), ffmpeg::Error>,
    frame: T,
) -> Result<Option<T>> {
    match result {
        Ok(()) => Ok(Some(frame)),
        Err(ffmpeg::Error::Eof | ffmpeg::Error::InvalidData) => Ok(None),
        Err(ffmpeg::Error::Other { errno }) if errno == ffmpeg::error::EAGAIN => Ok(None),
        Err(error) => Err(backend(error)),
    }
}
pub struct FfmpegAudioDecoder(ffmpeg::decoder::Audio);
impl FfmpegAudioDecoder {
    pub fn new(parameters: ffmpeg::codec::Parameters) -> Result<Self> {
        let context =
            ffmpeg::codec::context::Context::from_parameters(parameters).map_err(backend)?;
        let codec = ffmpeg::decoder::find(context.id())
            .ok_or_else(|| MediaError::Backend("audio decoder unavailable".into()))?;
        let mut options = ffmpeg::Dictionary::new();
        options.set("max_samples", "1048576");
        options.set("threads", "1");
        Ok(Self(
            context
                .decoder()
                .open_as_with(codec, options)
                .and_then(|d| d.audio())
                .map_err(backend)?,
        ))
    }
}
impl Decoder for FfmpegAudioDecoder {
    type Packet = ffmpeg::Packet;
    type Frame = ffmpeg::frame::Audio;
    fn send(&mut self, packet: &Self::Packet) -> Result<()> {
        self.0.send_packet(packet).map_err(backend)
    }
    fn receive(&mut self) -> Result<Option<Self::Frame>> {
        let mut frame = ffmpeg::frame::Audio::empty();
        let result = self.0.receive_frame(&mut frame);
        receive_result(result, frame)
    }
    fn drain(&mut self) -> Result<()> {
        self.0.send_eof().map_err(backend)
    }
    fn flush(&mut self) {
        self.0.flush();
    }
}

pub struct FfmpegVideoDecoder(ffmpeg::decoder::Video);
impl FfmpegVideoDecoder {
    pub fn new(parameters: ffmpeg::codec::Parameters) -> Result<Self> {
        #[cfg(all(feature = "vaapi", target_os = "linux"))]
        match vaapi::open(parameters.clone()) {
            Ok(decoder) => {
                tracing::info!("VAAPI decoder configured");
                return Ok(Self(decoder));
            }
            Err(error) => tracing::warn!(%error, "VAAPI unavailable; using software decoder"),
        }
        let context =
            ffmpeg::codec::context::Context::from_parameters(parameters).map_err(backend)?;
        let codec = ffmpeg::decoder::find(context.id())
            .ok_or_else(|| MediaError::Backend("video decoder unavailable".into()))?;
        Ok(Self(
            context
                .decoder()
                .open_as_with(codec, video_options())
                .and_then(|d| d.video())
                .map_err(backend)?,
        ))
    }
}
impl Decoder for FfmpegVideoDecoder {
    type Packet = ffmpeg::Packet;
    type Frame = ffmpeg::frame::Video;
    fn send(&mut self, packet: &Self::Packet) -> Result<()> {
        self.0.send_packet(packet).map_err(backend)
    }
    fn receive(&mut self) -> Result<Option<Self::Frame>> {
        let mut frame = ffmpeg::frame::Video::empty();
        let result = self.0.receive_frame(&mut frame);
        let frame = receive_result(result, frame)?;
        #[cfg(all(feature = "vaapi", target_os = "linux"))]
        if let Some(frame) = frame {
            if frame.format() == ffmpeg::format::Pixel::VAAPI {
                return Ok(Some(vaapi::download(&frame)?));
            }
            return Ok(Some(frame));
        }
        Ok(frame)
    }
    fn drain(&mut self) -> Result<()> {
        self.0.send_eof().map_err(backend)
    }
    fn flush(&mut self) {
        self.0.flush();
    }
}
/// Common 8-bit planar formats remain YUV. Unusual formats use an explicit
/// swscale fallback to YUV420P; YUV-to-RGB still happens on the GPU.
pub fn video_frame(
    frame: &ffmpeg::frame::Video,
    pts_us: i64,
    generation: u64,
) -> Result<rlc_core::VideoFrame> {
    use ffmpeg::{
        color::{Range, Space},
        format::Pixel,
    };
    if frame.width() == 0
        || frame.height() == 0
        || frame.width() > 8192
        || frame.height() > 8192
        || u64::from(frame.width()) * u64::from(frame.height()) > 17_000_000
    {
        return Err(MediaError::Invalid(
            "video dimensions exceed 8192 limit".into(),
        ));
    }
    let mut converted = ffmpeg::frame::Video::empty();
    let source = if matches!(
        frame.format(),
        Pixel::YUV420P | Pixel::YUVJ420P | Pixel::NV12
    ) {
        frame
    } else {
        let mut scaler = ffmpeg::software::scaling::Context::get(
            frame.format(),
            frame.width(),
            frame.height(),
            Pixel::YUV420P,
            frame.width(),
            frame.height(),
            ffmpeg::software::scaling::flag::Flags::BILINEAR,
        )
        .map_err(backend)?;
        scaler.run(frame, &mut converted).map_err(backend)?;
        &converted
    };
    let aspect = frame.aspect_ratio();
    let pixel_aspect = if aspect.numerator() > 0 && aspect.denominator() > 0 {
        f64::from(aspect)
    } else {
        1.0
    };
    let (planes, strides) = if source.format() == Pixel::NV12 {
        let width = source.width().div_ceil(2) as usize;
        let height = source.height().div_ceil(2) as usize;
        let mut u = Vec::with_capacity(width * height);
        let mut v = Vec::with_capacity(width * height);
        let interleaved = source.data(1);
        let stride = source.stride(1);
        if stride < width * 2 || interleaved.len() < stride * height {
            return Err(MediaError::Invalid("truncated NV12 plane".into()));
        }
        for row in 0..height {
            for pair in interleaved[row * stride..row * stride + width * 2]
                .as_chunks::<2>()
                .0
            {
                u.push(pair[0]);
                v.push(pair[1]);
            }
        }
        (
            [source.data(0).to_vec(), u, v],
            [source.stride(0), width, width],
        )
    } else {
        (
            std::array::from_fn(|i| source.data(i).to_vec()),
            std::array::from_fn(|i| source.stride(i)),
        )
    };
    Ok(rlc_core::VideoFrame {
        width: frame.width(),
        height: frame.height(),
        planes,
        strides,
        pts_us,
        generation,
        full_range: frame.color_range() == Range::JPEG || frame.format() == Pixel::YUVJ420P,
        matrix: match frame.color_space() {
            Space::BT709 => rlc_core::ColorMatrix::Bt709,
            Space::BT2020NCL | Space::BT2020CL => rlc_core::ColorMatrix::Bt2020,
            _ => rlc_core::ColorMatrix::Bt601,
        },
        aspect: f64::from(frame.width()) / f64::from(frame.height()) * pixel_aspect,
    })
}

/// Bound native decode dimensions before frame allocation (not just GPU upload).
fn video_options() -> ffmpeg::Dictionary<'static> {
    let mut options = ffmpeg::Dictionary::new();
    options.set("max_pixels", "17000000");
    options.set("threads", "1");
    options
}
