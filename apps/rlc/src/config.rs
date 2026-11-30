use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
};
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub volume: f32,
    pub start_paused: bool,
    pub repeat: bool,
    pub window_width: u32,
    pub window_height: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 1.0,
            start_paused: false,
            repeat: false,
            window_width: 960,
            window_height: 540,
        }
    }
}
impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text).context("invalid rlc configuration")?;
        if !config.volume.is_finite() || !(0.0..=2.0).contains(&config.volume) {
            bail!("config volume must be between 0 and 2");
        }
        if !(160..=8192).contains(&config.window_width)
            || !(120..=8192).contains(&config.window_height)
        {
            bail!("config window dimensions out of range");
        }
        Ok(config)
    }
    pub fn load(explicit: Option<&Path>) -> Result<Self> {
        let path = explicit.map(Path::to_owned).or_else(default_path);
        let Some(path) = path else {
            return Ok(Self::default());
        };
        match std::fs::metadata(&path) {
            Ok(metadata) if !metadata.is_file() => bail!("config must be a regular file"),
            Err(error) if explicit.is_none() && error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error).context("cannot inspect config file"),
            _ => {}
        }
        let file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if explicit.is_none() && error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read config {}", path.display()))
            }
        };
        let mut text = String::new();
        file.take(65537).read_to_string(&mut text)?;
        if text.len() > 65536 {
            bail!("config exceeds 64 KiB");
        }
        Self::parse(&text)
    }
}
fn default_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("rlc/config.toml"));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(|p| PathBuf::from(p).join("Library/Application Support/rlc/config.toml"));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("rlc/config.toml"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn special_files_are_not_configuration() {
        #[cfg(unix)]
        assert!(Config::load(Some(Path::new("/dev/zero"))).is_err());
        assert!(Config::load(Some(Path::new(env!("CARGO_MANIFEST_DIR")))).is_err());
    }
    #[test]
    fn config_defaults_and_invalid_settings() {
        assert_eq!(Config::parse("").unwrap().volume, 1.0);
        let c = Config::parse("volume = 0.3\nrepeat = true\nwindow_width = 1280").unwrap();
        assert!(c.repeat);
        assert_eq!(c.window_width, 1280);
        assert!(Config::parse("volume = nan").is_err());
        assert!(Config::parse("volume = 3.0").is_err());
        assert!(Config::parse("window_width = 0").is_err());
        assert!(Config::parse("typo = true").is_err());
    }
}
