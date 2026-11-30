//! Pipeline workers, bounded queues, clocks and presentation decisions.
#![forbid(unsafe_code)]
use crossbeam_channel::{bounded, Receiver, Sender};
use rlc_audio::{AudioOutput, Producer, Resampler, Sample};
use rlc_codec::{Decoder, FfmpegAudioDecoder, FfmpegVideoDecoder};
use rlc_core::{MediaError, Packet, PlaybackShared, Result, StreamKind, TimeBase, VideoFrame};
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::{
    cell::{Cell, RefCell},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering::*},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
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
    video_eof: AtomicBool,
}
pub struct Player {
    runtime: Arc<Runtime>,
    commands: Sender<Command>,
    errors: Receiver<String>,
    workers: Vec<JoinHandle<()>>,
    _output: Option<AudioOutput>,
    video: Receiver<VideoFrame>,
    pending: RefCell<Option<VideoFrame>>,
    anchor: Cell<(Instant, i64)>,
    has_audio: bool,
    audio_tail: Cell<Option<(Instant, i64)>>,
    dropped: Cell<u64>,
    drift: Cell<i64>,
    pub duration_us: Option<i64>,
    pub has_video: bool,
}
fn report(result: Result<()>, errors: Sender<String>, runtime: &Runtime) {
    if let Err(e) = result {
        let _ = errors.try_send(e.to_string());
        runtime.shared.stopped.store(true, Release);
    }
}
impl Player {
    pub fn open(path: &Path) -> Result<Self> {
        let demux = FfmpegDemuxer::open(path)?;
        let audio = demux
            .info()
            .streams
            .iter()
            .find(|s| s.kind == StreamKind::Audio)
            .cloned();
        let video = demux
            .info()
            .streams
            .iter()
            .find(|s| s.kind == StreamKind::Video)
            .cloned();
        if audio.is_none() && video.is_none() {
            return Err(MediaError::Invalid(
                "no playable audio or video stream".into(),
            ));
        }
        let duration_us = demux.info().duration_us;
        let runtime = Arc::new(Runtime {
            shared: Arc::new(PlaybackShared::default()),
            target_us: AtomicI64::new(i64::MIN),
            decoded_eof: AtomicBool::new(audio.is_none()),
            video_eof: AtomicBool::new(video.is_none()),
        });
        let (commands, controls) = bounded(8);
        let (audio_tx, audio_rx) = bounded(32);
        let (video_tx, video_rx) = bounded(32);
        let (frames_tx, frames_rx) = bounded(8);
        let (errors_tx, errors) = bounded(8);
        let audio_decoder = audio
            .as_ref()
            .map(|s| FfmpegAudioDecoder::new(demux.parameters(s.index)?))
            .transpose()?;
        let video_decoder = video
            .as_ref()
            .map(|s| FfmpegVideoDecoder::new(demux.parameters(s.index)?))
            .transpose()?;
        let audio_output = if audio.is_some() {
            Some(AudioOutput::open(runtime.shared.clone())?)
        } else {
            None
        };
        let mut workers = Vec::new();
        let mut output = None;
        if let (Some(stream), Some(decoder), Some((device, producer))) =
            (&audio, audio_decoder, audio_output)
        {
            let rt = runtime.clone();
            let errors = errors_tx.clone();
            let tb = stream.time_base;
            let rate = device.rate;
            let channels = device.channels;
            tracing::info!(rate, channels, "opened audio device");
            workers.push(thread::spawn(move || {
                report(
                    audio_loop(decoder, audio_rx, producer, rate, channels, tb, &rt),
                    errors,
                    &rt,
                )
            }));
            output = Some(device);
        }
        if let (Some(stream), Some(decoder)) = (&video, video_decoder) {
            let rt = runtime.clone();
            let errors = errors_tx.clone();
            let tb = stream.time_base;
            workers.push(thread::spawn(move || {
                report(
                    video_loop(decoder, video_rx, frames_tx, tb, &rt),
                    errors,
                    &rt,
                )
            }));
        }
        let audio_index = audio.as_ref().map(|s| s.index);
        let video_index = video.as_ref().map(|s| s.index);
        let rt = runtime.clone();
        workers.push(thread::spawn(move || {
            report(
                demux_loop(
                    demux,
                    audio_index,
                    video_index,
                    controls,
                    audio_tx,
                    video_tx,
                    &rt,
                ),
                errors_tx,
                &rt,
            )
        }));
        Ok(Self {
            runtime,
            commands,
            errors,
            workers,
            _output: output,
            video: frames_rx,
            pending: RefCell::new(None),
            anchor: Cell::new((Instant::now(), 0)),
            has_audio: audio.is_some(),
            audio_tail: Cell::new(None),
            has_video: video.is_some(),
            duration_us,
            dropped: Cell::new(0),
            drift: Cell::new(0),
        })
    }
    pub fn shared(&self) -> &Arc<PlaybackShared> {
        &self.runtime.shared
    }
    pub fn set_paused(&self, paused: bool) {
        let position = self.position_us();
        self.runtime.shared.position_us.store(position, Release);
        self.anchor.set((Instant::now(), position));
        self.runtime.shared.paused.store(paused, Release);
    }
    pub fn set_volume(&self, volume: f32) {
        if volume.is_finite() {
            self.runtime
                .shared
                .volume_bits
                .store(volume.clamp(0.0, 2.0).to_bits(), Release);
        }
    }
    pub fn seek(&self, target_us: i64) -> Result<()> {
        let target = target_us.max(0).min(self.duration_us.unwrap_or(i64::MAX));
        if self.commands.is_full() {
            return Err(MediaError::Backend("control queue full; retry seek".into()));
        }
        let generation = self.runtime.shared.generation.load(Acquire).wrapping_add(1);
        self.runtime.target_us.store(target, Release);
        self.runtime.decoded_eof.store(!self.has_audio, Release);
        self.runtime.video_eof.store(!self.has_video, Release);
        self.runtime.shared.generation.store(generation, Release);
        self.runtime.shared.position_us.store(target, Release);
        self.anchor.set((Instant::now(), target));
        self.audio_tail.set(None);
        self.pending.borrow_mut().take();
        self.commands
            .try_send(Command::Seek(target, generation))
            .map_err(|e| MediaError::Backend(e.to_string()))
    }
    pub fn position_us(&self) -> i64 {
        if self.has_audio {
            let position = self.runtime.shared.position_us.load(Acquire);
            if self.runtime.decoded_eof.load(Acquire)
                && self.runtime.shared.queued_samples.load(Acquire) == 0
            {
                let (instant, anchor) = self.audio_tail.get().unwrap_or_else(|| {
                    let anchor = (Instant::now(), position);
                    self.audio_tail.set(Some(anchor));
                    anchor
                });
                if !self.runtime.shared.paused.load(Acquire) {
                    return anchor + instant.elapsed().as_micros() as i64;
                }
            } else {
                self.audio_tail.set(None);
            }
            return position;
        }
        let (instant, position) = self.anchor.get();
        if self.runtime.shared.paused.load(Acquire) {
            position
        } else {
            position.saturating_add(instant.elapsed().as_micros() as i64)
        }
    }
    pub fn next_video_frame(&self) -> Option<VideoFrame> {
        let mut pending = self.pending.borrow_mut();
        let generation = self.runtime.shared.generation.load(Acquire);
        loop {
            if pending.is_none() {
                *pending = self.video.try_recv().ok();
            }
            let frame = pending.as_ref()?;
            if frame.generation != generation {
                pending.take();
                continue;
            }
            let drift = frame.pts_us - self.position_us();
            if drift > 10_000 {
                return None;
            }
            self.drift.set(drift);
            if drift < -80_000 && !self.video.is_empty() {
                self.dropped.set(self.dropped.get() + 1);
                pending.take();
                continue;
            }
            return pending.take();
        }
    }
    pub fn sync_metrics(&self) -> (i64, u64) {
        (self.drift.get(), self.dropped.get())
    }
    pub fn finished(&self) -> bool {
        self.runtime.decoded_eof.load(Acquire)
            && self.runtime.shared.queued_samples.load(Acquire) == 0
            && self.runtime.video_eof.load(Acquire)
            && self.video.is_empty()
            && self.pending.borrow().is_none()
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
fn command(command: Command, demux: &mut FfmpegDemuxer, generation: &mut u64) -> Result<bool> {
    match command {
        Command::Stop => Ok(false),
        Command::Seek(target, next) => {
            demux.seek(target, next)?;
            *generation = next;
            Ok(true)
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn demux_loop(
    mut demux: FfmpegDemuxer,
    audio: Option<usize>,
    video: Option<usize>,
    controls: Receiver<Command>,
    audio_tx: Sender<Message>,
    video_tx: Sender<Message>,
    runtime: &Runtime,
) -> Result<()> {
    let mut eof = false;
    let mut generation = 0;
    'demux: while !runtime.shared.stopped.load(Acquire) {
        if let Ok(c) = controls.try_recv() {
            if !command(c, &mut demux, &mut generation)? {
                break;
            }
            eof = false;
        }
        if eof {
            if let Ok(c) = controls.recv_timeout(Duration::from_millis(10)) {
                if !command(c, &mut demux, &mut generation)? {
                    break;
                }
                eof = false;
            }
            continue;
        }
        let mut outgoing = Vec::with_capacity(2);
        match demux.read()? {
            Some(p) => {
                if p.payload.size() > 16 * 1024 * 1024 {
                    return Err(MediaError::Invalid("packet exceeds 16 MiB limit".into()));
                }
                let sender = if Some(p.stream) == audio {
                    Some(&audio_tx)
                } else if Some(p.stream) == video {
                    Some(&video_tx)
                } else {
                    None
                };
                if let Some(sender) = sender {
                    outgoing.push((sender, Message::Packet(p)));
                }
            }
            None => {
                eof = true;
                if audio.is_some() {
                    outgoing.push((&audio_tx, Message::Eof(generation)));
                }
                if video.is_some() {
                    outgoing.push((&video_tx, Message::Eof(generation)));
                }
            }
        }
        for (sender, mut message) in outgoing {
            loop {
                if runtime.shared.stopped.load(Acquire) {
                    return Ok(());
                }
                if let Ok(c) = controls.try_recv() {
                    if !command(c, &mut demux, &mut generation)? {
                        return Ok(());
                    }
                    eof = false;
                    continue 'demux;
                }
                match sender.send_timeout(message, Duration::from_millis(10)) {
                    Ok(()) => break,
                    Err(crossbeam_channel::SendTimeoutError::Timeout(m)) => message = m,
                    Err(_) => return Ok(()),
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

fn video_loop(
    mut decoder: FfmpegVideoDecoder,
    input: Receiver<Message>,
    frames: Sender<VideoFrame>,
    tb: TimeBase,
    runtime: &Runtime,
) -> Result<()> {
    let mut generation = 0;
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
            cursor_us = runtime.target_us.load(Acquire);
        }
        let eof = matches!(message, Message::Eof(_));
        match message {
            Message::Packet(p) => decoder.send(&p.payload)?,
            Message::Eof(_) => decoder.drain()?,
        }
        while let Some(frame) = decoder.receive()? {
            let pts = frame
                .timestamp()
                .or(frame.pts())
                .and_then(|p| tb.to_micros(p))
                .unwrap_or(cursor_us);
            cursor_us = pts + 40_000;
            if pts < runtime.target_us.load(Acquire) {
                continue;
            }
            let mut owned = rlc_codec::video_frame(&frame, pts, generation)?;
            loop {
                if runtime.shared.stopped.load(Acquire)
                    || generation != runtime.shared.generation.load(Acquire)
                {
                    break;
                }
                match frames.send_timeout(owned, Duration::from_millis(10)) {
                    Ok(()) => break,
                    Err(crossbeam_channel::SendTimeoutError::Timeout(f)) => owned = f,
                    Err(_) => return Ok(()),
                }
            }
        }
        if eof && generation == runtime.shared.generation.load(Acquire) {
            runtime.video_eof.store(true, Release);
        }
    }
    Ok(())
}
