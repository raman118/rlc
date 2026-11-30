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
