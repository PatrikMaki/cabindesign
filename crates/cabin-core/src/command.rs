//! Every change goes through a [`Command`], so all of them are checked and can be undone,
//! whoever makes them.

use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    SetName { name: String },
    SetBuilding { building: Building },
    Add { element: Element },
    Update { id: Id, element: Element },
    Remove { id: Id },
}

fn within(what: &str, value: Mm, min: Mm, max: Mm) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("{what} {value} mm is not between {min} and {max}"))
    }
}

pub(crate) fn check_building(b: &Building) -> Result<(), String> {
    within("width", b.width, 1500, 20_000)?;
    within("depth", b.depth, 1500, 20_000)?;
    within("wall thickness", b.wall_thickness, 50, 600)?;
    within("wall height", b.wall_height, 1800, 6000)?;
    within("floor thickness", b.floor_thickness, 0, 1000)?;
    within("roof thickness", b.roof.thickness, 20, 1000)?;
    within("overhang", b.roof.overhang, 0, 2000)?;
    if !(0.0..=60.0).contains(&b.roof.pitch_deg) {
        return Err("roof pitch is not between 0 and 60 degrees".into());
    }
    Ok(())
}

/// Checks the numbers only. Whether the parts fit together is for `rules` to report.
pub(crate) fn check_element(cabin: &Cabin, element: &Element) -> Result<(), String> {
    let place = |v| within("position", v, -30_000, 30_000);
    let size = |v| within("size", v, 10, 20_000);
    match element {
        Element::Partition(p) => {
            place(p.x)?;
            place(p.y)?;
            size(p.length)?;
            within("thickness", p.thickness, 20, 600)?;
            p.height.map_or(Ok(()), size)
        }
        Element::Opening(o) => {
            if cabin.wall(o.wall).is_none() {
                return Err("the opening's wall does not exist".into());
            }
            place(o.offset)?;
            within("sill", o.sill, 0, 20_000)?;
            size(o.width)?;
            size(o.height)
        }
        Element::Loft(l) => {
            place(l.x)?;
            place(l.y)?;
            size(l.width)?;
            size(l.depth)?;
            within("level", l.level, 500, 20_000)?;
            within("thickness", l.thickness, 20, 600)?;
            within("railing", l.railing, 0, 2000)
        }
        Element::Furniture(f) => {
            place(f.x)?;
            place(f.y)?;
            within("height above floor", f.z, 0, 20_000)?;
            size(f.width)?;
            size(f.depth)?;
            size(f.height)?;
            if f.quarter_turns > 3 {
                return Err("quarter_turns is not between 0 and 3".into());
            }
            Ok(())
        }
    }
}

impl Cabin {
    /// Makes one change. On an error nothing changes. Returns the id of an added part.
    pub fn apply(&mut self, command: Command) -> Result<Option<Id>, String> {
        match command {
            Command::SetName { name } => self.name = name,
            Command::SetBuilding { building } => {
                check_building(&building)?;
                self.building = building;
            }
            Command::Add { element } => {
                check_element(self, &element)?;
                return Ok(Some(self.push(element)));
            }
            Command::Update { id, element } => {
                check_element(self, &element)?;
                let item = self
                    .items
                    .iter_mut()
                    .find(|i| i.id == id)
                    .ok_or_else(|| format!("no part with id {id}"))?;
                if std::mem::discriminant(&item.element) != std::mem::discriminant(&element) {
                    return Err(format!("part {id} is of another type"));
                }
                item.element = element;
            }
            Command::Remove { id } => {
                if self.get(id).is_none() {
                    return Err(format!("no part with id {id}"));
                }
                // A partition takes its doors and windows with it.
                self.items.retain(|i| {
                    i.id != id
                        && !matches!(&i.element, Element::Opening(o) if o.wall == WallRef::Partition(id))
                });
            }
        }
        Ok(None)
    }
}

const UNDO_STEPS: usize = 200;

/// A cabin with undo. The changes of one gesture (a drag, typing into a field) are one step:
/// a gesture lasts from its first change to [`History::end_gesture`].
pub struct History {
    cabin: Cabin,
    undo: Vec<Cabin>,
    redo: Vec<Cabin>,
    in_gesture: bool,
    revision: u64,
}

impl History {
    pub fn new(cabin: Cabin) -> Self {
        Self {
            cabin,
            undo: Vec::new(),
            redo: Vec::new(),
            in_gesture: false,
            revision: 0,
        }
    }
    pub fn cabin(&self) -> &Cabin {
        &self.cabin
    }
    /// Grows with every change, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn apply(&mut self, command: Command) -> Result<Option<Id>, String> {
        let mut next = self.cabin.clone();
        let id = next.apply(command)?;
        if next == self.cabin {
            return Ok(id);
        }
        let before = std::mem::replace(&mut self.cabin, next);
        if !self.in_gesture {
            self.undo.push(before);
            if self.undo.len() > UNDO_STEPS {
                self.undo.remove(0);
            }
            self.in_gesture = true;
        }
        self.redo.clear();
        self.revision += 1;
        Ok(id)
    }
    /// Starts afresh with another cabin: its undo must not lead back to this one's work, which
    /// belongs to another file.
    pub fn reset(&mut self, cabin: Cabin) {
        let revision = self.revision + 1;
        *self = Self::new(cabin);
        self.revision = revision;
    }
    /// Takes a cabin changed elsewhere, as one step that can be undone.
    pub fn take(&mut self, cabin: Cabin) {
        self.end_gesture();
        if cabin != self.cabin {
            self.undo.push(std::mem::replace(&mut self.cabin, cabin));
            self.redo.clear();
            self.revision += 1;
        }
    }
    pub fn end_gesture(&mut self) {
        self.in_gesture = false;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) {
        self.end_gesture();
        if let Some(cabin) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.cabin, cabin));
            self.revision += 1;
        }
    }
    pub fn redo(&mut self) {
        self.end_gesture();
        if let Some(cabin) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.cabin, cabin));
            self.revision += 1;
        }
    }
}
