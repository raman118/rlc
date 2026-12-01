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
    /// Whether the codec context is actually producing VAAPI hardware frames.
    pub fn is_hardware_accelerated(&self) -> bool {
        self.0.format() == ffmpeg::format::Pixel::VAAPI
    }
    /// Nominal coded frame duration, when supplied by the decoder.
    pub fn frame_duration_us(&self) -> Option<i64> {
        let rate = self.0.frame_rate()?;
        rlc_core::TimeBase {
            numerator: rate.denominator(),
            denominator: rate.numerator(),
        }
        .to_micros(1)
        .filter(|duration| *duration > 0)
    }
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
    if frame.planes() == 0 {
        return Err(MediaError::Invalid(
            "video frame has no allocated planes".into(),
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
    let count = if source.format() == Pixel::NV12 { 2 } else { 3 };
    if source.planes() < count {
        return Err(MediaError::Invalid("video frame is missing planes".into()));
    }
    let mut total_bytes = 0usize;
    for i in 0..count {
        // ffmpeg-next::data constructs a native slice from unsigned stride *
        // height. Reject negative (cast to huge usize), oversized and malformed
        // strides BEFORE calling it, including on the fallback scaler output.
        let width = source.plane_width(i) as usize * if i == 1 && count == 2 { 2 } else { 1 };
        let size = checked_plane_bytes(source.stride(i), width, source.plane_height(i) as usize)?;
        total_bytes = total_bytes
            .checked_add(size)
            .filter(|n| *n <= 64 * 1024 * 1024)
            .ok_or_else(|| MediaError::Invalid("decoded video exceeds 64 MiB".into()))?;
    }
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

fn checked_plane_bytes(stride: usize, width: usize, height: usize) -> Result<usize> {
    if stride < width || stride > 65536 || width == 0 || height == 0 {
        return Err(MediaError::Invalid(
            "unsupported native plane stride".into(),
        ));
    }
    stride
        .checked_mul(height)
        .filter(|n| *n <= 64 * 1024 * 1024)
        .ok_or_else(|| MediaError::Invalid("native video plane exceeds budget".into()))
}

/// Bound native decode dimensions before frame allocation (not just GPU upload).
fn video_options() -> ffmpeg::Dictionary<'static> {
    let mut options = ffmpeg::Dictionary::new();
    options.set("max_pixels", "17000000");
    options.set("threads", "1");
    options
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    #[test]
    fn negative_and_oversize_native_strides_are_rejected() {
        assert!(checked_plane_bytes(usize::MAX, 64, 48).is_err());
        assert!(checked_plane_bytes(32, 64, 48).is_err());
        assert!(checked_plane_bytes(65536, 64, 65536).is_err());
        assert_eq!(checked_plane_bytes(64, 64, 48).unwrap(), 3072);
    }
    #[test]
    fn missing_native_planes_are_rejected_without_slice_construction() {
        let mut frame = ffmpeg::frame::Video::empty();
        frame.set_width(64);
        frame.set_height(48);
        frame.set_format(ffmpeg::format::Pixel::YUV420P);
        assert!(video_frame(&frame, 0, 0).is_err());
    }
}
