//! Decoder interfaces with explicit packet, drain and flush operations.
#![forbid(unsafe_code)]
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
    MediaError::Backend(e.to_string())
}
fn receive_result<T>(
    result: std::result::Result<(), ffmpeg::Error>,
    frame: T,
) -> Result<Option<T>> {
    match result {
        Ok(()) => Ok(Some(frame)),
        Err(ffmpeg::Error::Eof) => Ok(None),
        Err(ffmpeg::Error::Other { errno }) if errno == ffmpeg::error::EAGAIN => Ok(None),
        Err(error) => Err(backend(error)),
    }
}
pub struct FfmpegAudioDecoder(ffmpeg::decoder::Audio);
impl FfmpegAudioDecoder {
    pub fn new(parameters: ffmpeg::codec::Parameters) -> Result<Self> {
        let context =
            ffmpeg::codec::context::Context::from_parameters(parameters).map_err(backend)?;
        Ok(Self(context.decoder().audio().map_err(backend)?))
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
