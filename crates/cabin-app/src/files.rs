//! The open file: its name, whether it is saved, and changes others make to it.

use cabin_core::{
    Cabin,
    store::{self, Session, Stamp, Store},
};
use std::{io, path::PathBuf};

const AUTOSAVE: &str = ".autosave.json";

pub struct Files {
    pub store: Store,
    /// The open file's name without its ending.
    pub name: Option<String>,
    /// The revision with nothing to lose: just saved, opened or begun. `None`: not saved.
    pub saved: Option<u64>,
    /// The state of the open file this work is based on.
    pub seen: Option<Stamp>,
    pub autosaved: u64,
    session: Session,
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
    /// The open file was changed by another program while there was unsaved work here.
    Changed {
        theirs: Box<Cabin>,
        stamp: Stamp,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Empty,
    Example,
    Open,
    /// A file from the computer.
    #[cfg(target_arch = "wasm32")]
    Import,
}

impl Files {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            store: Store::new(dir),
            name: None,
            saved: Some(0),
            seen: None,
            autosaved: 0,
            session: Session::default(),
            dialog: None,
        }
    }

    /// The open file, if another program has changed it since it was last read or written here.
    /// `None` also while it cannot be read.
    pub fn changed_elsewhere(&self) -> Option<(Cabin, Stamp)> {
        let name = self.name.as_ref()?;
        let stamp = self.store.stamp(name)?;
        if Some(stamp) == self.seen {
            return None;
        }
        Some((self.store.load(name).ok()?, stamp))
    }

    pub fn autosave(&self, cabin: &Cabin) -> io::Result<()> {
        store::write(&self.store.dir.join(AUTOSAVE), &cabin.to_json())
    }

    /// Notes which file is open, for the next start and for the `cabin` tools.
    pub fn keep_session(&mut self, revision: u64) -> io::Result<()> {
        let now = Session {
            name: self.name.clone(),
            saved: self.saved == Some(revision),
            seen: self.seen,
        };
        if now == self.session {
            return Ok(());
        }
        self.session = now;
        self.session.save(&self.store)
    }

    /// The work left from last time: from its file if it was saved, or else the automatic copy.
    pub fn resume(&mut self) -> Option<Result<Cabin, String>> {
        let last = Session::load(&self.store);
        self.name = last
            .name
            .filter(|n| store::good_name(n) && self.store.exists(n));
        if last.saved
            && let Some(name) = &self.name
        {
            let stamp = self.store.stamp(name);
            if let Ok(cabin) = self.store.load(name) {
                self.seen = stamp;
                return Some(Ok(cabin));
            }
        }
        self.seen = last.seen;
        let path = self.store.dir.join(AUTOSAVE);
        if !store::exists(&path) {
            self.name = None;
            return None;
        }
        self.saved = None;
        Some(store::read(&path))
    }

    /// Moves an automatic copy that cannot be read out of the way, so it is not written over.
    pub fn keep_bad_autosave(&self) {
        let dir = &self.store.dir;
        let _ = store::rename(&dir.join(AUTOSAVE), &dir.join(".autosave-unreadable.json"));
    }
}
