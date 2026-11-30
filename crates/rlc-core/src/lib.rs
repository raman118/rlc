//! Shared, backend-independent media contracts.
#![forbid(unsafe_code)]

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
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
