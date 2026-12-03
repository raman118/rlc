//! Shared, backend-independent media contracts.
#![forbid(unsafe_code)]

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("corrupt media packet: {0}")]
    Corrupt(String),
    #[error("media backend: {0}")]
    Backend(String),
    #[error("invalid argument: {0}")]
    Invalid(String),
}
pub type Result<T> = std::result::Result<T, MediaError>;

/// Rational time base. Conversion uses wide intermediates and detects overflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeBase {
    pub numerator: i32,
    pub denominator: i32,
}
impl TimeBase {
    pub fn to_micros(self, ticks: i64) -> Option<i64> {
        if self.numerator <= 0 || self.denominator <= 0 {
            return None;
        }
        i64::try_from(
            i128::from(ticks) * i128::from(self.numerator) * 1_000_000
                / i128::from(self.denominator),
        )
        .ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamKind {
    Audio,
    Video,
    Subtitle,
    Other,
}

#[derive(Clone, Debug)]
pub struct StreamInfo {
    pub index: usize,
    pub kind: StreamKind,
    pub codec: String,
    pub time_base: TimeBase,
    pub duration_us: Option<i64>,
    pub start_us: Option<i64>,
    pub language: Option<String>,
}
#[derive(Clone, Debug)]
pub struct MediaInfo {
    pub container: String,
    pub duration_us: Option<i64>,
    pub streams: Vec<StreamInfo>,
}
/// Payload remains owned by its backend, preserving side data without a copy.
pub struct Packet<T> {
    pub stream: usize,
    pub pts: Option<i64>,
    pub dts: Option<i64>,
    pub time_base: TimeBase,
    pub generation: u64,
    pub payload: T,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_timestamps_and_invalid_bases() {
        let tb = TimeBase {
            numerator: 1,
            denominator: 90_000,
        };
        assert_eq!(tb.to_micros(-90_000), Some(-1_000_000));
        assert_eq!(
            TimeBase {
                numerator: 1,
                denominator: 0
            }
            .to_micros(1),
            None
        );
        assert_eq!(
            TimeBase {
                numerator: i32::MAX,
                denominator: 1
            }
            .to_micros(i64::MAX),
            None
        );
    }
}

/// Shared controls and callback observations. The callback only performs atomics.
pub struct PlaybackShared {
    pub generation: std::sync::atomic::AtomicU64,
    pub paused: std::sync::atomic::AtomicBool,
    pub stopped: std::sync::atomic::AtomicBool,
    pub volume_bits: std::sync::atomic::AtomicU32,
    pub speed_bits: std::sync::atomic::AtomicU32,
    pub position_us: std::sync::atomic::AtomicI64,
    pub latency_us: std::sync::atomic::AtomicI64,
    pub underruns: std::sync::atomic::AtomicU64,
    pub queued_samples: std::sync::atomic::AtomicUsize,
    pub device_error: std::sync::atomic::AtomicBool,
}
impl Default for PlaybackShared {
    fn default() -> Self {
        use std::sync::atomic::*;
        Self {
            generation: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            volume_bits: AtomicU32::new(1f32.to_bits()),
            speed_bits: AtomicU32::new(1f32.to_bits()),
            position_us: AtomicI64::new(0),
            latency_us: AtomicI64::new(0),
            underruns: AtomicU64::new(0),
            queued_samples: AtomicUsize::new(0),
            device_error: AtomicBool::new(false),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ColorMatrix {
    Bt601,
    Bt709,
    Bt2020,
}
#[derive(Clone, Debug)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub planes: [Vec<u8>; 3],
    pub strides: [usize; 3],
    pub pts_us: i64,
    pub generation: u64,
    pub full_range: bool,
    pub matrix: ColorMatrix,
    pub aspect: f64,
}

impl VideoFrame {
    /// Validate the public frame contract before any GPU allocation or upload.
    pub fn validate(&self, device_limit: u32) -> Result<()> {
        if self.width == 0
            || self.height == 0
            || self.width > device_limit.min(8192)
            || self.height > device_limit.min(8192)
            || u64::from(self.width) * u64::from(self.height) > 17_000_000
            || !self.aspect.is_finite()
            || self.aspect <= 0.0
            || self.aspect > 100.0
        {
            return Err(MediaError::Invalid(
                "invalid video dimensions or aspect".into(),
            ));
        }
        for i in 0..3 {
            let width = if i == 0 {
                self.width
            } else {
                self.width.div_ceil(2)
            } as usize;
            let height = if i == 0 {
                self.height
            } else {
                self.height.div_ceil(2)
            } as usize;
            let stride = self.strides[i];
            // The final row needs only visible bytes, not trailing padding.
            let required = stride
                .checked_mul(height - 1)
                .and_then(|n| n.checked_add(width));
            if stride < width
                || stride > u32::MAX as usize
                || required.is_none_or(|n| n > self.planes[i].len())
                || self.planes[i].len() > 64 * 1024 * 1024
            {
                return Err(MediaError::Invalid("invalid video plane layout".into()));
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod frame_tests {
    use super::*;
    #[test]
    fn reject_invalid_frame_before_gpu_allocation() {
        let mut frame = VideoFrame {
            width: 3,
            height: 3,
            planes: [vec![0; 11], vec![0; 4], vec![0; 4]],
            strides: [4, 2, 2],
            pts_us: 0,
            generation: 0,
            full_range: false,
            matrix: ColorMatrix::Bt709,
            aspect: 1.0,
        };
        assert!(frame.validate(8192).is_ok());
        assert!(frame.validate(2).is_err());
        frame.strides[0] = usize::MAX;
        assert!(frame.validate(8192).is_err());
        frame.strides[0] = 4;
        frame.planes[0].pop();
        assert!(frame.validate(8192).is_err());
        frame.width = 0;
        assert!(frame.validate(8192).is_err());
        frame.width = u32::MAX;
        assert!(frame.validate(8192).is_err());
        frame.width = 3;
        frame.aspect = f64::NAN;
        assert!(frame.validate(8192).is_err());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerState {
    Playing,
    Paused,
    Draining,
    Ended,
    Error,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presentation {
    Wait,
    Present,
    Drop,
}
pub fn presentation(drift_us: i64, newer_available: bool) -> Presentation {
    if drift_us > 10_000 {
        Presentation::Wait
    } else if drift_us < -80_000 && newer_available {
        Presentation::Drop
    } else {
        Presentation::Present
    }
}
#[cfg(test)]
mod scheduling_tests {
    use super::*;
    #[test]
    fn early_hold_late_drop_and_last_frame() {
        assert_eq!(presentation(20_000, true), Presentation::Wait);
        assert_eq!(presentation(-100_000, true), Presentation::Drop);
        assert_eq!(presentation(-100_000, false), Presentation::Present);
        assert_eq!(presentation(0, true), Presentation::Present);
    }
}

/// Signed media time anchored to a monotonic instant, usable with synthetic time.
#[derive(Clone, Copy, Debug)]
pub struct MediaClock {
    anchor: std::time::Instant,
    position: i64,
    paused: bool,
    speed: f32,
}
impl MediaClock {
    pub fn at(anchor: std::time::Instant, position: i64, paused: bool) -> Self {
        Self::with_speed(anchor, position, paused, 1.0)
    }

    pub fn with_speed(anchor: std::time::Instant, position: i64, paused: bool, speed: f32) -> Self {
        Self {
            anchor,
            position,
            paused,
            speed,
        }
    }
    pub fn position_us(self, now: std::time::Instant) -> i64 {
        if self.paused {
            return self.position;
        }
        let elapsed = now
            .saturating_duration_since(self.anchor)
            .as_micros()
            .min(i64::MAX as u128) as i64;
        self.position
            .saturating_add((elapsed as f64 * f64::from(self.speed)) as i64)
    }
}
#[cfg(test)]
mod clock_tests {
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    fn monotonic_anchor_pause_and_seek() {
        let now = Instant::now();
        assert_eq!(
            MediaClock::at(now, -500_000, false).position_us(now + Duration::from_secs(1)),
            500_000
        );
        assert_eq!(
            MediaClock::at(now, 42, true).position_us(now + Duration::from_secs(99)),
            42
        );
        assert_eq!(
            MediaClock::at(now, 2_000_000, false).position_us(now + Duration::from_millis(20)),
            2_020_000
        );
    }

    #[test]
    fn clock_speed_scales_elapsed_time_without_moving_anchor() {
        let now = Instant::now();
        for (speed, position) in [(0.5, 500_010), (1.0, 1_000_010), (2.0, 2_000_010)] {
            let clock = MediaClock::with_speed(now, 10, false, speed);
            assert_eq!(clock.position_us(now), 10);
            assert_eq!(clock.position_us(now + Duration::from_secs(1)), position);
            let paused = MediaClock::with_speed(now, 10, true, speed);
            assert_eq!(paused.position_us(now + Duration::from_secs(1)), 10);
        }
    }
}
