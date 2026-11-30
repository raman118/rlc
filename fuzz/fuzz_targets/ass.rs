#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    if data.len() > 16384 { return; }
    if let Ok(mut renderer) = rlc_subs::AssRenderer::new(rlc_subs::SubtitleSource::Document(data.to_vec())) {
        let _ = renderer.render(1_500_000, 320, 180);
        let _ = renderer.render(0, 320, 180);
    }
});
