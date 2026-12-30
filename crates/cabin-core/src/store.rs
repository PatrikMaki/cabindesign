//! The folder of saved cabins: one JSON file each. The app and the MCP server share it.

use crate::Cabin;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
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
        std::env::home_dir()
            .unwrap_or_default()
            .join("Documents")
            .join("Cabindesign")
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.json"))
    }

    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let name = name.strip_suffix(".json")?;
                (!name.starts_with('.')).then(|| name.to_owned())
            })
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
        let meta = fs::metadata(self.path(name)).ok()?;
        let time = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some((time.as_nanos() as u64, meta.len()))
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
    let json = fs::read_to_string(path).map_err(|e| e.to_string())?;
    Cabin::from_json(&json)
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
        fs::read_to_string(store.dir.join(Self::FILE))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, store: &Store) -> io::Result<()> {
        let json = serde_json::to_string(self).expect("a session is always valid JSON");
        write(&store.dir.join(Self::FILE), &json)
    }
}
