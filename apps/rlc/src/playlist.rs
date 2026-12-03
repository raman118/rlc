use anyhow::{bail, Context, Result};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
pub struct Playlist {
    entries: Vec<PathBuf>,
    index: usize,
    pub repeat: bool,
}
impl Playlist {
    pub fn empty(repeat: bool) -> Self {
        Self {
            entries: Vec::new(),
            index: 0,
            repeat,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn single(path: PathBuf, repeat: bool) -> Self {
        Self {
            entries: vec![path],
            index: 0,
            repeat,
        }
    }
    fn parse(text: &str, base: &Path, repeat: bool) -> Result<Self> {
        let mut entries = Vec::new();
        for line in text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            if line.contains("://") {
                bail!("playlists support local paths only");
            }
            let path = PathBuf::from(line);
            entries.push(if path.is_absolute() {
                path
            } else {
                base.join(path)
            });
            if entries.len() > 5000 {
                bail!("playlist exceeds 5000 entries");
            }
        }
        if entries.is_empty() {
            bail!("playlist is empty");
        }
        Ok(Self {
            entries,
            index: 0,
            repeat,
        })
    }
    pub fn load(path: &Path, repeat: bool) -> Result<Self> {
        if !std::fs::metadata(path)
            .context("cannot inspect playlist")?
            .is_file()
        {
            bail!("playlist must be a regular file");
        }
        let mut text = String::new();
        std::fs::File::open(path)
            .with_context(|| format!("cannot read playlist {}", path.display()))?
            .take(1_048_577)
            .read_to_string(&mut text)?;
        if text.len() > 1_048_576 {
            bail!("playlist exceeds 1 MiB");
        }
        Self::parse(&text, path.parent().unwrap_or(Path::new(".")), repeat)
    }
    pub fn current(&self) -> &Path {
        self.entries
            .get(self.index)
            .map(PathBuf::as_path)
            .unwrap_or(Path::new(""))
    }
    pub fn entries(&self) -> &[PathBuf] {
        &self.entries
    }
    pub fn select(&mut self, index: usize) -> Option<PathBuf> {
        let entry = self.entries.get(index)?.clone();
        self.index = index;
        Some(entry)
    }
    pub fn status(&self) -> (usize, usize) {
        (self.index, self.entries.len())
    }
    pub fn advance(&mut self, next: bool) -> Option<PathBuf> {
        if self.entries.is_empty() {
            return None;
        }
        if next {
            if self.index + 1 < self.entries.len() {
                self.index += 1;
            } else if self.repeat {
                self.index = 0;
            } else {
                return None;
            }
        } else if self.index > 0 {
            self.index -= 1;
        } else if self.repeat {
            self.index = self.entries.len() - 1;
        } else {
            return None;
        }
        Some(self.current().to_owned())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_launcher_has_no_navigation_target() {
        let mut list = Playlist::empty(true);
        assert!(list.is_empty());
        assert_eq!(list.status(), (0, 0));
        assert!(list.advance(true).is_none());
        assert!(list.advance(false).is_none());
    }
    #[test]
    fn special_files_are_not_playlists() {
        #[cfg(unix)]
        assert!(Playlist::load(Path::new("/dev/zero"), false).is_err());
        assert!(Playlist::load(Path::new(env!("CARGO_MANIFEST_DIR")), false).is_err());
    }
    #[test]
    fn relative_paths_order_boundaries_and_repeat() {
        let mut list = Playlist::parse(
            "#EXTM3U\nfirst.mp4\n#EXTINF:2,second\nsub/second.mp4\n",
            Path::new("media"),
            false,
        )
        .unwrap();
        assert_eq!(list.current(), Path::new("media/first.mp4"));
        assert!(list.advance(false).is_none());
        assert_eq!(
            list.advance(true).unwrap(),
            Path::new("media/sub/second.mp4")
        );
        assert!(list.advance(true).is_none());
        list.repeat = true;
        assert_eq!(list.advance(true).unwrap(), Path::new("media/first.mp4"));
        assert!(Playlist::parse("# only comment", Path::new("."), false).is_err());
        assert!(Playlist::parse("https://example.com/file.mp4", Path::new("."), false).is_err());
    }
}
