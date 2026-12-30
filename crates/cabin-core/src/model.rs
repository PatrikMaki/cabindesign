//! The model. All lengths are whole millimetres.
//!
//! Plan coordinates: the origin is the outer north-west corner, x grows to the east and y to the
//! south. Heights are measured from the finished floor.

use serde::{Deserialize, Serialize};

pub type Mm = i32;
pub type Id = u32;

pub const FILE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cabin {
    pub version: u32,
    pub name: String,
    pub building: Building,
    pub items: Vec<Item>,
    pub next_id: Id,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    /// Outer size, east-west.
    pub width: Mm,
    /// Outer size, north-south.
    pub depth: Mm,
    pub wall_thickness: Mm,
    /// From the floor to the underside of the roof at the outer face of the (lowest) wall.
    pub wall_height: Mm,
    pub floor_thickness: Mm,
    pub roof: Roof,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roof {
    pub kind: RoofKind,
    pub pitch_deg: f64,
    /// True: the ridge runs east-west (a shed roof is then high in the north).
    /// False: it runs north-south (a shed roof is then high in the west).
    pub ridge_east_west: bool,
    pub thickness: Mm,
    pub overhang: Mm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RoofKind {
    Gable,
    Shed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: Id,
    #[serde(flatten)]
    pub element: Element,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Element {
    Partition(Partition),
    Opening(Opening),
    Loft(Loft),
    Furniture(Furniture),
}

/// An inner wall, as a rectangle in plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partition {
    pub x: Mm,
    pub y: Mm,
    pub length: Mm,
    pub north_south: bool,
    pub thickness: Mm,
    /// `None`: up to the roof.
    pub height: Option<Mm>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WallRef {
    North,
    South,
    East,
    West,
    Partition(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OpeningKind {
    Door,
    SlidingDoor,
    Window,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    pub kind: OpeningKind,
    pub wall: WallRef,
    /// From the wall's west end (or north end, for a north-south wall).
    pub offset: Mm,
    pub width: Mm,
    pub height: Mm,
    pub sill: Mm,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loft {
    pub x: Mm,
    pub y: Mm,
    pub width: Mm,
    pub depth: Mm,
    /// The height of the loft's floor (its top surface).
    pub level: Mm,
    pub thickness: Mm,
    /// The height of the railing on the open sides; 0 for none.
    #[serde(default)]
    pub railing: Mm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FurnitureKind {
    Futon,
    Bed,
    Sofa,
    Table,
    LowTable,
    Chair,
    Cabinet,
    Shelf,
    TatamiPlatform,
    StairChest,
    Ladder,
    KitchenCounter,
    CookingStove,
    WoodStove,
    SaunaStove,
    Toilet,
    Shower,
}

impl OpeningKind {
    /// Usual width, height and sill.
    pub fn default_size(self) -> (Mm, Mm, Mm) {
        match self {
            Self::Window => (1000, 1000, 900),
            Self::Door => (900, 2100, 0),
            Self::SlidingDoor => (900, 2000, 0),
        }
    }
}

impl FurnitureKind {
    pub const ALL: [Self; 17] = [
        Self::Futon,
        Self::Bed,
        Self::Sofa,
        Self::Table,
        Self::LowTable,
        Self::Chair,
        Self::Cabinet,
        Self::Shelf,
        Self::TatamiPlatform,
        Self::StairChest,
        Self::Ladder,
        Self::KitchenCounter,
        Self::CookingStove,
        Self::WoodStove,
        Self::SaunaStove,
        Self::Toilet,
        Self::Shower,
    ];

    /// Usual width, depth and height.
    pub fn default_size(self) -> [Mm; 3] {
        match self {
            Self::Futon => [1400, 2000, 150],
            Self::Bed => [900, 2000, 500],
            Self::Sofa => [1900, 850, 800],
            Self::Table => [1200, 750, 740],
            Self::LowTable => [900, 600, 350],
            Self::Chair => [450, 500, 850],
            Self::Cabinet => [800, 600, 2000],
            Self::Shelf => [800, 300, 1800],
            Self::TatamiPlatform => [1800, 1800, 400],
            Self::StairChest => [1700, 650, 2100],
            Self::Ladder => [450, 600, 2300],
            Self::KitchenCounter => [1800, 600, 900],
            Self::CookingStove => [600, 600, 900],
            Self::WoodStove => [500, 450, 900],
            Self::SaunaStove => [450, 450, 800],
            Self::Toilet => [400, 650, 800],
            Self::Shower => [800, 800, 2000],
        }
    }

    /// The way up to a loft: it follows the loft's level when added.
    pub fn is_climb(self) -> bool {
        matches!(self, Self::StairChest | Self::Ladder)
    }

    pub fn is_sleeping_place(self) -> bool {
        matches!(self, Self::Futon | Self::Bed)
    }

    pub fn has_flue(self) -> bool {
        matches!(self, Self::WoodStove | Self::SaunaStove)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Furniture {
    pub kind: FurnitureKind,
    /// The north-west corner of the footprint, after turning.
    pub x: Mm,
    pub y: Mm,
    /// The height it stands at: 0 on the floor, the loft's level on a loft.
    pub z: Mm,
    /// The size before turning.
    pub width: Mm,
    pub depth: Mm,
    pub height: Mm,
    /// Clockwise quarter turns, 0 to 3.
    pub quarter_turns: u8,
}

/// A rectangle in plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: Mm,
    pub y0: Mm,
    pub x1: Mm,
    pub y1: Mm,
}

impl Rect {
    pub fn sized(x: Mm, y: Mm, w: Mm, d: Mm) -> Self {
        Self {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + d,
        }
    }
    pub fn width(&self) -> Mm {
        self.x1 - self.x0
    }
    pub fn depth(&self) -> Mm {
        self.y1 - self.y0
    }
    pub fn contains(&self, o: &Rect) -> bool {
        o.x0 >= self.x0 && o.y0 >= self.y0 && o.x1 <= self.x1 && o.y1 <= self.y1
    }
    pub fn intersection(&self, o: &Rect) -> Option<Rect> {
        let r = Rect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        };
        (r.x1 > r.x0 && r.y1 > r.y0).then_some(r)
    }
    pub fn area_mm2(&self) -> i64 {
        i64::from(self.width().max(0)) * i64::from(self.depth().max(0))
    }
}

/// A wall as the openings and the 3D view see it.
#[derive(Clone, Copy, Debug)]
pub struct WallShape {
    pub rect: Rect,
    pub north_south: bool,
    /// `None`: up to the roof.
    pub height: Option<Mm>,
}

impl WallShape {
    pub fn length(&self) -> Mm {
        if self.north_south {
            self.rect.depth()
        } else {
            self.rect.width()
        }
    }
    /// The part of the wall between two distances from its start.
    pub fn slice(&self, from: Mm, to: Mm) -> Rect {
        let r = self.rect;
        if self.north_south {
            Rect {
                y0: r.y0 + from,
                y1: r.y0 + to,
                ..r
            }
        } else {
            Rect {
                x0: r.x0 + from,
                x1: r.x0 + to,
                ..r
            }
        }
    }
}

impl Partition {
    pub fn rect(&self) -> Rect {
        if self.north_south {
            Rect::sized(self.x, self.y, self.thickness, self.length)
        } else {
            Rect::sized(self.x, self.y, self.length, self.thickness)
        }
    }
}

impl Loft {
    pub fn rect(&self) -> Rect {
        Rect::sized(self.x, self.y, self.width, self.depth)
    }
}

impl Furniture {
    pub fn new(kind: FurnitureKind, x: Mm, y: Mm) -> Self {
        let [width, depth, height] = kind.default_size();
        Self {
            kind,
            x,
            y,
            z: 0,
            width,
            depth,
            height,
            quarter_turns: 0,
        }
    }
    pub fn rect(&self) -> Rect {
        if self.quarter_turns % 2 == 1 {
            Rect::sized(self.x, self.y, self.depth, self.width)
        } else {
            Rect::sized(self.x, self.y, self.width, self.depth)
        }
    }
    /// Turns a quarter clockwise about its middle.
    pub fn turn(&mut self) {
        let r = self.rect();
        self.quarter_turns = (self.quarter_turns + 1) % 4;
        self.x += (r.width() - r.depth()) / 2;
        self.y += (r.depth() - r.width()) / 2;
    }
}

impl Building {
    pub fn outer(&self) -> Rect {
        Rect::sized(0, 0, self.width, self.depth)
    }
    pub fn inner(&self) -> Rect {
        let t = self.wall_thickness;
        Rect {
            x0: t,
            y0: t,
            x1: self.width - t,
            y1: self.depth - t,
        }
    }
    pub fn slope(&self) -> f64 {
        self.roof.pitch_deg.to_radians().tan()
    }
    /// The size of the building across the ridge.
    pub fn span(&self) -> Mm {
        if self.roof.ridge_east_west {
            self.depth
        } else {
            self.width
        }
    }
    /// The height of the roof's underside at a point in plan.
    pub fn roof_height(&self, x: f64, y: f64) -> f64 {
        let across = if self.roof.ridge_east_west { y } else { x };
        let span = f64::from(self.span());
        let run = match self.roof.kind {
            RoofKind::Gable => across.min(span - across),
            RoofKind::Shed => span - across,
        };
        f64::from(self.wall_height) + run * self.slope()
    }
}

impl Cabin {
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.items.iter().find(|i| i.id == id).map(|i| &i.element)
    }
    pub fn wall(&self, wall: WallRef) -> Option<WallShape> {
        let b = &self.building;
        let (w, d, t) = (b.width, b.depth, b.wall_thickness);
        let (rect, north_south) = match wall {
            WallRef::North => (Rect::sized(0, 0, w, t), false),
            WallRef::South => (Rect::sized(0, d - t, w, t), false),
            WallRef::West => (Rect::sized(0, 0, t, d), true),
            WallRef::East => (Rect::sized(w - t, 0, t, d), true),
            WallRef::Partition(id) => {
                let Some(Element::Partition(p)) = self.get(id) else {
                    return None;
                };
                return Some(WallShape {
                    rect: p.rect(),
                    north_south: p.north_south,
                    height: p.height,
                });
            }
        };
        Some(WallShape {
            rect,
            north_south,
            height: None,
        })
    }
    pub fn openings(&self) -> impl Iterator<Item = (Id, &Opening)> {
        self.items.iter().filter_map(|i| match &i.element {
            Element::Opening(o) => Some((i.id, o)),
            _ => None,
        })
    }
    pub fn lofts(&self) -> impl Iterator<Item = (Id, &Loft)> {
        self.items.iter().filter_map(|i| match &i.element {
            Element::Loft(l) => Some((i.id, l)),
            _ => None,
        })
    }
    pub fn furniture(&self) -> impl Iterator<Item = (Id, &Furniture)> {
        self.items.iter().filter_map(|i| match &i.element {
            Element::Furniture(f) => Some((i.id, f)),
            _ => None,
        })
    }
    pub fn partitions(&self) -> impl Iterator<Item = (Id, &Partition)> {
        self.items.iter().filter_map(|i| match &i.element {
            Element::Partition(p) => Some((i.id, p)),
            _ => None,
        })
    }

    /// An empty shell with a door.
    pub fn empty() -> Self {
        let mut cabin = Self {
            version: FILE_VERSION,
            name: "Cabin".into(),
            building: Building {
                width: 6600,
                depth: 4500,
                wall_thickness: 200,
                wall_height: 2600,
                floor_thickness: 300,
                roof: Roof {
                    kind: RoofKind::Gable,
                    pitch_deg: 30.0,
                    ridge_east_west: true,
                    thickness: 300,
                    overhang: 400,
                },
            },
            items: Vec::new(),
            next_id: 1,
        };
        cabin.push(Element::Opening(Opening {
            kind: OpeningKind::Door,
            wall: WallRef::South,
            offset: 2700,
            width: 900,
            height: 2100,
            sill: 0,
        }));
        cabin
    }

    /// The starting design: 29.7 m², a sleeping loft and space-saving ideas from small Japanese
    /// homes (stairs with storage, a raised tatami with storage, a futon). No cooking stove.
    pub fn example() -> Self {
        use FurnitureKind as F;
        let mut c = Self::empty();
        c.name = "Parvimökki".into();
        c.push(Element::Loft(Loft {
            x: 200,
            y: 200,
            width: 1800,
            depth: 4100,
            level: 2300,
            thickness: 200,
            railing: 900,
        }));
        let wc_wall = c.push(Element::Partition(Partition {
            x: 1900,
            y: 200,
            length: 1500,
            north_south: true,
            thickness: 100,
            height: Some(2100),
        }));
        c.push(Element::Partition(Partition {
            x: 200,
            y: 1700,
            length: 1800,
            north_south: false,
            thickness: 100,
            height: Some(2100),
        }));
        let mut opening = |kind, wall, offset, width, height, sill| {
            c.push(Element::Opening(Opening {
                kind,
                wall,
                offset,
                width,
                height,
                sill,
            }));
        };
        opening(
            OpeningKind::SlidingDoor,
            WallRef::Partition(wc_wall),
            400,
            800,
            2000,
            0,
        );
        opening(OpeningKind::Window, WallRef::East, 1150, 2200, 1500, 700);
        opening(OpeningKind::Window, WallRef::West, 1750, 1000, 800, 2500);
        opening(OpeningKind::Window, WallRef::North, 4500, 1200, 700, 1200);
        opening(OpeningKind::Window, WallRef::South, 4500, 1400, 1200, 900);
        let mut place = |kind, x, y, z, turns, size: Option<[Mm; 3]>| {
            let mut f = Furniture::new(kind, x, y);
            f.z = z;
            f.quarter_turns = turns;
            if let Some([w, d, h]) = size {
                (f.width, f.depth, f.height) = (w, d, h);
            }
            c.push(Element::Furniture(f));
        };
        place(F::Futon, 300, 1250, 2300, 0, None);
        place(F::StairChest, 2000, 1850, 0, 2, None);
        place(F::Sofa, 200, 2100, 0, 3, None);
        place(F::Toilet, 300, 200, 0, 0, None);
        place(F::WoodStove, 3100, 400, 0, 0, None);
        place(F::KitchenCounter, 4200, 200, 0, 0, None);
        place(F::TatamiPlatform, 4400, 2300, 0, 0, Some([2000, 2000, 400]));
        place(F::LowTable, 4950, 3000, 400, 0, None);
        c
    }

    pub(crate) fn push(&mut self, element: Element) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Item { id, element });
        id
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("the model is always valid JSON")
    }

    /// Reads a project file and refuses values the program could not work with.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let mut cabin: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if cabin.version != FILE_VERSION {
            return Err(format!("unsupported file version {}", cabin.version));
        }
        crate::command::check_building(&cabin.building)?;
        let mut seen = std::collections::HashSet::new();
        for item in &cabin.items {
            if item.id >= Id::MAX - 1 || !seen.insert(item.id) {
                return Err(format!("bad or repeated id {}", item.id));
            }
            crate::command::check_element(&cabin, &item.element)?;
        }
        let after_last = cabin.items.iter().map(|i| i.id + 1).max().unwrap_or(1);
        cabin.next_id = after_last.max(cabin.next_id.min(Id::MAX / 2));
        Ok(cabin)
    }
}
