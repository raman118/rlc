//! Timed text loading with bounded memory and libass rendering.
#![deny(unsafe_code)]
#[allow(unsafe_code)]
mod render;
pub use render::{AssRenderer, Bitmap, RenderUpdate};
use rlc_core::{MediaError, Result, StreamKind};
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::{
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering::Acquire},
        Arc,
    },
};
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
}
#[derive(Clone)]
pub struct AssEvent {
    pub start_ms: i64,
    pub duration_ms: i64,
    pub data: Vec<u8>,
}
pub enum SubtitleSource {
    Document(Vec<u8>),
    Chunks {
        header: Vec<u8>,
        events: Vec<AssEvent>,
        fonts: Vec<(String, Vec<u8>)>,
    },
}
impl SubtitleSource {
    /// Validate public callers as well as file loaders before crossing FFI.
    fn validate(&self) -> Result<()> {
        let mut total = 0usize;
        let mut add = |bytes: usize| -> Result<()> {
            total = total
                .checked_add(bytes)
                .ok_or_else(|| invalid("subtitle size overflow"))?;
            if total > MAX_BYTES {
                return Err(invalid("subtitle source exceeds 16 MiB"));
            }
            Ok(())
        };
        match self {
            Self::Document(data) => add(data.len()),
            Self::Chunks {
                header,
                events,
                fonts,
            } => {
                add(header.len())?;
                if events.len() > 50_000 || fonts.len() > 128 {
                    return Err(invalid("too many subtitle events/fonts"));
                }
                for event in events {
                    if event.duration_ms <= 0
                        || event.start_ms.checked_add(event.duration_ms).is_none()
                    {
                        return Err(invalid("invalid ASS event duration"));
                    }
                    add(event.data.len())?;
                }
                for (name, data) in fonts {
                    add(name.len())?;
                    add(data.len())?;
                }
                Ok(())
            }
        }
    }
}

fn invalid(message: impl Into<String>) -> MediaError {
    MediaError::Invalid(message.into())
}
fn timestamp(text: &str) -> Result<i64> {
    let normalized = text.replace(',', ".");
    let parts: Vec<_> = normalized.split([':', '.']).collect();
    if parts.len() != 4 || parts[3].len() != 3 {
        return Err(invalid("expected HH:MM:SS,mmm timestamp"));
    }
    let values: Vec<i64> = parts
        .iter()
        .map(|p| {
            p.parse::<i64>()
                .map_err(|_| invalid("invalid subtitle timestamp"))
        })
        .collect::<Result<_>>()?;
    if values.iter().any(|v| *v < 0) || values[1] >= 60 || values[2] >= 60 || values[3] >= 1000 {
        return Err(invalid("subtitle timestamp out of range"));
    }
    values[0]
        .checked_mul(3_600_000_000)
        .and_then(|h| {
            h.checked_add(values[1] * 60_000_000 + values[2] * 1_000_000 + values[3] * 1000)
        })
        .ok_or_else(|| invalid("subtitle timestamp overflow"))
}
pub fn parse_srt(input: &str) -> Result<Vec<Cue>> {
    if input.len() > MAX_BYTES {
        return Err(invalid("SRT exceeds 16 MiB"));
    }
    let normalized = input
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();
    for block in normalized.split("\n\n").filter(|b| !b.trim().is_empty()) {
        let mut lines = block.trim().lines();
        let first = lines.next().ok_or_else(|| invalid("empty cue"))?;
        let timing = if first.contains("-->") {
            first
        } else {
            lines.next().ok_or_else(|| invalid("missing cue timing"))?
        };
        let (start, end) = timing
            .split_once("-->")
            .ok_or_else(|| invalid("missing cue arrow"))?;
        let start_us = timestamp(start.trim())?;
        let end_us = timestamp(
            end.split_whitespace()
                .next()
                .ok_or_else(|| invalid("missing cue end"))?,
        )?;
        let text = lines.collect::<Vec<_>>().join("\n");
        if end_us <= start_us || text.trim().is_empty() {
            return Err(invalid("empty or reversed subtitle cue"));
        }
        cues.push(Cue {
            start_us,
            end_us,
            text,
        });
        if cues.len() > 50_000 {
            return Err(invalid("too many subtitle cues"));
        }
    }
    cues.sort_by_key(|c| c.start_us);
    Ok(cues)
}
fn ass_time(us: i64) -> String {
    let cs = us / 10_000;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}
fn escape(text: &str) -> String {
    let mut text = text
        .replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}");
    for (html, ass) in [
        ("<i>", "{\\i1}"),
        ("</i>", "{\\i0}"),
        ("<b>", "{\\b1}"),
        ("</b>", "{\\b0}"),
        ("<u>", "{\\u1}"),
        ("</u>", "{\\u0}"),
    ] {
        text = text.replace(html, ass);
    }
    text.replace('\n', "\\N")
}
const HEADER: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 1280\nPlayResY: 720\nWrapStyle: 0\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,DejaVu Sans,34,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,1,2,35,35,42,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
pub fn srt_document(cues: &[Cue]) -> Vec<u8> {
    let mut text = HEADER.to_owned();
    for cue in cues {
        text.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
            ass_time(cue.start_us),
            ass_time(cue.end_us),
            escape(&cue.text)
        ));
    }
    text.into_bytes()
}
pub fn load_external(path: &Path) -> Result<SubtitleSource> {
    if !std::fs::metadata(path)
        .map_err(|e| invalid(e.to_string()))?
        .is_file()
    {
        return Err(invalid("subtitles must be a regular file"));
    }
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| invalid(e.to_string()))?
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|e| invalid(e.to_string()))?;
    if data.len() > MAX_BYTES {
        return Err(invalid("subtitle file exceeds 16 MiB"));
    }
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("srt"))
    {
        let text = std::str::from_utf8(&data).map_err(|_| invalid("SRT must be UTF-8"))?;
        Ok(SubtitleSource::Document(srt_document(&parse_srt(text)?)))
    } else if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("ass") || s.eq_ignore_ascii_case("ssa"))
    {
        Ok(SubtitleSource::Document(data))
    } else {
        Err(invalid("supported subtitle extensions: .srt, .ass, .ssa"))
    }
}
pub fn load_embedded(
    path: &Path,
    index: usize,
    token: &Arc<AtomicU64>,
    expected: u64,
) -> Result<SubtitleSource> {
    let cancellation = token.clone();
    let mut demux =
        FfmpegDemuxer::open_with_interrupt(path, move || cancellation.load(Acquire) != expected)?;
    let stream = demux
        .info()
        .streams
        .iter()
        .find(|s| s.index == index && s.kind == StreamKind::Subtitle)
        .cloned()
        .ok_or_else(|| invalid("unknown subtitle stream"))?;
    let is_ass = matches!(stream.codec.as_str(), "ass" | "ssa");
    if !is_ass && !matches!(stream.codec.as_str(), "subrip" | "srt" | "text") {
        return Err(invalid(format!(
            "unsupported subtitle codec: {}",
            stream.codec
        )));
    }
    let context = ffmpeg_next::codec::context::Context::from_parameters(demux.parameters(index)?)
        .map_err(|e| invalid(e.to_string()))?;
    let header = context.extradata().unwrap_or_default().to_vec();
    let mut total = header.len();
    let mut events = Vec::new();
    let mut cues = Vec::new();
    let mut fonts = Vec::new();
    for info in &demux.info().streams {
        if info.kind != StreamKind::Other {
            continue;
        }
        let params = demux.parameters(info.index)?;
        if params.medium() != ffmpeg_next::media::Type::Attachment {
            continue;
        }
        let ctx = ffmpeg_next::codec::context::Context::from_parameters(params)
            .map_err(|e| invalid(e.to_string()))?;
        if let Some(data) = ctx.extradata() {
            total += data.len();
            if total > MAX_BYTES {
                return Err(invalid("subtitle/font data exceeds 16 MiB"));
            }
            fonts.push((format!("font-{}.ttf", info.index), data.to_vec()));
        }
    }
    while let Some(packet) = demux.read()? {
        if token.load(Acquire) != expected {
            return Err(invalid("subtitle loading cancelled"));
        }
        if packet.stream != index {
            continue;
        }
        let Some(start_us) = packet.pts.and_then(|p| packet.time_base.to_micros(p)) else {
            continue;
        };
        let duration = packet
            .time_base
            .to_micros(packet.payload.duration())
            .filter(|d| *d > 0)
            .unwrap_or(2_000_000);
        let data = packet.payload.data().unwrap_or_default();
        total += data.len();
        if total > MAX_BYTES || events.len() + cues.len() >= 50_000 {
            return Err(invalid("subtitle data limit exceeded"));
        }
        if is_ass {
            events.push(AssEvent {
                start_ms: start_us / 1000,
                duration_ms: duration / 1000,
                data: data.to_vec(),
            });
        } else {
            cues.push(Cue {
                start_us,
                end_us: start_us.saturating_add(duration),
                text: String::from_utf8_lossy(data).into_owned(),
            });
        }
    }
    if is_ass {
        Ok(SubtitleSource::Chunks {
            header,
            events,
            fonts,
        })
    } else {
        Ok(SubtitleSource::Document(srt_document(&cues)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ffi_source_rejects_overflowing_event_time_and_oversize_document() {
        let source = SubtitleSource::Chunks {
            header: vec![],
            fonts: vec![],
            events: vec![AssEvent {
                start_ms: i64::MAX,
                duration_ms: 2,
                data: vec![],
            }],
        };
        assert!(source.validate().is_err());
        assert!(SubtitleSource::Document(vec![0; MAX_BYTES + 1])
            .validate()
            .is_err());
        #[cfg(unix)]
        assert!(load_external(std::path::Path::new("/dev/zero")).is_err());
    }
    #[test]
    fn srt_bom_crlf_overlaps_and_malformed_timing() {
        let cues = parse_srt("\u{feff}1\r\n00:00:01,000 --> 00:00:03,250\r\nHello\r\n<i>world</i>\r\n\r\n2\r\n00:00:02,000 --> 00:00:04,000\r\nOverlap\r\n").unwrap();
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].end_us, 3_250_000);
        assert!(cues[0].text.contains('\n'));
        assert!(parse_srt("1\n00:61:00,000 --> 00:62:00,000\nBad").is_err());
        assert!(parse_srt("1\n00:00:02,000 --> 00:00:01,000\nBad").is_err());
    }
    #[test]
    fn rendered_cues_obey_seek_time_and_clear_outside_interval() {
        let source = SubtitleSource::Document(srt_document(&[Cue {
            start_us: 1_000_000,
            end_us: 2_000_000,
            text: "Hello subtitle".into(),
        }]));
        let mut renderer = AssRenderer::new(source).unwrap();
        assert!(matches!(
            renderer.render(0, 640, 360).unwrap(),
            RenderUpdate::Clear | RenderUpdate::Unchanged
        ));
        match renderer.render(1_500_000, 640, 360).unwrap() {
            RenderUpdate::Bitmap(bitmap) => assert!(bitmap.rgba.iter().any(|v| *v > 0)),
            _ => panic!("cue not rendered"),
        }
        assert!(matches!(
            renderer.render(2_500_000, 640, 360).unwrap(),
            RenderUpdate::Clear
        ));
        assert!(matches!(
            renderer.render(1_200_000, 640, 360).unwrap(),
            RenderUpdate::Bitmap(_)
        ));
    }
}
