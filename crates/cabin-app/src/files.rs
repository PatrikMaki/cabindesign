//! Project files: named JSON files in one folder, and an automatic copy of the work in hand.

use cabin_core::Cabin;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const AUTOSAVE: &str = ".autosave.json";

pub struct Files {
    pub dir: PathBuf,
    /// The open file's name without its ending.
    pub name: Option<String>,
    /// The revision with nothing to lose: just saved, opened or begun. `None`: not saved.
    pub saved: Option<u64>,
    pub autosaved: u64,
    pub dialog: Option<Dialog>,
}

pub enum Dialog {
    Open {
        names: Vec<String>,
    },
    SaveAs {
        name: String,
        replace: bool,
    },
    /// Asks before unsaved work is left behind.
    Leave {
        next: Next,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Empty,
    Example,
    Open,
}

impl Files {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            name: None,
            saved: Some(0),
            autosaved: 0,
            dialog: None,
        }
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
        write(&self.path(name), cabin)
    }

    pub fn load(&self, name: &str) -> Result<Cabin, String> {
        read(&self.path(name))
    }

    pub fn autosave(&self, cabin: &Cabin) -> io::Result<()> {
        write(&self.dir.join(AUTOSAVE), cabin)
    }

    pub fn load_autosave(&self) -> Option<Result<Cabin, String>> {
        let path = self.dir.join(AUTOSAVE);
        path.exists().then(|| read(&path))
    }

    /// Moves an autosave that cannot be read out of the way, so it is not written over.
    pub fn keep_bad_autosave(&self) {
        let _ = fs::rename(
            self.dir.join(AUTOSAVE),
            self.dir.join(".autosave-unreadable.json"),
        );
    }
}

/// Whether a name can be a file in the project folder and nowhere else.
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

/// Writes a new file and then moves it in place, so a crash never leaves half a file.
fn write(path: &Path, cabin: &Cabin) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("json.part");
    fs::write(&part, cabin.to_json())?;
    fs::rename(&part, path)
}
