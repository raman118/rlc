mod config;
mod glass;
mod icons;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod isolated_info;
mod playlist;
mod subtitles;
mod ui;
mod window;
use anyhow::{bail, Context, Result};
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
use rlc_demux::{Demuxer, FfmpegDemuxer};
use std::path::Path;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if command
        .as_deref()
        .is_some_and(|arg| arg == isolated_info::WORKER)
    {
        anyhow::ensure!(args.next().is_none(), "unexpected probe worker argument");
        return isolated_info::worker();
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    match command.as_deref().and_then(|s| s.to_str()) {
        None | Some("gui") => {
            let path = args.next().map(std::path::PathBuf::from);
            if args.next().is_some() {
                bail!("usage: rlc gui [file]");
            }
            let config = config::Config::load(None)?;
            let queue = match path {
                Some(path)
                    if path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8")
                    }) =>
                {
                    playlist::Playlist::load(&path, config.repeat)
                }
                Some(path) => Ok(playlist::Playlist::single(path, config.repeat)),
                None => Ok(playlist::Playlist::empty(config.repeat)),
            };
            window::run(queue, false, None, config)?;
        }
        Some("--help" | "-h") => {
            println!("rlc — a Rust media player\n\nUsage: rlc gui [file]\n       rlc play <file> [--headless] [--sub <file>] [--config <file>] [--exit-at-eof]\n       rlc audio <file>\n       rlc playlist <list.m3u> [options]\n       rlc info <file>\n       rlc --version")
        }
        Some("--version" | "-V") => println!("rlc {}", env!("CARGO_PKG_VERSION")),
        Some("play" | "audio" | "playlist") => {
            let terminal_audio = command.as_deref().is_some_and(|s| s == "audio");
            let path = args.next().context("usage: rlc play <file>")?;
            let mut exit_at_eof = false;
            let mut headless = false;
            let mut subtitle = None;
            let mut config_path = None;
            while let Some(flag) = args.next() {
                match flag.to_str() {
                    Some("--exit-at-eof") => exit_at_eof = true,
                    Some("--headless") => headless = true,
                    Some("--config") => {
                        config_path = Some(std::path::PathBuf::from(
                            args.next().context("--config needs a file")?,
                        ))
                    }
                    Some("--sub") => {
                        subtitle = Some(std::path::PathBuf::from(
                            args.next().context("--sub needs a file")?,
                        ))
                    }
                    _ => {
                        bail!("usage: rlc play <file> [--headless] [--exit-at-eof] [--sub <file>]")
                    }
                }
            }
            let config = config::Config::load(config_path.as_deref())?;
            if headless {
                if command.as_deref().is_none_or(|s| s != "play") || subtitle.is_some() {
                    bail!("--headless requires play without subtitles");
                }
                play_headless(Path::new(&path))?;
            } else if terminal_audio {
                if subtitle.is_some() {
                    bail!("subtitles require the play window");
                }
                play(Path::new(&path))?;
            } else {
                let queue = if command.as_deref().is_some_and(|s| s == "playlist") {
                    playlist::Playlist::load(Path::new(&path), config.repeat)?
                } else {
                    playlist::Playlist::single(path.into(), config.repeat)
                };
                window::run(Ok(queue), exit_at_eof, subtitle, config)?;
            }
        }
        Some("info") => {
            let path = args.next().context("usage: rlc info <file>")?;
            if args.next().is_some() {
                bail!("usage: rlc info <file>");
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            print_info(&isolated_info::probe(Path::new(&path))?);
            #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
            print_info(FfmpegDemuxer::open(Path::new(&path))?.info());
        }
        Some(arg) => bail!("unknown argument: {arg}; see --help"),
    }
    Ok(())
}

fn print_info(info: &rlc_core::MediaInfo) {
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

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
    }
}
fn play(path: &Path) -> Result<()> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use std::{sync::atomic::Ordering::Acquire, time::Duration};
    let player = rlc_player::Player::open(path)?;
    crossterm::terminal::enable_raw_mode()?;
    let _guard = TerminalGuard;
    println!("Space: pause | Left/Right: seek 5s | Up/Down: volume | q: quit\r");
    while !player.finished() {
        player.check_error()?;
        let _ = player.next_video_frame();
        if !event::poll(Duration::from_millis(50))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => break,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Char(' ') => player.set_paused(!player.shared().paused.load(Acquire)),
            KeyCode::Left => player.seek(player.position_us().saturating_sub(5_000_000))?,
            KeyCode::Right => player.seek(player.position_us().saturating_add(5_000_000))?,
            KeyCode::Up | KeyCode::Down => {
                let volume = f32::from_bits(player.shared().volume_bits.load(Acquire));
                player.set_volume(volume + if key.code == KeyCode::Up { 0.05 } else { -0.05 });
            }
            _ => {}
        }
    }
    player.check_error()?;
    println!(
        "\r\nPlayback stopped at {:.3}s; underrun callbacks={}\r",
        player.position_us() as f64 / 1_000_000.0,
        player.shared().underruns.load(Acquire)
    );
    Ok(())
}

fn play_headless(path: &Path) -> Result<()> {
    let player = rlc_player::Player::open(path)?;
    let mut frames = 0usize;
    while !player.finished() {
        player.check_error()?;
        if player.next_video_frame().is_some() {
            frames += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    player.check_error()?;
    drop(player);
    println!("Headless playback reached EOF; frames={frames}");
    Ok(())
}
