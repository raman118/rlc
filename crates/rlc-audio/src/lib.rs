//! Device output and resampling. No allocation or locks in the audio callback.
#![forbid(unsafe_code)]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ffmpeg_next as ffmpeg;
use rlc_core::{MediaError, PlaybackShared, Result};
use std::sync::{atomic::Ordering::Acquire, atomic::Ordering::Release, Arc};

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub value: f32,
    pub generation: u64,
    pub position_us: i64,
}
pub type Producer = rtrb::Producer<Sample>;

pub struct AudioOutput {
    _stream: cpal::Stream,
    pub rate: u32,
    pub channels: u16,
}
fn backend(e: impl std::fmt::Display) -> MediaError {
    MediaError::Backend(e.to_string())
}
impl AudioOutput {
    pub fn open(shared: Arc<PlaybackShared>) -> Result<(Self, Producer)> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| MediaError::Backend("no output device".into()))?;
        let supported = device.default_output_config().map_err(backend)?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let rate = config.sample_rate.0;
        let channels = config.channels;
        let (producer, consumer) = rtrb::RingBuffer::new(rate as usize * channels as usize / 2);
        let stream = match format {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config, consumer, shared),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config, consumer, shared),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config, consumer, shared),
            _ => {
                return Err(MediaError::Backend(format!(
                    "unsupported device sample format {format}"
                )))
            }
        }?;
        stream.play().map_err(backend)?;
        Ok((
            Self {
                _stream: stream,
                rate,
                channels,
            },
            producer,
        ))
    }
}
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: rtrb::Consumer<Sample>,
    shared: Arc<PlaybackShared>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let errors = shared.clone();
    device
        .build_output_stream(
            config,
            move |output: &mut [T], info| {
                let ts = info.timestamp();
                let latency = ts
                    .playback
                    .duration_since(&ts.callback)
                    .unwrap_or_default()
                    .as_micros() as i64;
                shared.latency_us.store(latency, Release);
                let paused = shared.paused.load(Acquire);
                let generation = shared.generation.load(Acquire);
                let volume = f32::from_bits(shared.volume_bits.load(Acquire));
                let mut last = None;
                let mut missing = false;
                for value in output {
                    let mut sample = None;
                    if !paused {
                        while let Ok(candidate) = consumer.pop() {
                            shared
                                .queued_samples
                                .fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
                            if candidate.generation == generation {
                                sample = Some(candidate);
                                break;
                            }
                        }
                    }
                    *value = T::from_sample(match sample {
                        Some(sample) => {
                            last = Some(sample.position_us);
                            sample.value * volume
                        }
                        None => {
                            missing |= !paused;
                            0.0
                        }
                    });
                }
                if let Some(position) = last {
                    shared
                        .position_us
                        .store(position.saturating_sub(latency), Release);
                }
                if missing {
                    shared
                        .underruns
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            },
            move |_| {
                errors.device_error.store(true, Release);
            },
            None,
        )
        .map_err(backend)
}

pub struct Resampler {
    context: Option<ffmpeg::software::resampling::Context>,
    rate: u32,
    channels: u16,
}
impl Resampler {
    pub fn new(rate: u32, channels: u16) -> Self {
        Self {
            context: None,
            rate,
            channels,
        }
    }
    pub fn reset(&mut self) {
        self.context = None;
    }
    fn output(&self, samples: usize) -> ffmpeg::frame::Audio {
        let mut out = ffmpeg::frame::Audio::new(
            ffmpeg::format::Sample::F32(ffmpeg::format::sample::Type::Packed),
            samples,
            ffmpeg::ChannelLayout::default(i32::from(self.channels)),
        );
        out.set_rate(self.rate);
        out
    }
    pub fn convert(&mut self, frame: &mut ffmpeg::frame::Audio) -> Result<Vec<f32>> {
        let mut layout = frame.channel_layout();
        if layout.is_empty() {
            layout = ffmpeg::ChannelLayout::default(i32::from(frame.channels()));
            frame.set_channel_layout(layout);
        }
        if self.context.as_ref().is_none_or(|c| {
            c.input().format != frame.format()
                || c.input().rate != frame.rate()
                || c.input().channel_layout != layout
        }) {
            self.context = Some(
                ffmpeg::software::resampling::Context::get(
                    frame.format(),
                    layout,
                    frame.rate(),
                    ffmpeg::format::Sample::F32(ffmpeg::format::sample::Type::Packed),
                    ffmpeg::ChannelLayout::default(i32::from(self.channels)),
                    self.rate,
                )
                .map_err(backend)?,
            );
        }
        let capacity = ((frame.samples() as u64 * u64::from(self.rate))
            .div_ceil(u64::from(frame.rate()))
            + 256) as usize;
        let mut out = self.output(capacity);
        self.context
            .as_mut()
            .expect("resampler initialized")
            .run(frame, &mut out)
            .map_err(backend)?;
        Ok(samples(&out))
    }
    pub fn drain(&mut self) -> Result<Vec<f32>> {
        let mut result = Vec::new();
        loop {
            let mut out = self.output(4096);
            let Some(context) = &mut self.context else {
                break;
            };
            let delay = context.flush(&mut out).map_err(backend)?;
            result.extend(samples(&out));
            if delay.is_none() || out.samples() == 0 {
                break;
            }
        }
        Ok(result)
    }
}
fn samples(frame: &ffmpeg::frame::Audio) -> Vec<f32> {
    frame.data(0)[..frame.samples() * usize::from(frame.channels()) * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_ne_bytes(*b))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resample_and_drain_preserve_duration() {
        let mut input = ffmpeg::frame::Audio::new(
            ffmpeg::format::Sample::I16(ffmpeg::format::sample::Type::Packed),
            4410,
            ffmpeg::ChannelLayout::MONO,
        );
        input.set_rate(44100);
        input.data_mut(0).fill(0);
        let mut converter = Resampler::new(48000, 2);
        let mut output = converter.convert(&mut input).unwrap();
        output.extend(converter.drain().unwrap());
        assert!((output.len() as i64 - 9600).abs() <= 4);
        assert!(output.iter().all(|x| x.abs() < 0.0001));
    }
}
