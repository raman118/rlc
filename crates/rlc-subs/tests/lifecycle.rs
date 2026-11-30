//! Explicit native lifecycle stress test, separate from fast workspace checks.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "1000 native font-provider lifecycles; run explicitly"]
fn repeated_subtitle_lifecycles_preserve_bounded_resident_memory() {
    use rlc_subs::{AssRenderer, SubtitleSource};
    fn rss_kib() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find_map(|line| {
                line.strip_prefix("VmRSS:")
                    .map(|s| s.split_whitespace().next().unwrap().parse().unwrap())
            })
            .unwrap()
    }
    let data = include_bytes!("fixtures/ass-lifecycle.ass");
    let mut warm_rss = 0;
    let mut peak_rss = 0;
    for iteration in 0..1000 {
        let mut renderer = AssRenderer::new(SubtitleSource::Document(data.to_vec())).unwrap();
        renderer.render(1_500_000, 320, 180).unwrap();
        renderer.render(0, 320, 180).unwrap();
        drop(renderer);
        let rss = rss_kib();
        if iteration == 9 {
            warm_rss = rss;
        }
        if iteration >= 9 {
            peak_rss = peak_rss.max(rss);
        }
    }
    let growth = peak_rss.saturating_sub(warm_rss);
    println!(
        "1000 lifecycles: warm_rss_kib={warm_rss} peak_rss_kib={peak_rss} growth_kib={growth}"
    );
    assert!(
        growth <= 128 * 1024,
        "native lifecycle RSS grew by more than 128 MiB"
    );
}
