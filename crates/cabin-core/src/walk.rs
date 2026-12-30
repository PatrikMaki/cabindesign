//! Walking about in the cabin: what stops a person, what carries them and how high the ceiling is.
//! In the model's millimetres.

use crate::{
    geometry::{Material, Solid, View, solids},
    model::*,
};

/// How high a person steps without climbing: a stair, or a tatami platform.
const STEP: f64 = 420.0;
/// Half a person's width.
const BODY: f64 = 200.0;
/// The same where one squeezes past: beside stairs, a railing or a loft's edge.
const SLIM: f64 = 60.0;
/// Nobody crawls under tables or shelves, but one does creep about on a low loft.
const LEAST_ROOM: f64 = 1200.0;
const LEAST_ON_LOFT: f64 = 500.0;
/// How far from the cabin one can go.
const YARD: f64 = 10_000.0;

pub const EYES: f64 = 1620.0;
const ABOVE_EYES: f64 = 110.0;

struct Block {
    min: [f64; 2],
    max: [f64; 2],
    bottom: f64,
    top: f64,
    /// How near its side one gets.
    margin: f64,
    /// The room one needs to go under it.
    under: f64,
    /// Whether one steps up on it.
    step: bool,
    floor: bool,
}

impl Block {
    fn within(&self, x: f64, y: f64, margin: f64) -> bool {
        let dx = (self.min[0] - x).max(x - self.max[0]).max(0.0);
        let dy = (self.min[1] - y).max(y - self.max[1]).max(0.0);
        dx * dx + dy * dy < margin * margin
    }
}

/// A ladder, climbed as a steep slope.
struct Slope {
    rect: Rect,
    quarter_turns: u8,
    depth: f64,
    bottom: f64,
    height: f64,
}

impl Slope {
    /// The height at a point on the ladder: lowest in front, highest at its back edge.
    fn at(&self, x: f64, y: f64) -> Option<f64> {
        let r = self.rect;
        let [x0, y0, x1, y1] = [r.x0, r.y0, r.x1, r.y1].map(f64::from);
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return None;
        }
        let from_back = match self.quarter_turns % 4 {
            0 => y - y0,
            1 => x1 - x,
            2 => y1 - y,
            _ => x - x0,
        };
        Some(self.bottom + self.height * (1.0 - from_back / self.depth.max(1.0)))
    }
}

/// Where a person stands: `z` is at their feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Downward speed, in mm/s.
    falling: f64,
}

pub struct World {
    building: Building,
    blocks: Vec<Block>,
    ladders: Vec<Slope>,
    ground: f64,
}

impl World {
    /// Doors are open; windows are not.
    pub fn new(cabin: &Cabin) -> Self {
        let view = View {
            roof: false,
            lofts: true,
            cut: None,
            open_doors: true,
        };
        let mut ladders = Vec::new();
        let mut blocks = Vec::new();
        for (_, f) in cabin.furniture() {
            if f.kind == FurnitureKind::Ladder {
                ladders.push(Slope {
                    rect: f.rect(),
                    quarter_turns: f.quarter_turns,
                    depth: f64::from(f.depth),
                    bottom: f64::from(f.z),
                    height: f64::from(f.height),
                });
            }
        }
        for solid in solids(cabin, view) {
            let part = solid.item.and_then(|id| cabin.get(id));
            if !matches!(part, Some(Element::Furniture(f)) if f.kind == FurnitureKind::Ladder) {
                blocks.push(block(&solid, part));
            }
        }
        Self {
            building: cabin.building.clone(),
            blocks,
            ladders,
            ground: -f64::from(cabin.building.floor_thickness),
        }
    }

    /// The height of what is under the feet, for a person whose feet are at `z`.
    fn footing(&self, x: f64, y: f64, z: f64) -> f64 {
        let reach = |top: f64, step: bool| top <= if step { z + STEP } else { z + 1.0 };
        let blocks = self
            .blocks
            .iter()
            .filter(|b| (b.floor || reach(b.top, b.step)) && b.within(x, y, SLIM))
            .map(|b| b.top);
        let ladders = self.ladders.iter().filter_map(|l| l.at(x, y));
        blocks
            .chain(ladders.filter(|top| reach(*top, true)))
            .fold(self.ground, f64::max)
    }

    /// The free height above the feet.
    pub fn headroom(&self, x: f64, y: f64, z: f64) -> f64 {
        let b = &self.building;
        let over = x >= 0.0 && y >= 0.0 && x <= f64::from(b.width) && y <= f64::from(b.depth);
        let roof = if over {
            b.roof_height(x, y) - z
        } else {
            f64::MAX
        };
        self.blocks
            .iter()
            .filter(|b| b.bottom > z + 1.0 && b.top > z + STEP && b.within(x, y, SLIM))
            .map(|b| b.bottom - z)
            .fold(roof, f64::min)
    }

    fn blocked(&self, x: f64, y: f64, z: f64) -> bool {
        let far = |v: f64, size: Mm| v < -YARD || v > f64::from(size) + YARD;
        far(x, self.building.width)
            || far(y, self.building.depth)
            || self.headroom(x, y, z) < LEAST_ON_LOFT
            || self.blocks.iter().any(|b| {
                let over_it = b.floor || b.top <= if b.step { z + STEP } else { z + 1.0 };
                !over_it && b.bottom - z < b.under && b.within(x, y, b.margin)
            })
            || self.ladders.iter().any(|l| {
                l.at(x, y)
                    .is_some_and(|top| top > z + STEP && l.bottom < z + STEP)
            })
    }

    /// Walks by this much, along the walls if they are in the way. Returns how far it got.
    pub fn walk(&self, person: &mut Person, dx: f64, dy: f64) -> f64 {
        let start = *person;
        // Steps so short that nothing is stepped through, nor a stair missed.
        let count = (dx.hypot(dy) / 20.0).ceil().max(1.0);
        let (sx, sy) = (dx / count, dy / count);
        for _ in 0..count as usize {
            // Somebody may have moved a wall or a bed onto them: they may walk out of it.
            let stuck = self.blocked(person.x, person.y, person.z);
            for (mx, my) in [(sx, sy), (sx, 0.0), (0.0, sy)] {
                if mx == 0.0 && my == 0.0 {
                    continue;
                }
                let (x, y) = (person.x + mx, person.y + my);
                let under = self.footing(x, y, person.z);
                // Down a step at once, but over an edge one falls.
                let z = if person.z - under > STEP || person.falling > 0.0 {
                    person.z.max(under)
                } else {
                    under
                };
                if stuck || !self.blocked(x, y, z) {
                    (person.x, person.y, person.z) = (x, y, z);
                    break;
                }
            }
        }
        (person.x - start.x).hypot(person.y - start.y)
    }

    /// Lets a person fall if there is nothing under them. Returns whether they are in the air.
    pub fn fall(&self, person: &mut Person, seconds: f64) -> bool {
        let under = self.footing(person.x, person.y, person.z);
        if person.z <= under + 0.5 {
            (person.z, person.falling) = (under, 0.0);
            return false;
        }
        person.falling += 9810.0 * seconds;
        person.z = (person.z - person.falling * seconds).max(under);
        true
    }

    /// Climbing a ladder is slow going.
    pub fn on_ladder(&self, person: &Person) -> bool {
        self.ladders
            .iter()
            .filter_map(|l| l.at(person.x, person.y))
            .any(|top| (top - person.z).abs() < STEP)
    }

    /// How high the eyes are above the feet, stooping if they must.
    pub fn eyes(&self, person: &Person) -> f64 {
        let room = self.headroom(person.x, person.y, person.z);
        (room - ABOVE_EYES).clamp(250.0, EYES)
    }

    /// Inside the first outer door, looking in, or else the nearest free spot to it. The angle is
    /// clockwise from north. `None` if there is no room to stand.
    pub fn entrance(&self, cabin: &Cabin) -> Option<(Person, f64)> {
        let b = &self.building;
        let (w, d) = (f64::from(b.width), f64::from(b.depth));
        let inside = f64::from(b.wall_thickness) + 500.0;
        let door = cabin.openings().find_map(|(_, o)| {
            let along = f64::from(o.offset) + f64::from(o.width) / 2.0;
            if o.kind == OpeningKind::Window {
                return None;
            }
            match o.wall {
                WallRef::North => Some((along, inside, 180.0)),
                WallRef::South => Some((along, d - inside, 0.0)),
                WallRef::West => Some((inside, along, 90.0)),
                WallRef::East => Some((w - inside, along, 270.0)),
                WallRef::Partition(_) => None,
            }
        });
        let (x, y, angle) = door.unwrap_or((w / 2.0, d / 2.0, 0.0));
        let inner = b.inner();
        let mut places = vec![(x, y)];
        for gx in (inner.x0..inner.x1).step_by(100) {
            for gy in (inner.y0..inner.y1).step_by(100) {
                places.push((f64::from(gx), f64::from(gy)));
            }
        }
        let far = |p: &(f64, f64)| (p.0 - x).hypot(p.1 - y);
        places.sort_by(|a, b| far(a).total_cmp(&far(b)));
        let free = |least: f64| {
            places.iter().find(|(x, y)| {
                self.footing(*x, *y, 0.0) == 0.0
                    && !self.blocked(*x, *y, 0.0)
                    && self.headroom(*x, *y, 0.0) >= least
            })
        };
        let (x, y) = *free(EYES + ABOVE_EYES).or_else(|| free(0.0))?;
        let person = Person {
            x,
            y,
            z: 0.0,
            falling: 0.0,
        };
        Some((person, f64::to_radians(angle)))
    }
}

fn block(solid: &Solid, part: Option<&Element>) -> Block {
    let c = &solid.corners;
    let (low, high) = (c[..4].iter(), c[4..].iter());
    let bottom = low.map(|p| p[2]).fold(f64::MAX, f64::min);
    let top = high.map(|p| p[2]).fold(f64::MIN, f64::max);
    let (mut margin, mut under, mut step) = (BODY, LEAST_ROOM, false);
    match part {
        Some(Element::Loft(_)) => {
            margin = SLIM;
            if solid.material == Material::Loft {
                (under, step) = (LEAST_ON_LOFT, true);
            }
        }
        Some(Element::Furniture(f)) if f.kind == FurnitureKind::StairChest => {
            (margin, step) = (SLIM, true);
        }
        // Low things are stepped on, but no sofa's back or table is reached by way of its seat.
        Some(Element::Furniture(f)) => step = top - f64::from(f.z) <= STEP,
        _ => {}
    }
    Block {
        min: [c[0][0], c[0][1]],
        max: [c[2][0], c[2][1]],
        bottom,
        top,
        margin,
        under,
        step,
        floor: solid.material == Material::Floor,
    }
}
