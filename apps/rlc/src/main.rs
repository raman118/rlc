use anyhow::{bail, Result};

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    match std::env::args().nth(1).as_deref() {
        None | Some("--help" | "-h") => {
            println!("rlc — a Rust media player\n\nUsage: rlc [--help | --version]\nPlayback is not implemented yet.");
        }
        Some("--version" | "-V") => println!("rlc {}", env!("CARGO_PKG_VERSION")),
        Some(arg) => bail!("unknown argument: {arg}; see --help"),
    }
    Ok(())
}
