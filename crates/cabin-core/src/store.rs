//! The folder of saved cabins: one JSON file each. The app and the MCP server share it.
//! In a browser the files are kept in its local storage instead.

use crate::Cabin;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

/// Tells one state of a file from another without reading it: its time in nanoseconds and size.
pub type Stamp = (u64, u64);

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn default_dir() -> PathBuf {
        files::default_dir()
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = files::list(&self.dir)
            .iter()
            .filter_map(|file| file.strip_suffix(".json"))
            .filter(|name| !name.starts_with('.'))
            .map(str::to_owned)
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    pub fn save(&self, name: &str, cabin: &Cabin) -> io::Result<()> {
        write(&self.path(name), &cabin.to_json())
    }

    pub fn load(&self, name: &str) -> Result<Cabin, String> {
        read(&self.path(name))
    }

    pub fn stamp(&self, name: &str) -> Option<Stamp> {
        files::stamp(&self.path(name))
    }

    pub fn exists(&self, name: &str) -> bool {
        files::exists(&self.path(name))
    }
}

/// Whether a name can be a file in the folder and nowhere else.
pub fn good_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name.trim() == name
        && !name
            .chars()
            .any(|c| c.is_control() || r#"/\:*?"<>|"#.contains(c))
}

pub fn read(path: &Path) -> Result<Cabin, String> {
    let json = files::read(path).map_err(|e| e.to_string())?;
    Cabin::from_json(&json)
}

pub use files::{exists, rename, write};

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::Stamp;
    use std::{
        fs, io,
        path::{Path, PathBuf},
        time::UNIX_EPOCH,
    };

    pub fn default_dir() -> PathBuf {
        std::env::home_dir()
            .unwrap_or_default()
            .join("Documents")
            .join("Cabindesign")
    }

    pub fn list(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect()
    }

    pub fn read(path: &Path) -> io::Result<String> {
        fs::read_to_string(path)
    }

    pub fn exists(path: &Path) -> bool {
        path.exists()
    }

    pub fn stamp(path: &Path) -> Option<Stamp> {
        let meta = fs::metadata(path).ok()?;
        let time = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some((time.as_nanos() as u64, meta.len()))
    }

    pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    /// Writes a new file and then moves it in place, so nobody ever sees half a file.
    pub fn write(path: &Path, text: &str) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let part = path.with_extension(format!("part-{}", std::process::id()));
        fs::write(&part, text)?;
        fs::rename(&part, path)
    }
}

/// The browser's local storage, with the whole path as the key.
#[cfg(target_arch = "wasm32")]
mod files {
    use super::Stamp;
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        io,
        path::{Path, PathBuf},
    };

    fn storage() -> io::Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or_else(|| io::Error::other("the browser does not let this page save"))
    }

    fn key(path: &Path) -> &str {
        path.to_str().expect("paths are made of names")
    }

    /// Other pages of the same site share the storage, so the keys need a folder.
    pub fn default_dir() -> PathBuf {
        "cabindesign".into()
    }

    pub fn list(dir: &Path) -> Vec<String> {
        let Ok(storage) = storage() else {
            return Vec::new();
        };
        let dir = format!("{}/", key(dir));
        (0..storage.length().unwrap_or(0))
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter_map(|key| key.strip_prefix(&dir).map(str::to_owned))
            .collect()
    }

    pub fn read(path: &Path) -> io::Result<String> {
        let text = storage()?.get_item(key(path)).ok().flatten();
        text.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    pub fn exists(path: &Path) -> bool {
        read(path).is_ok()
    }

    /// There is no time to go by, but the texts are short enough to compare.
    pub fn stamp(path: &Path) -> Option<Stamp> {
        let text = read(path).ok()?;
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        Some((hasher.finish(), text.len() as u64))
    }

    pub fn write(path: &Path, text: &str) -> io::Result<()> {
        storage()?
            .set_item(key(path), text)
            .map_err(|_| io::Error::other("the browser's storage is full or not allowed"))
    }

    pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
        write(to, &read(from)?)?;
        let _ = storage()?.remove_item(key(from));
        Ok(())
    }
}

/// What the app has open, kept between runs. The tools read it to know which cabin is meant.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Session {
    pub name: Option<String>,
    /// Nothing was unsaved: the file itself is the newest.
    pub saved: bool,
    /// The state of the file the work is based on.
    pub seen: Option<Stamp>,
}

impl Session {
    const FILE: &str = ".session.json";

    pub fn load(store: &Store) -> Self {
        files::read(&store.dir.join(Self::FILE))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, store: &Store) -> io::Result<()> {
        let json = serde_json::to_string(self).expect("a session is always valid JSON");
        write(&store.dir.join(Self::FILE), &json)
    }
}
