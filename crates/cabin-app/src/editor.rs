//! What the program is doing right now: the cabin, the selection and the view settings.

use crate::files::Dialog;
use bevy::prelude::Resource;
use cabin_core::{
    rules::{Report, check},
    *,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    Plan,
    Split,
    Space,
}

/// A part being moved on the plan.
pub struct Drag {
    pub id: Id,
    /// The part as it was when taken hold of.
    pub start: Element,
    /// Where it was taken hold of, in plan millimetres.
    pub from: [f32; 2],
}

#[derive(Resource)]
pub struct Editor {
    pub history: History,
    pub selected: Option<Id>,
    pub lang: Lang,
    pub layout: Layout,
    pub show_roof: bool,
    pub show_lofts: bool,
    pub low_walls: bool,
    pub drag: Option<Drag>,
    /// The person walking inside, if there is one.
    pub walk: Option<crate::walk::Walk>,
    pub files: crate::files::Files,
    /// The last thing worth telling: the text, and whether it is an error.
    pub notice: Option<(String, bool)>,
    report: Report,
    report_of: u64,
}

impl Editor {
    pub fn new(cabin: Cabin, files: crate::files::Files) -> Self {
        Self {
            report: check(&cabin),
            report_of: 0,
            history: History::new(cabin),
            selected: None,
            lang: Lang::Fi,
            layout: Layout::Split,
            show_roof: false,
            show_lofts: true,
            low_walls: false,
            drag: None,
            walk: None,
            files,
            notice: None,
        }
    }

    pub fn cabin(&self) -> &Cabin {
        self.history.cabin()
    }

    pub fn report(&mut self) -> &Report {
        if self.report_of != self.history.revision() {
            self.report = check(self.history.cabin());
            self.report_of = self.history.revision();
        }
        &self.report
    }

    pub fn apply(&mut self, command: Command) -> Option<Id> {
        match self.history.apply(command) {
            Ok(id) => id,
            Err(error) => {
                self.notice = Some((error, true));
                None
            }
        }
    }

    pub fn update(&mut self, id: Id, element: Element) {
        self.apply(Command::Update { id, element });
    }

    pub fn selected_element(&self) -> Option<(Id, Element)> {
        let id = self.selected?;
        Some((id, self.cabin().get(id)?.clone()))
    }

    pub fn remove_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.apply(Command::Remove { id });
        }
    }

    pub fn turn_selected(&mut self) {
        if let Some((id, Element::Furniture(mut f))) = self.selected_element() {
            f.turn();
            let inner = self.cabin().building.inner();
            (f.x, f.y) = clamp_into(f.rect(), inner);
            self.update(id, Element::Furniture(f));
        }
    }

    pub fn duplicate_selected(&mut self) {
        if let Some((_, Element::Furniture(mut f))) = self.selected_element() {
            f.x += 200;
            f.y += 200;
            (f.x, f.y) = clamp_into(f.rect(), self.cabin().building.inner());
            self.add(Element::Furniture(f));
        }
    }

    /// Takes in what another program, such as an AI, did to the open file. With unsaved work
    /// here it asks first. Not in the middle of a drag or a question.
    pub fn look_for_changes(&mut self) {
        if self.drag.is_some() || self.files.dialog.is_some() {
            return;
        }
        let Some((theirs, stamp)) = self.files.changed_elsewhere() else {
            return;
        };
        if theirs == *self.cabin() {
            self.files.seen = Some(stamp);
            self.files.saved = Some(self.history.revision());
        } else if self.files.saved == Some(self.history.revision()) {
            self.take_theirs(theirs, stamp);
        } else {
            self.files.dialog = Some(Dialog::Changed {
                theirs: Box::new(theirs),
                stamp,
            });
        }
    }

    pub fn take_theirs(&mut self, theirs: Cabin, stamp: cabin_core::store::Stamp) {
        self.history.take(theirs);
        self.files.seen = Some(stamp);
        self.files.saved = Some(self.history.revision());
        let text = self.lang.pick(
            "Toinen ohjelma muutti mökkiä (voit kumota)",
            "Another program changed the cabin (you can undo)",
        );
        self.notice = Some((text.into(), false));
    }

    pub fn undo(&mut self) {
        self.drag = None;
        self.history.undo();
    }

    pub fn redo(&mut self) {
        self.drag = None;
        self.history.redo();
    }

    pub fn add(&mut self, element: Element) {
        if let Some(id) = self.apply(Command::Add { element }) {
            self.selected = Some(id);
        }
    }

    /// Adds a piece in the first free place, looking from the middle outwards.
    pub fn add_furniture(&mut self, kind: FurnitureKind) {
        let inner = self.cabin().building.inner();
        let mut f = Furniture::new(kind, 0, 0);
        let first_loft = self.cabin().lofts().next().map(|(_, l)| l.clone());
        if let Some(l) = first_loft.filter(|_| kind.is_climb()) {
            f.height = match kind {
                FurnitureKind::StairChest => (l.level - 200).max(200),
                _ => l.level,
            };
            // Against the loft's edge, on the side with more room; the stairs rise towards it.
            let r = l.rect();
            let east = inner.x1 - r.x1 >= r.x0 - inner.x0;
            f.quarter_turns = match (kind, east) {
                (FurnitureKind::StairChest, true) => 2,
                (FurnitureKind::StairChest, false) => 0,
                (_, true) => 3,
                (_, false) => 1,
            };
            f.x = if east { r.x1 } else { r.x0 - f.rect().width() };
            f.y = (r.y0 + r.y1 - f.rect().depth()) / 2;
        } else {
            let (w, d) = (f.width, f.depth);
            f.x = (inner.x0 + inner.x1 - w) / 2;
            f.y = (inner.y0 + inner.y1 - d) / 2;
        }
        (f.x, f.y) = clamp_into(f.rect(), inner);
        let (x, y) = (f.x, f.y);
        let mut places = Vec::new();
        for gx in (inner.x0..=inner.x1 - f.rect().width()).step_by(100) {
            for gy in (inner.y0..=inner.y1 - f.rect().depth()).step_by(100) {
                // A way up to a loft stays at its edge.
                if !kind.is_climb() || gx == inner.x0 {
                    places.push(if kind.is_climb() { (x, gy) } else { (gx, gy) });
                }
            }
        }
        places.sort_by_key(|(gx, gy)| (gx - x).abs() + (gy - y).abs());
        places.insert(0, (x, y));
        let free = |f: &Furniture| {
            let r = f.rect();
            let c = self.cabin();
            !c.furniture().any(|(_, o)| {
                o.z < f.z + f.height && f.z < o.z + o.height && o.rect().intersection(&r).is_some()
            }) && !c
                .partitions()
                .any(|(_, p)| p.rect().intersection(&r).is_some())
        };
        for (gx, gy) in places {
            (f.x, f.y) = (gx, gy);
            if free(&f) {
                break;
            }
            (f.x, f.y) = (x, y);
        }
        self.add(Element::Furniture(f));
    }

    pub fn add_loft(&mut self) {
        let b = &self.cabin().building;
        let inner = b.inner();
        let level = (b.wall_height - 300).max(2300);
        self.add(Element::Loft(Loft {
            x: inner.x0,
            y: inner.y0,
            width: 1800.min(inner.width()),
            depth: inner.depth(),
            level,
            thickness: 200,
            railing: 900,
        }));
    }

    pub fn add_partition(&mut self) {
        let inner = self.cabin().building.inner();
        self.add(Element::Partition(Partition {
            x: (inner.x0 + inner.x1) / 2 - 50,
            y: inner.y0,
            length: inner.depth(),
            north_south: true,
            thickness: 100,
            height: None,
        }));
    }

    /// Adds a door or window to the selected partition, or else to the south wall, in the first
    /// free stretch.
    pub fn add_opening(&mut self, kind: OpeningKind) {
        let wall = match self.selected_element() {
            Some((id, Element::Partition(_))) => WallRef::Partition(id),
            Some((_, Element::Opening(o))) => o.wall,
            _ => WallRef::South,
        };
        let Some(shape) = self.cabin().wall(wall) else {
            return;
        };
        let corner = match wall {
            WallRef::Partition(_) => 0,
            _ => self.cabin().building.wall_thickness,
        };
        let (width, height, sill) = kind.default_size();
        let last = shape.length() - corner - width;
        let free = |offset: Mm| {
            !self.cabin().openings().any(|(_, o)| {
                o.wall == wall && o.offset < offset + width && offset < o.offset + o.width
            })
        };
        let offset = (corner..=last)
            .step_by(100)
            .find(|o| free(*o))
            .unwrap_or(corner);
        self.add(Element::Opening(Opening {
            kind,
            wall,
            offset,
            width,
            height,
            sill,
        }));
    }
}

/// The corner that puts a rectangle inside a room, if it is not too large for it.
pub fn clamp_into(r: Rect, room: Rect) -> (Mm, Mm) {
    (
        r.x0.min(room.x1 - r.width()).max(room.x0),
        r.y0.min(room.y1 - r.depth()).max(room.y0),
    )
}
