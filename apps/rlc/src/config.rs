use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Interface {
    pub appearance: Appearance,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub volume: f32,
    pub start_paused: bool,
    pub repeat: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub interface: Option<Interface>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 1.0,
            start_paused: false,
            repeat: false,
            window_width: 960,
            window_height: 540,
            interface: None,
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
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Recent {
    pub entries: Vec<PathBuf>,
    pub interface: Option<Interface>,
}
impl Recent {
    pub fn load() -> Self {
        let loaded = (|| {
            let path = default_path()?.with_file_name("recent.toml");
            if !std::fs::metadata(&path).ok()?.is_file() {
                return None;
            }
            let file = std::fs::File::open(path).ok()?;
            let mut text = String::new();
            file.take(32769).read_to_string(&mut text).ok()?;
            if text.len() > 32768 {
                return None;
            }
            let mut recent: Self = toml::from_str(&text).ok()?;
            recent.entries.truncate(6);
            Some(recent)
        })();
        loaded.unwrap_or_default()
    }

    pub fn remember(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        self.entries.retain(|entry| entry != &path);
        self.entries.insert(0, path);
        self.entries.truncate(6);
        self.save();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    pub fn remember_interface(&mut self, interface: Interface) {
        self.interface = Some(interface);
        self.save();
    }

    fn save(&self) {
        let Some(path) = default_path().map(|path| path.with_file_name("recent.toml")) else {
            return;
        };
        let recent = Self {
            interface: self.interface,
            entries: self
                .entries
                .iter()
                .filter(|path| path.to_str().is_some())
                .cloned()
                .collect(),
        };
        let result = (|| -> Result<()> {
            let directory = path.parent().context("recent-file directory")?;
            std::fs::create_dir_all(directory)?;
            let temporary = directory.join(format!(".recent-{}.tmp", std::process::id()));
            let result = (|| {
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temporary)?;
                let result = file.write_all(toml::to_string(&recent)?.as_bytes());
                drop(file);
                result?;
                std::fs::rename(&temporary, &path)?;
                Ok(())
            })();
            let _ = std::fs::remove_file(temporary);
            result
        })();
        if let Err(error) = result {
            tracing::debug!(%error, "could not save recently played media");
        }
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
