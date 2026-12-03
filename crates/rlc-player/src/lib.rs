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
        atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering::*},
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
    decoded_eof: AtomicU64,
    video_eof: AtomicU64,
    selected_audio: AtomicUsize,
}
#[derive(Clone, Copy)]
struct AudioObservation {
    observed: Instant,
    source: i64,
    position: i64,
}
impl AudioObservation {
    fn at(position: i64) -> Self {
        Self {
            observed: Instant::now(),
            source: position,
            position,
        }
    }
}
impl Runtime {
    fn audio_done(&self) -> bool {
        self.decoded_eof.load(Acquire) == self.shared.generation.load(Acquire)
    }
    fn video_done(&self) -> bool {
        self.video_eof.load(Acquire) == self.shared.generation.load(Acquire)
    }
}
/// Owner-thread playback pipeline with bounded workers and device output.
///
/// Poll [`Self::check_error`] and [`Self::next_video_frame`] while driving the
/// presentation loop. Audio-bearing input needs an available output device.
/// Dropping the player cancels and joins workers. This type is not `Sync`;
/// internal shared observations do not make its controls thread-shared.
pub struct Player {
    runtime: Arc<Runtime>,
    commands: Sender<Command>,
    errors: Receiver<String>,
    workers: Vec<JoinHandle<()>>,
    output: RefCell<Option<AudioOutput>>,
    video: Receiver<VideoFrame>,
    pending: RefCell<Option<VideoFrame>>,
    anchor: Cell<rlc_core::MediaClock>,
    has_audio: bool,
    audio_tail: Cell<Option<(Instant, i64)>>,
    dropped: Cell<u64>,
    drift: Cell<i64>,
    pub duration_us: Option<i64>,
    pub has_video: bool,
    pub streams: Vec<rlc_core::StreamInfo>,
    audio_observed: Cell<AudioObservation>,
    end_observed: Cell<Option<Instant>>,
    last_clock: Cell<i64>,
    displayed_generation: Cell<Option<u64>>,
}
fn supervise(work: impl FnOnce() -> Result<()>, errors: Sender<String>, runtime: &Runtime) {
    // Convert Rust unwinds to a persistent player failure; this cannot catch a
    // native abort, segfault or an allocation abort. No worker is reused afterward.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(MediaError::Backend("playback worker panicked".into())));
    if let Err(e) = result {
        let _ = errors.try_send(e.to_string());
        runtime.shared.stopped.store(true, Release);
    }
}
impl Player {
    /// Open a regular local media file and start its pipeline.
    pub fn open(path: &Path) -> Result<Self> {
        let shared = Arc::new(PlaybackShared::default());
        let cancellation = shared.clone();
        let demux =
            FfmpegDemuxer::open_with_interrupt(path, move || cancellation.stopped.load(Acquire))?;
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
        let streams = demux.info().streams.clone();
        let duration_us = demux.info().duration_us;
        let runtime = Arc::new(Runtime {
            shared,
            target_us: AtomicI64::new(i64::MIN),
            decoded_eof: AtomicU64::new(if audio.is_none() { 0 } else { u64::MAX }),
            video_eof: AtomicU64::new(if video.is_none() { 0 } else { u64::MAX }),
            selected_audio: AtomicUsize::new(audio.as_ref().map_or(usize::MAX, |s| s.index)),
        });
        let (commands, controls) = bounded(8);
        let (audio_tx, audio_rx) = bounded(8);
        let (video_tx, video_rx) = bounded(8);
        let (frames_tx, frames_rx) = bounded(3);
        let (errors_tx, errors) = bounded(8);
        let audio_decoder = audio
            .as_ref()
            .map(|s| FfmpegAudioDecoder::new(demux.parameters(s.index)?))
            .transpose()?;
        let video_decoder = video
            .as_ref()
            .map(|s| FfmpegVideoDecoder::new(demux.parameters(s.index)?))
            .transpose()?;
        let audio_parameters: std::collections::BTreeMap<_, _> = streams
            .iter()
            .filter(|s| s.kind == StreamKind::Audio)
            .map(|s| Ok((s.index, demux.parameters(s.index)?)))
            .collect::<Result<_>>()?;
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
                supervise(
                    || {
                        audio_loop(
                            decoder,
                            audio_rx,
                            producer,
                            rate,
                            channels,
                            tb,
                            audio_parameters,
                            &rt,
                        )
                    },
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
                supervise(
                    || video_loop(decoder, video_rx, frames_tx, tb, &rt),
                    errors,
                    &rt,
                )
            }));
        }
        let audio_index = audio.as_ref().map(|s| s.index);
        let video_index = video.as_ref().map(|s| s.index);
        let rt = runtime.clone();
        workers.push(thread::spawn(move || {
            supervise(
                || {
                    demux_loop(
                        demux,
                        audio_index,
                        video_index,
                        controls,
                        audio_tx,
                        video_tx,
                        &rt,
                    )
                },
                errors_tx,
                &rt,
            )
        }));
        Ok(Self {
            runtime,
            commands,
            errors,
            workers,
            output: RefCell::new(output),
            video: frames_rx,
            pending: RefCell::new(None),
            anchor: Cell::new(rlc_core::MediaClock::at(Instant::now(), 0, false)),
            has_audio: audio.is_some(),
            audio_tail: Cell::new(None),
            has_video: video.is_some(),
            duration_us,
            dropped: Cell::new(0),
            drift: Cell::new(0),
            streams,
            audio_observed: Cell::new(AudioObservation::at(0)),
            end_observed: Cell::new(None),
            last_clock: Cell::new(0),
            displayed_generation: Cell::new(None),
        })
    }
    /// Borrow callback/control observations; prefer control methods for changes.
    pub fn shared(&self) -> &Arc<PlaybackShared> {
        &self.runtime.shared
    }
    /// Freeze or resume playback and rebase its media clock.
    pub fn set_paused(&self, paused: bool) {
        if paused == self.runtime.shared.paused.load(Acquire) {
            return;
        }
        let position = self.position_us();
        self.audio_observed.set(AudioObservation::at(position));
        self.audio_tail.set(Some((Instant::now(), position)));
        self.runtime.shared.position_us.store(position, Release);
        self.anchor.set(rlc_core::MediaClock::with_speed(
            Instant::now(),
            position,
            paused,
            self.speed(),
        ));
        self.runtime.shared.paused.store(paused, Release);
    }
    /// Set gain clamped to 0–2; non-finite values are ignored.
    pub fn set_volume(&self, volume: f32) {
        if volume.is_finite() {
            self.runtime
                .shared
                .volume_bits
                .store(volume.clamp(0.0, 2.0).to_bits(), Release);
        }
    }
    /// Adjust playback speed from 0.5× to 2×, ignoring non-finite values.
    /// This keeps the media timeline and seek generation. Audio pitch follows speed.
    pub fn set_speed(&self, speed: f32) {
        if !speed.is_finite() {
            return;
        }
        let speed = speed.clamp(0.5, 2.0);
        if speed == self.speed() {
            return;
        }
        let position = self.position_us();
        let now = Instant::now();
        let paused = self.runtime.shared.paused.load(Acquire);
        let observation = self.audio_observed.get();
        self.audio_observed.set(AudioObservation {
            observed: now,
            source: observation.source,
            position,
        });
        self.anchor.set(rlc_core::MediaClock::with_speed(
            now, position, paused, speed,
        ));
        self.runtime
            .shared
            .speed_bits
            .store(speed.to_bits(), Release);
    }
    pub fn speed(&self) -> f32 {
        f32::from_bits(self.runtime.shared.speed_bits.load(Acquire))
    }
    /// Request a generation-changing seek in microseconds, clamped to duration.
    ///
    /// A full control queue returns an error; callers may retry. An audio-device
    /// reset failure stops playback and must be surfaced to the user.
    pub fn seek(&self, target_us: i64) -> Result<()> {
        self.check_error()?;
        let target = target_us.max(0).min(self.duration_us.unwrap_or(i64::MAX));
        if self.commands.is_full() {
            return Err(MediaError::Backend("control queue full; retry seek".into()));
        }
        let generation = self.runtime.shared.generation.load(Acquire).wrapping_add(1);
        self.runtime.target_us.store(target, Release);
        self.runtime
            .decoded_eof
            .store(if self.has_audio { u64::MAX } else { generation }, Release);
        self.runtime
            .video_eof
            .store(if self.has_video { u64::MAX } else { generation }, Release);
        self.runtime.shared.generation.store(generation, Release);
        self.runtime.shared.position_us.store(target, Release);
        self.anchor.set(rlc_core::MediaClock::with_speed(
            Instant::now(),
            target,
            self.runtime.shared.paused.load(Acquire),
            self.speed(),
        ));
        self.audio_tail.set(None);
        self.audio_observed.set(AudioObservation::at(target));
        self.last_clock.set(target);
        self.end_observed.set(None);
        self.pending.borrow_mut().take();
        self.displayed_generation.set(None);
        if let Some(output) = self.output.borrow_mut().as_mut() {
            if let Err(error) = output.reset(self.runtime.shared.clone()) {
                self.runtime.shared.stopped.store(true, Release);
                self.runtime.shared.device_error.store(true, Release);
                return Err(error);
            }
        }
        self.commands
            .try_send(Command::Seek(target, generation))
            .map_err(|e| {
                // The timeline has already advanced. A disconnected demux worker
                // cannot apply this seek, so fail playback persistently.
                self.runtime.shared.stopped.store(true, Release);
                MediaError::Backend(e.to_string())
            })
    }
    /// Select an audio stream by metadata index and reset the current timeline.
    pub fn select_audio(&self, index: usize) -> Result<()> {
        if !self
            .streams
            .iter()
            .any(|s| s.index == index && s.kind == StreamKind::Audio)
        {
            return Err(MediaError::Invalid("not an audio stream".into()));
        }
        let previous = self.runtime.selected_audio.load(Acquire);
        self.runtime.selected_audio.store(index, Release);
        if let Err(e) = self.seek(self.position_us()) {
            self.runtime.selected_audio.store(previous, Release);
            return Err(e);
        }
        Ok(())
    }
    /// Return the selected stream index, or `None` for video-only input.
    pub fn selected_audio(&self) -> Option<usize> {
        let index = self.runtime.selected_audio.load(Acquire);
        (index != usize::MAX).then_some(index)
    }
    /// Observe signed media position in microseconds, frozen while paused.
    pub fn position_us(&self) -> i64 {
        if self.runtime.shared.paused.load(Acquire) {
            return self.anchor.get().position_us(Instant::now());
        }
        let position = if self.has_audio {
            let position = self.runtime.shared.position_us.load(Acquire);
            let mut observation = self.audio_observed.get();
            if position != observation.source {
                observation = AudioObservation::at(position);
                self.audio_observed.set(observation);
            }
            let drained = self.runtime.shared.queued_samples.load(Acquire) == 0;
            // Continue the presentation timeline during audio gaps / after a shorter
            // audio track. Returning audio observations re-anchor without clock reversal.
            let elapsed = observation.observed.elapsed().as_micros();
            if !drained || self.runtime.audio_done() || (self.has_video && elapsed > 150_000) {
                observation
                    .position
                    .saturating_add((elapsed as f64 * f64::from(self.speed())) as i64)
            } else {
                observation.position
            }
        } else {
            self.anchor.get().position_us(Instant::now())
        };
        let position = position
            .max(self.last_clock.get())
            .min(self.duration_us.unwrap_or(i64::MAX));
        self.last_clock.set(position);
        position
    }
    /// Return a due frame, discarding stale generations and eligible late frames.
    ///
    /// This is presentation polling, not an iterator over every decoded frame.
    pub fn next_video_frame(&self) -> Option<VideoFrame> {
        let mut pending = self.pending.borrow_mut();
        let generation = self.runtime.shared.generation.load(Acquire);
        let paused = self.runtime.shared.paused.load(Acquire);
        if paused && self.displayed_generation.get() == Some(generation) {
            return None;
        }
        loop {
            if pending.is_none() {
                *pending = self.video.try_recv().ok();
            }
            let frame = pending.as_ref()?;
            if frame.generation != generation {
                pending.take();
                continue;
            }
            let drift = frame.pts_us.saturating_sub(self.position_us());
            let wall_drift = (drift as f64 / f64::from(self.speed())) as i64;
            let decision = rlc_core::presentation(wall_drift, !self.video.is_empty());
            if !paused && decision == rlc_core::Presentation::Wait {
                return None;
            }
            self.drift.set(drift);
            if decision == rlc_core::Presentation::Drop {
                self.dropped.set(self.dropped.get() + 1);
                pending.take();
                continue;
            }
            self.displayed_generation.set(Some(generation));
            return pending.take();
        }
    }
    /// Return scheduling drift in microseconds and the late-frame drop count.
    /// These are not physical display/audio loopback measurements.
    pub fn sync_metrics(&self) -> (i64, u64) {
        (self.drift.get(), self.dropped.get())
    }
    /// Whether current-generation queues and the estimated audio tail drained.
    pub fn finished(&self) -> bool {
        let drained = self.runtime.audio_done()
            && self.runtime.shared.queued_samples.load(Acquire) == 0
            && self.runtime.video_done()
            && self.video.is_empty()
            && self.pending.borrow().is_none();
        if !drained {
            self.end_observed.set(None);
            return false;
        }
        let since = self.end_observed.get().unwrap_or_else(|| {
            let now = Instant::now();
            self.end_observed.set(Some(now));
            now
        });
        let tail = if self.has_audio {
            self.runtime.shared.latency_us.load(Acquire).max(0) as u64 + 50_000
        } else {
            0
        };
        since.elapsed() >= Duration::from_micros(tail)
    }
    /// Observe the current playing/paused/draining/ended/error state.
    pub fn state(&self) -> rlc_core::PlayerState {
        if self.runtime.shared.stopped.load(Acquire)
            || self.runtime.shared.device_error.load(Acquire)
        {
            rlc_core::PlayerState::Error
        } else if self.finished() {
            rlc_core::PlayerState::Ended
        } else if self.runtime.shared.paused.load(Acquire) {
            rlc_core::PlayerState::Paused
        } else if self.runtime.audio_done() && self.runtime.video_done() {
            rlc_core::PlayerState::Draining
        } else {
            rlc_core::PlayerState::Playing
        }
    }
    /// Surface a queued worker error or persistent stopped/device failure.
    pub fn check_error(&self) -> Result<()> {
        if let Ok(e) = self.errors.try_recv() {
            return Err(MediaError::Backend(e));
        }
        if self.runtime.shared.stopped.load(Acquire) {
            return Err(MediaError::Backend(
                "playback worker stopped after failure".into(),
            ));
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
            if worker.join().is_err() {
                tracing::error!("playback worker panicked outside supervision");
            }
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
        let packet = match demux.read() {
            Ok(p) => p,
            Err(MediaError::Corrupt(e)) => {
                tracing::warn!(%e, "skipping corrupt packet");
                continue;
            }
            Err(e) => return Err(e),
        };
        match packet {
            Some(p) => {
                if p.payload.size() > 4 * 1024 * 1024 {
                    return Err(MediaError::Invalid("packet exceeds 4 MiB limit".into()));
                }
                let sender = if p.stream == runtime.selected_audio.load(Acquire) {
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
    mut tb: TimeBase,
    parameters: std::collections::BTreeMap<usize, ffmpeg_next::codec::Parameters>,
    runtime: &Runtime,
) -> Result<()> {
    let mut stream_index = usize::MAX;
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
            Message::Packet(packet) => {
                if stream_index != packet.stream {
                    let params = parameters
                        .get(&packet.stream)
                        .ok_or_else(|| MediaError::Invalid("unknown audio stream".into()))?;
                    decoder = FfmpegAudioDecoder::new(params.clone())?;
                    stream_index = packet.stream;
                    resampler.reset();
                }
                tb = packet.time_base;
                match decoder.send(&packet.payload) {
                    Ok(()) => {}
                    Err(MediaError::Corrupt(e)) => {
                        tracing::warn!(%e, "audio packet skipped");
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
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
                runtime.decoded_eof.store(generation, Release);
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
    let channels = usize::from(channels);
    for (index, frame) in samples.chunks_exact(channels).enumerate() {
        let position = start.saturating_add(index as i64 * 1_000_000 / i64::from(rate));
        if position < runtime.target_us.load(Acquire) {
            continue;
        }
        loop {
            if runtime.shared.stopped.load(Acquire)
                || runtime.shared.generation.load(Acquire) != generation
            {
                return;
            }
            if let Ok(chunk) = producer.write_chunk_uninit(channels) {
                runtime.shared.queued_samples.fetch_add(channels, AcqRel);
                chunk.fill_from_iter(frame.iter().map(|&value| Sample {
                    value,
                    generation,
                    position_us: position,
                }));
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    *cursor_us =
        start.saturating_add((samples.len() / channels) as i64 * 1_000_000 / i64::from(rate));
}

fn video_loop(
    mut decoder: FfmpegVideoDecoder,
    input: Receiver<Message>,
    frames: Sender<VideoFrame>,
    tb: TimeBase,
    runtime: &Runtime,
) -> Result<()> {
    let mut generation = 0;
    let mut cursor_us = Some(0);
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
            cursor_us = Some(runtime.target_us.load(Acquire));
        }
        let eof = matches!(message, Message::Eof(_));
        match message {
            Message::Packet(p) => match decoder.send(&p.payload) {
                Ok(()) => {}
                Err(MediaError::Corrupt(e)) => {
                    tracing::warn!(%e, "video packet skipped");
                    continue;
                }
                Err(e) => return Err(e),
            },
            Message::Eof(_) => decoder.drain()?,
        }
        while let Some(frame) = decoder.receive()? {
            let pts = frame
                .timestamp()
                .or(frame.pts())
                .and_then(|p| tb.to_micros(p))
                .or(cursor_us)
                .ok_or_else(|| {
                    MediaError::Invalid(
                        "video timestamps, duration and frame rate are unavailable".into(),
                    )
                })?;
            cursor_us = tb
                .to_micros(frame.duration())
                .filter(|duration| *duration > 0)
                .or_else(|| decoder.frame_duration_us())
                .map(|duration| pts.saturating_add(duration));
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
            runtime.video_eof.store(generation, Release);
        }
    }
    Ok(())
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    #[test]
    fn disconnected_seek_stops_instead_of_playing_from_wrong_timeline() {
        let runtime = Arc::new(Runtime {
            shared: Arc::new(PlaybackShared::default()),
            target_us: AtomicI64::new(0),
            decoded_eof: AtomicU64::new(0),
            video_eof: AtomicU64::new(0),
            selected_audio: AtomicUsize::new(usize::MAX),
        });
        let (commands, receiver) = bounded(1);
        drop(receiver);
        let (_, errors) = bounded(1);
        let (_, video) = bounded(1);
        let now = Instant::now();
        let player = Player {
            runtime: runtime.clone(),
            commands,
            errors,
            workers: Vec::new(),
            output: RefCell::new(None),
            video,
            pending: RefCell::new(None),
            anchor: Cell::new(rlc_core::MediaClock::at(now, 0, false)),
            has_audio: false,
            audio_tail: Cell::new(None),
            dropped: Cell::new(0),
            drift: Cell::new(0),
            duration_us: None,
            has_video: false,
            streams: Vec::new(),
            audio_observed: Cell::new(AudioObservation::at(0)),
            end_observed: Cell::new(None),
            last_clock: Cell::new(0),
            displayed_generation: Cell::new(None),
        };
        assert!(player.seek(100).is_err());
        assert!(runtime.shared.stopped.load(Acquire));
        assert!(player.check_error().is_err());
    }
    #[test]
    fn panic_stops_all_workers_and_reports_error() {
        let runtime = Runtime {
            shared: Arc::new(PlaybackShared::default()),
            target_us: AtomicI64::new(0),
            decoded_eof: AtomicU64::new(u64::MAX),
            video_eof: AtomicU64::new(u64::MAX),
            selected_audio: AtomicUsize::new(0),
        };
        let (sender, errors) = bounded(1);
        supervise(|| panic!("injected worker failure"), sender, &runtime);
        assert!(runtime.shared.stopped.load(Acquire));
        assert!(errors.try_recv().unwrap().contains("worker panicked"));
    }
    #[test]
    fn extreme_audio_pts_saturate_instead_of_wrapping() {
        let runtime = Runtime {
            shared: Arc::new(PlaybackShared::default()),
            target_us: AtomicI64::new(0),
            decoded_eof: AtomicU64::new(u64::MAX),
            video_eof: AtomicU64::new(u64::MAX),
            selected_audio: AtomicUsize::new(0),
        };
        let (mut producer, mut consumer) = rtrb::RingBuffer::new(4);
        let mut cursor = i64::MAX;
        enqueue(&mut producer, &[0.0; 4], &mut cursor, 48000, 2, 0, &runtime);
        assert_eq!(cursor, i64::MAX);
        for _ in 0..4 {
            assert_eq!(consumer.pop().unwrap().position_us, i64::MAX);
        }
    }
}
