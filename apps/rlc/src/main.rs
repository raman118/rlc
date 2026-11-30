use anyhow::{bail, Context, Result};
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::path::Path;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|s| s.to_str()) {
        None | Some("--help" | "-h") => {
            println!("rlc — a Rust media player\n\nUsage: rlc info <file>\n       rlc --version")
        }
        Some("--version" | "-V") => println!("rlc {}", env!("CARGO_PKG_VERSION")),
        Some("info") => {
            let path = args.next().context("usage: rlc info <file>")?;
            if args.next().is_some() {
                bail!("usage: rlc info <file>");
            }
            let demux = FfmpegDemuxer::open(Path::new(&path))?;
            let info = demux.info();
            println!("Container: {}", info.container);
            match info.duration_us {
                Some(us) => println!("Duration: {:.3} s", us as f64 / 1_000_000.0),
                None => println!("Duration: unknown"),
            }
            for stream in &info.streams {
                println!(
                    "Stream #{}: {:?}, codec={}, time_base={}/{}",
                    stream.index,
                    stream.kind,
                    stream.codec,
                    stream.time_base.numerator,
                    stream.time_base.denominator
                );
            }
        }
        Some(arg) => bail!("unknown argument: {arg}; see --help"),
    }
    Ok(())
}
