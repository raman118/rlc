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

type Consumer = rtrb::Consumer<Sample>;
// A stream's closure returns its unique consumer only when the stream has been
// destroyed. This lets seek reopen the device without locks in the callback.
struct ConsumerLease {
    consumer: Option<Consumer>,
    return_to: std::sync::mpsc::SyncSender<Consumer>,
}
impl std::ops::Deref for ConsumerLease {
    type Target = Consumer;
    fn deref(&self) -> &Consumer {
        self.consumer.as_ref().expect("live consumer lease")
    }
}
impl std::ops::DerefMut for ConsumerLease {
    fn deref_mut(&mut self) -> &mut Consumer {
        self.consumer.as_mut().expect("live consumer lease")
    }
}
impl Drop for ConsumerLease {
    fn drop(&mut self) {
        if let Some(c) = self.consumer.take() {
            let _ = self.return_to.try_send(c);
        }
    }
}
pub struct AudioOutput {
    stream: Option<cpal::Stream>,
    device: cpal::Device,
    config: cpal::StreamConfig,
    format: cpal::SampleFormat,
    returned: std::sync::mpsc::Receiver<Consumer>,
    return_to: std::sync::mpsc::SyncSender<Consumer>,
    pub rate: u32,
    pub channels: u16,
}
fn backend(e: impl std::fmt::Display) -> MediaError {
    MediaError::Backend(e.to_string())
}
impl AudioOutput {
    pub fn open(shared: Arc<PlaybackShared>) -> Result<(Self, Producer)> {
        let host = if let Ok(name) = std::env::var("RLC_AUDIO_HOST") {
            let id = cpal::available_hosts()
                .into_iter()
                .find(|id| id.name().eq_ignore_ascii_case(&name))
                .ok_or_else(|| backend(format!("audio host unavailable: {name}")))?;
            cpal::host_from_id(id).map_err(backend)?
        } else {
            cpal::default_host()
        };
        let device = if let Ok(name) = std::env::var("RLC_AUDIO_DEVICE") {
            host.output_devices()
                .map_err(backend)?
                .find(|device| {
                    device
                        .description()
                        .is_ok_and(|description| description.name().contains(&name))
                })
                .ok_or_else(|| backend(format!("audio device unavailable: {name}")))?
        } else {
            host.default_output_device()
                .ok_or_else(|| backend("no output device"))?
        };
        let supported = device.default_output_config().map_err(backend)?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let rate = config.sample_rate;
        let channels = config.channels;
        let (producer, consumer) = rtrb::RingBuffer::new(rate as usize * channels as usize / 2);
        let (return_to, returned) = std::sync::mpsc::sync_channel(1);
        let mut output = Self {
            stream: None,
            device,
            config,
            format,
            returned,
            return_to,
            rate,
            channels,
        };
        output.start(consumer, shared)?;
        Ok((output, producer))
    }
    fn start(&mut self, consumer: Consumer, shared: Arc<PlaybackShared>) -> Result<()> {
        let lease = ConsumerLease {
            consumer: Some(consumer),
            return_to: self.return_to.clone(),
        };
        let stream = match self.format {
            cpal::SampleFormat::F32 => build::<f32>(&self.device, &self.config, lease, shared),
            cpal::SampleFormat::I16 => build::<i16>(&self.device, &self.config, lease, shared),
            cpal::SampleFormat::U16 => build::<u16>(&self.device, &self.config, lease, shared),
            other => return Err(backend(format!("unsupported device sample format {other}"))),
        }?;
        stream.play().map_err(backend)?;
        self.stream = Some(stream);
        Ok(())
    }
    pub fn reset(&mut self, shared: Arc<PlaybackShared>) -> Result<()> {
        // Closing the old stream discards its submitted buffers on the native
        // backend. Device-specific residual latency still needs loopback testing.
        self.stream.take();
        let consumer = self
            .returned
            .recv_timeout(std::time::Duration::from_secs(1))
            .map_err(backend)?;
        self.start(consumer, shared)
    }
}
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: ConsumerLease,
    shared: Arc<PlaybackShared>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let errors = shared.clone();
    let channels = usize::from(config.channels);
    let mut source_frame = vec![0.0; channels];
    let mut source_position = 0;
    let mut advance = 1.0;
    device
        .build_output_stream(
            *config,
            move |output: &mut [T], info| {
                let ts = info.timestamp();
                let latency = ts.playback.duration_since(ts.callback).as_micros() as i64;
                shared.latency_us.store(latency, Release);
                let paused = shared.paused.load(Acquire);
                let generation = shared.generation.load(Acquire);
                let volume = f32::from_bits(shared.volume_bits.load(Acquire));
                let speed = f64::from(f32::from_bits(shared.speed_bits.load(Acquire)));
                // Retire only obsolete data. A callback from before a seek must
                // leave samples of the newly active generation for the new stream.
                let _ = next_frame(&mut consumer, &shared, generation, &mut source_frame, false);
                let mut first = None;
                let mut missing = false;
                let mut output_frames = output.chunks_exact_mut(channels);
                for output_frame in &mut output_frames {
                    // A repeated frame does not read the queue, so it needs
                    // its own generation check when a seek closes this stream.
                    if !paused
                        && (advance >= 1.0 || shared.generation.load(Acquire) == generation)
                        && advance_frame(&mut advance, speed, &mut source_position, || {
                            next_frame(&mut consumer, &shared, generation, &mut source_frame, true)
                        })
                    {
                        first.get_or_insert(source_position);
                        for (value, source) in output_frame.iter_mut().zip(&source_frame) {
                            *value = T::from_sample(output_sample(*source, volume));
                        }
                    } else {
                        missing |= !paused;
                        output_frame.fill(T::from_sample(0.0));
                    }
                }
                output_frames.into_remainder().fill(T::from_sample(0.0));
                if let Some(position) =
                    first.filter(|_| shared.generation.load(Acquire) == generation)
                {
                    shared.position_us.store(
                        position.saturating_sub((latency as f64 * speed) as i64),
                        Release,
                    );
                }
                if missing {
                    shared
                        .underruns
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            },
            move |error| report_stream_error(&errors, error),
            None,
        )
        .map_err(backend)
}

fn report_stream_error(shared: &PlaybackShared, error: cpal::Error) {
    if error.kind() != cpal::ErrorKind::DeviceChanged {
        shared.device_error.store(true, Release);
    }
}

// Choose complete interleaved frames at the requested source rate. Repeating
// or skipping a frame changes pitch with speed, without buffering or DSP work.
fn advance_frame(
    advance: &mut f64,
    speed: f64,
    source_position: &mut i64,
    mut next: impl FnMut() -> Option<i64>,
) -> bool {
    while *advance >= 1.0 {
        let Some(position) = next() else {
            return false;
        };
        *source_position = position;
        *advance -= 1.0;
    }
    *advance += speed;
    true
}

fn next_frame(
    consumer: &mut Consumer,
    shared: &PlaybackShared,
    callback_generation: u64,
    output: &mut [f32],
    consume: bool,
) -> Option<i64> {
    let channels = output.len();
    while let Ok(candidate) = consumer.peek() {
        // Load after observing the head: publication of a new-generation sample
        // follows the seek's generation store. Only this thread can remove head.
        let active = shared.generation.load(Acquire);
        let current = candidate.generation == active;
        if current && (active != callback_generation || !consume) {
            return None;
        }
        let position = candidate.position_us;
        let frame = consumer.read_chunk(channels).ok()?;
        if current {
            let (head, tail) = frame.as_slices();
            for (value, sample) in output.iter_mut().zip(head.iter().chain(tail)) {
                *value = sample.value;
            }
        }
        frame.commit_all();
        shared
            .queued_samples
            .fetch_sub(channels, std::sync::atomic::Ordering::AcqRel);
        if current {
            return Some(position);
        }
    }
    None
}
fn output_sample(value: f32, volume: f32) -> f32 {
    let value = value * volume;
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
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
        if frame.rate() == 0
            || frame.rate() > 768_000
            || self.rate == 0
            || self.rate > 768_000
            || frame.channels() == 0
            || frame.channels() > 64
            || self.channels == 0
            || self.channels > 64
            || frame.samples() > 1_048_576
        {
            return Err(MediaError::Invalid(
                "audio metadata exceeds resampling limits".into(),
            ));
        }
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
        if capacity.saturating_mul(usize::from(self.channels)) > 4_194_304 {
            return Err(MediaError::Invalid("resampled audio exceeds 16 MiB".into()));
        }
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
    fn route_change_is_nonfatal_but_removed_device_is_persistent_failure() {
        let shared = PlaybackShared::default();
        report_stream_error(&shared, cpal::Error::new(cpal::ErrorKind::DeviceChanged));
        assert!(!shared.device_error.load(Acquire));
        report_stream_error(
            &shared,
            cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable),
        );
        assert!(shared.device_error.load(Acquire));
    }
    #[test]
    fn old_callback_preserves_new_seek_generation_even_when_paused() {
        let shared = PlaybackShared::default();
        let (mut producer, mut consumer) = rtrb::RingBuffer::new(4);
        for generation in [0, 1] {
            producer
                .write_chunk_uninit(2)
                .unwrap()
                .fill_from_iter([0.5, -0.5].map(|value| Sample {
                    generation,
                    value,
                    position_us: generation as i64,
                }));
        }
        shared.queued_samples.store(4, Release);
        shared.generation.store(1, Release);
        let mut frame = [0.0; 2];
        assert!(next_frame(&mut consumer, &shared, 0, &mut frame, true).is_none());
        assert_eq!(shared.queued_samples.load(Acquire), 2);
        assert_eq!(consumer.peek().unwrap().generation, 1);
        assert!(next_frame(&mut consumer, &shared, 1, &mut frame, false).is_none());
        assert_eq!(
            next_frame(&mut consumer, &shared, 1, &mut frame, true),
            Some(1)
        );
        assert_eq!(frame, [0.5, -0.5]);
        assert_eq!(shared.queued_samples.load(Acquire), 0);
    }
    #[test]
    fn rate_steps_preserve_the_fractional_source_cursor() {
        let mut advance = 1.0;
        let mut source_position = 0;
        let mut source = 0..;
        for (speed, expected) in [(0.5, 0), (0.5, 0), (1.5, 1), (1.5, 2), (2.0, 4)] {
            assert!(advance_frame(
                &mut advance,
                speed,
                &mut source_position,
                || source.next()
            ));
            assert_eq!(source_position, expected);
        }
        assert!(!advance_frame(
            &mut advance,
            2.0,
            &mut source_position,
            || None
        ));
        assert!(advance_frame(
            &mut advance,
            2.0,
            &mut source_position,
            || source.next()
        ));
        assert_eq!(source_position, 6);
    }
    #[test]
    fn nonfinite_and_amplified_pcm_is_safe_for_output() {
        for sample in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(output_sample(sample, 1.0), 0.0);
        }
        assert_eq!(output_sample(0.25, 2.0), 0.5);
        assert_eq!(output_sample(0.75, 2.0), 1.0);
        assert_eq!(output_sample(-0.75, 2.0), -1.0);
    }
    #[test]
    fn invalid_audio_metadata_is_rejected_before_resampling() {
        let mut input = ffmpeg::frame::Audio::empty();
        assert!(Resampler::new(48000, 2).convert(&mut input).is_err());
        input.set_rate(48000);
        assert!(Resampler::new(0, 2).convert(&mut input).is_err());
        assert!(Resampler::new(48000, 0).convert(&mut input).is_err());
    }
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
