//! Pipeline workers, bounded queues and player controls.
#![forbid(unsafe_code)]
use crossbeam_channel::{bounded, Receiver, Sender};
use rlc_audio::{AudioOutput, Producer, Resampler, Sample};
use rlc_codec::{Decoder, FfmpegAudioDecoder};
use rlc_core::{MediaError, Packet, PlaybackShared, Result, StreamKind, TimeBase};
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering::*},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

enum Command {
    Seek(i64, u64),
    Stop,
}
enum Message {
    Packet(Packet<ffmpeg_next::Packet>),
    Eof(u64),
}
struct Runtime {
    shared: Arc<PlaybackShared>,
    target_us: AtomicI64,
    decoded_eof: AtomicBool,
}
pub struct Player {
    runtime: Arc<Runtime>,
    commands: Sender<Command>,
    errors: Receiver<String>,
    workers: Vec<JoinHandle<()>>,
    _output: AudioOutput,
    pub duration_us: Option<i64>,
}
impl Player {
    pub fn open(path: &Path) -> Result<Self> {
        let demux = FfmpegDemuxer::open(path)?;
        let stream = demux
            .info()
            .streams
            .iter()
            .find(|s| s.kind == StreamKind::Audio)
            .ok_or_else(|| MediaError::Invalid("file has no audio stream".into()))?
            .clone();
        let duration_us = demux.info().duration_us;
        let decoder = FfmpegAudioDecoder::new(demux.parameters(stream.index)?)?;
        let runtime = Arc::new(Runtime {
            shared: Arc::new(PlaybackShared::default()),
            target_us: AtomicI64::new(i64::MIN),
            decoded_eof: AtomicBool::new(false),
        });
        let (output, producer) = AudioOutput::open(runtime.shared.clone())?;
        tracing::info!(
            rate = output.rate,
            channels = output.channels,
            "opened audio device"
        );
        let rate = output.rate;
        let channels = output.channels;
        let (commands, controls) = bounded(8);
        let (packets, input) = bounded(32);
        let (errors_tx, errors) = bounded(8);
        let demux_runtime = runtime.clone();
        let demux_errors = errors_tx.clone();
        let demux_worker = thread::spawn(move || {
            if let Err(e) = demux_loop(demux, stream.index, controls, packets, &demux_runtime) {
                let _ = demux_errors.try_send(e.to_string());
                demux_runtime.shared.stopped.store(true, Release);
            }
        });
        let audio_runtime = runtime.clone();
        let audio_worker = thread::spawn(move || {
            if let Err(e) = audio_loop(
                decoder,
                input,
                producer,
                rate,
                channels,
                stream.time_base,
                &audio_runtime,
            ) {
                let _ = errors_tx.try_send(e.to_string());
                audio_runtime.shared.stopped.store(true, Release);
            }
        });
        Ok(Self {
            runtime,
            commands,
            errors,
            workers: vec![demux_worker, audio_worker],
            _output: output,
            duration_us,
        })
    }
    pub fn shared(&self) -> &Arc<PlaybackShared> {
        &self.runtime.shared
    }
    pub fn set_paused(&self, paused: bool) {
        self.runtime.shared.paused.store(paused, Release);
    }
    pub fn set_volume(&self, volume: f32) {
        self.runtime
            .shared
            .volume_bits
            .store(volume.clamp(0.0, 2.0).to_bits(), Release);
    }
    pub fn seek(&self, target_us: i64) -> Result<()> {
        let target = target_us.max(0).min(self.duration_us.unwrap_or(i64::MAX));
        let generation = self.runtime.shared.generation.load(Acquire).wrapping_add(1);
        // Reserve queue capacity before invalidating data: a failed command changes no state.
        if self.commands.is_full() {
            return Err(MediaError::Backend("control queue full; retry seek".into()));
        }
        self.runtime.target_us.store(target, Release);
        self.runtime.decoded_eof.store(false, Release);
        self.runtime.shared.generation.store(generation, Release);
        self.runtime.shared.position_us.store(target, Release);
        self.commands
            .try_send(Command::Seek(target, generation))
            .map_err(|e| MediaError::Backend(e.to_string()))
    }
    pub fn position_us(&self) -> i64 {
        self.runtime.shared.position_us.load(Acquire)
    }
    pub fn finished(&self) -> bool {
        self.runtime.decoded_eof.load(Acquire)
            && self.runtime.shared.queued_samples.load(Acquire) == 0
    }
    pub fn check_error(&self) -> Result<()> {
        if let Ok(e) = self.errors.try_recv() {
            return Err(MediaError::Backend(e));
        }
        if self.runtime.shared.device_error.load(Acquire) {
            return Err(MediaError::Backend("audio device failed".into()));
        }
        Ok(())
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.runtime.shared.stopped.store(true, Release);
        let _ = self.commands.try_send(Command::Stop);
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
fn command(command: Command, demux: &mut FfmpegDemuxer) -> Result<bool> {
    match command {
        Command::Stop => Ok(false),
        Command::Seek(target, generation) => {
            demux.seek(target, generation)?;
            Ok(true)
        }
    }
}
fn demux_loop(
    mut demux: FfmpegDemuxer,
    audio_index: usize,
    controls: Receiver<Command>,
    packets: Sender<Message>,
    runtime: &Runtime,
) -> Result<()> {
    let mut eof = false;
    while !runtime.shared.stopped.load(Acquire) {
        if let Ok(c) = controls.try_recv() {
            if !command(c, &mut demux)? {
                break;
            }
            eof = false;
        }
        if eof {
            if let Ok(c) = controls.recv_timeout(Duration::from_millis(10)) {
                if !command(c, &mut demux)? {
                    break;
                }
                eof = false;
            }
            continue;
        }
        let message = match demux.read()? {
            Some(packet) if packet.stream == audio_index => {
                if packet.payload.size() > 16 * 1024 * 1024 {
                    return Err(MediaError::Invalid("packet exceeds 16 MiB limit".into()));
                }
                Message::Packet(packet)
            }
            Some(_) => continue,
            None => {
                eof = true;
                Message::Eof(runtime.shared.generation.load(Acquire))
            }
        };
        crossbeam_channel::select! {
            send(packets, message) -> result => if result.is_err() { break; },
            recv(controls) -> result => match result {
                Ok(c) => { if !command(c, &mut demux)? { break; } eof = false; }
                Err(_) => break,
            },
            default(Duration::from_millis(10)) => {
                // Retry the same packet, with commands still able to interrupt a full queue.
                let mut pending = message;
                loop {
                    if runtime.shared.stopped.load(Acquire) { return Ok(()); }
                    if let Ok(c) = controls.try_recv() {
                        if !command(c, &mut demux)? { return Ok(()); } eof = false; break;
                    }
                    match packets.send_timeout(pending, Duration::from_millis(10)) {
                        Ok(()) => break,
                        Err(crossbeam_channel::SendTimeoutError::Timeout(m)) => pending = m,
                        Err(_) => return Ok(()),
                    }
                }
            }
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn audio_loop(
    mut decoder: FfmpegAudioDecoder,
    input: Receiver<Message>,
    mut producer: Producer,
    rate: u32,
    channels: u16,
    tb: TimeBase,
    runtime: &Runtime,
) -> Result<()> {
    let mut generation = 0;
    let mut resampler = Resampler::new(rate, channels);
    let mut cursor_us = 0;
    while !runtime.shared.stopped.load(Acquire) {
        let Ok(message) = input.recv_timeout(Duration::from_millis(10)) else {
            continue;
        };
        let incoming = match &message {
            Message::Packet(p) => p.generation,
            Message::Eof(g) => *g,
        };
        if incoming != runtime.shared.generation.load(Acquire) {
            continue;
        }
        if incoming != generation {
            generation = incoming;
            decoder.flush();
            resampler.reset();
            cursor_us = runtime.target_us.load(Acquire);
        }
        let eof = matches!(message, Message::Eof(_));
        match message {
            Message::Packet(packet) => decoder.send(&packet.payload)?,
            Message::Eof(_) => decoder.drain()?,
        }
        while let Some(mut frame) = decoder.receive()? {
            // PTS belongs to the original stream time base, including negative timestamps.
            if let Some(pts) = frame.pts().and_then(|p| tb.to_micros(p)) {
                cursor_us = pts;
            }
            let samples = resampler.convert(&mut frame)?;
            enqueue(
                &mut producer,
                &samples,
                &mut cursor_us,
                rate,
                channels,
                generation,
                runtime,
            );
        }
        if eof {
            let samples = resampler.drain()?;
            enqueue(
                &mut producer,
                &samples,
                &mut cursor_us,
                rate,
                channels,
                generation,
                runtime,
            );
            if generation == runtime.shared.generation.load(Acquire) {
                runtime.decoded_eof.store(true, Release);
            }
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn enqueue(
    producer: &mut Producer,
    samples: &[f32],
    cursor_us: &mut i64,
    rate: u32,
    channels: u16,
    generation: u64,
    runtime: &Runtime,
) {
    let start = *cursor_us;
    for (index, &value) in samples.iter().enumerate() {
        let position = start + (index / usize::from(channels)) as i64 * 1_000_000 / i64::from(rate);
        if position < runtime.target_us.load(Acquire) {
            continue;
        }
        loop {
            if runtime.shared.stopped.load(Acquire)
                || runtime.shared.generation.load(Acquire) != generation
            {
                return;
            }
            if producer.slots() > 0 {
                runtime.shared.queued_samples.fetch_add(1, AcqRel);
                producer
                    .push(Sample {
                        value,
                        generation,
                        position_us: position,
                    })
                    .expect("single producer reserved capacity");
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    *cursor_us =
        start + (samples.len() / usize::from(channels)) as i64 * 1_000_000 / i64::from(rate);
}
