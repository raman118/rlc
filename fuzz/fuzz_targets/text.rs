#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(cues) = rlc_subs::parse_srt(text) {
            assert!(cues.len() <= 50_000);
            assert!(cues.windows(2).all(|p| p[0].start_us <= p[1].start_us));
            assert!(cues.iter().all(|c| c.end_us > c.start_us));
            let _ = rlc_subs::srt_document(&cues);
        }
    }
    if data.len() >= 16 {
        let ticks = i64::from_le_bytes(data[0..8].try_into().unwrap());
        let numerator = i32::from_le_bytes(data[8..12].try_into().unwrap());
        let denominator = i32::from_le_bytes(data[12..16].try_into().unwrap());
        let _ = rlc_core::TimeBase { numerator, denominator }.to_micros(ticks);
    }
});
