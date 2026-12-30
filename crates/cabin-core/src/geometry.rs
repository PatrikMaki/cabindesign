//! The cabin as solid blocks with six flat sides, for any 3D view.

use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    OuterWall,
    InnerWall,
    Floor,
    Loft,
    Roof,
    /// The boards under the roof.
    Ceiling,
    Glass,
    Door,
    Wood,
    DarkWood,
    Textile,
    Bedding,
    Tatami,
    Metal,
    Ceramic,
    /// Marks a cooking stove, the one thing the design should not have.
    Alert,
}

/// Four corners from below (north-west, north-east, south-east, south-west), then the four above
/// them. In millimetres: x east, y south, z up.
#[derive(Clone, Debug)]
pub struct Solid {
    pub corners: [[f64; 3]; 8],
    pub material: Material,
    /// The part it belongs to; `None` for the shell.
    pub item: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub roof: bool,
    pub lofts: bool,
    /// Walls are cut at this height, to see in.
    pub cut: Option<Mm>,
    /// Doorways are empty, to walk through.
    pub open_doors: bool,
}

struct Builder<'a> {
    cabin: &'a Cabin,
    solids: Vec<Solid>,
    open_doors: bool,
}

impl Builder<'_> {
    fn solid(&mut self, r: Rect, bottom: [f64; 4], top: [f64; 4], m: Material, item: Option<Id>) {
        if r.x1 <= r.x0 || r.y1 <= r.y0 || (0..4).all(|i| top[i] - bottom[i] < 0.5) {
            return;
        }
        let xy = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
        let mut corners = [[0.0; 3]; 8];
        for (i, (x, y)) in xy.into_iter().enumerate() {
            corners[i] = [f64::from(x), f64::from(y), bottom[i]];
            corners[i + 4] = [f64::from(x), f64::from(y), top[i].max(bottom[i])];
        }
        self.solids.push(Solid {
            corners,
            material: m,
            item,
        });
    }

    fn block(&mut self, r: Rect, z0: Mm, z1: Mm, m: Material, item: Option<Id>) {
        self.solid(r, [f64::from(z0); 4], [f64::from(z1); 4], m, item);
    }

    fn wall(&mut self, wall: WallRef, cut: Option<Mm>) {
        let Some(shape) = self.cabin.wall(wall) else {
            return;
        };
        let b = &self.cabin.building;
        let (material, item) = match wall {
            WallRef::Partition(id) => (Material::InnerWall, Some(id)),
            _ => (Material::OuterWall, None),
        };
        // The east and west walls stand between the north and south ones.
        let (start, end) = match wall {
            WallRef::East | WallRef::West => (b.wall_thickness, shape.length() - b.wall_thickness),
            _ => (0, shape.length()),
        };
        let limit = shape.height.unwrap_or(Mm::MAX).min(cut.unwrap_or(Mm::MAX));
        let openings: Vec<(Id, Opening)> = self
            .cabin
            .openings()
            .filter(|(_, o)| o.wall == wall)
            .map(|(id, o)| (id, o.clone()))
            .collect();
        // Cut the wall into upright strips at every opening's edge and at the ridge.
        let mut cuts = vec![start, end];
        for (_, o) in &openings {
            cuts.extend([o.offset, o.offset + o.width]);
        }
        if b.roof.kind == RoofKind::Gable && shape.north_south == b.roof.ridge_east_west {
            let from = if shape.north_south {
                shape.rect.y0
            } else {
                shape.rect.x0
            };
            cuts.push(b.span() / 2 - from);
        }
        cuts.retain(|c| (start..=end).contains(c));
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let r = shape.slice(pair[0], pair[1]);
            let top = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|(x, y)| {
                self.cabin
                    .building
                    .roof_height(f64::from(x), f64::from(y))
                    .min(f64::from(limit))
            });
            let mut holes: Vec<&(Id, Opening)> = openings
                .iter()
                .filter(|(_, o)| o.offset <= pair[0] && o.offset + o.width >= pair[1])
                .collect();
            holes.sort_by_key(|(_, o)| o.sill);
            let mut z = 0;
            for (id, o) in holes {
                if o.sill > z {
                    let sill = top.map(|t| t.min(f64::from(o.sill)));
                    self.solid(r, [f64::from(z); 4], sill, material, item);
                }
                // The leaf or the pane, thinner than the wall and in its middle.
                let (thin, m) = match o.kind {
                    OpeningKind::Window => (30, Material::Glass),
                    _ => (50, Material::Door),
                };
                let mut leaf = r;
                if shape.north_south {
                    leaf.x0 = (r.x0 + r.x1 - thin) / 2;
                    leaf.x1 = leaf.x0 + thin;
                } else {
                    leaf.y0 = (r.y0 + r.y1 - thin) / 2;
                    leaf.y1 = leaf.y0 + thin;
                }
                let head = top.map(|t| t.min(f64::from(o.sill + o.height)));
                if m == Material::Glass || !self.open_doors {
                    self.solid(leaf, [f64::from(o.sill); 4], head, m, Some(*id));
                }
                z = z.max(o.sill + o.height);
            }
            self.solid(r, [f64::from(z); 4], top, material, item);
        }
    }

    /// Uprights with gaps of 100 mm at most under a rail, as far as the roof lets them.
    fn railing(&mut self, id: Id, loft: &Loft) {
        const POST: Mm = 30;
        let top = loft.level + loft.railing;
        if loft.railing < 100 {
            return;
        }
        for run in open_sides(self.cabin, loft) {
            let north_south = run.depth() > run.width();
            let length = run.width().max(run.depth());
            let count = (length + 129) / 130;
            for n in 0..count {
                let (from, to) = (length * n / count, length * (n + 1) / count);
                let part = |from, to| match north_south {
                    true => Rect::sized(run.x0, run.y0 + from, run.width(), to - from),
                    false => Rect::sized(run.x0 + from, run.y0, to - from, run.depth()),
                };
                let whole = part(from, to);
                let b = &self.cabin.building;
                let roof = [(whole.x0, whole.y0), (whole.x1, whole.y1)]
                    .map(|(x, y)| b.roof_height(f64::from(x), f64::from(y)))
                    .into_iter()
                    .fold(f64::MAX, f64::min);
                let post = part(from, (from + POST).min(to));
                let under = f64::from(top - 40).min(roof) as Mm;
                self.block(post, loft.level, under, Material::DarkWood, Some(id));
                if f64::from(top) <= roof {
                    self.block(whole, top - 40, top, Material::DarkWood, Some(id));
                }
            }
        }
    }

    fn roof(&mut self) {
        let b = &self.cabin.building;
        let o = b.roof.overhang;
        let full = Rect {
            x0: -o,
            y0: -o,
            x1: b.width + o,
            y1: b.depth + o,
        };
        let middle = b.span() / 2;
        let slabs = match (b.roof.kind, b.roof.ridge_east_west) {
            (RoofKind::Shed, _) => vec![full],
            (RoofKind::Gable, true) => {
                vec![Rect { y1: middle, ..full }, Rect { y0: middle, ..full }]
            }
            (RoofKind::Gable, false) => {
                vec![Rect { x1: middle, ..full }, Rect { x0: middle, ..full }]
            }
        };
        let upright = f64::from(b.roof.thickness) / b.roof.pitch_deg.to_radians().cos();
        for r in slabs {
            let low = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]
                .map(|(x, y)| self.cabin.building.roof_height(f64::from(x), f64::from(y)));
            let boards = low.map(|z| z + upright.min(20.0));
            self.solid(r, low, boards, Material::Ceiling, None);
            self.solid(r, boards, low.map(|z| z + upright), Material::Roof, None);
        }
    }

    fn furniture(&mut self, id: Id, f: &Furniture) {
        use FurnitureKind as K;
        use Material as M;
        let (w, d, h) = (f.width, f.depth, f.height);
        // Boxes in the piece's own frame: its back is at y = 0.
        let mut parts: Vec<([Mm; 6], M)> = Vec::new();
        let mut add = |x0, y0, z0, x1, y1, z1, m| parts.push(([x0, y0, z0, x1, y1, z1], m));
        match f.kind {
            K::Futon => {
                add(0, 0, 0, w, d, h * 2 / 3, M::Bedding);
                add(0, d / 4, h * 2 / 3, w, d, h, M::Textile);
                add(w / 10, 50, h * 2 / 3, w * 9 / 10, d / 5, h, M::Bedding);
            }
            K::Bed => {
                add(0, 0, 0, w, d, h / 2, M::Wood);
                add(20, 20, h / 2, w - 20, d - 20, h * 9 / 10, M::Bedding);
                add(20, d / 4, h * 9 / 10, w - 20, d - 20, h, M::Textile);
            }
            K::Sofa => {
                let arm = w / 10;
                add(0, 0, 0, w, d / 4, h, M::Textile);
                add(0, d / 4, 0, arm, d, h * 7 / 10, M::Textile);
                add(w - arm, d / 4, 0, w, d, h * 7 / 10, M::Textile);
                add(arm, d / 4, 0, w - arm, d, h / 2, M::Bedding);
            }
            K::Table | K::LowTable => {
                let leg = 50.min(w / 4).min(d / 4);
                let under = h - 40.min(h / 2);
                add(0, 0, under, w, d, h, M::Wood);
                for (x, y) in [(0, 0), (w - leg, 0), (0, d - leg), (w - leg, d - leg)] {
                    add(x, y, 0, x + leg, y + leg, under, M::DarkWood);
                }
            }
            K::Chair => {
                let leg = 40.min(w / 4).min(d / 4);
                let seat = h / 2;
                add(0, 0, seat - 40.min(seat / 2), w, d, seat, M::Wood);
                add(0, 0, seat, w, leg, h, M::Wood);
                for (x, y) in [(0, 0), (w - leg, 0), (0, d - leg), (w - leg, d - leg)] {
                    add(
                        x,
                        y,
                        0,
                        x + leg,
                        y + leg,
                        seat - 40.min(seat / 2),
                        M::DarkWood,
                    );
                }
            }
            K::Cabinet => {
                add(0, 0, 0, w, d - 20.min(d / 2), h, M::Wood);
                let y = d - 20.min(d / 2);
                add(5, y, 5, w / 2 - 5, d, h - 5, M::DarkWood);
                add(w / 2 + 5, y, 5, w - 5, d, h - 5, M::DarkWood);
            }
            K::Shelf => {
                let side = 30.min(w / 4);
                add(0, 0, 0, side, d, h, M::Wood);
                add(w - side, 0, 0, w, d, h, M::Wood);
                for n in 0..5 {
                    let z = (h - 30) * n / 4;
                    add(side, 0, z, w - side, d, z + 30, M::Wood);
                }
            }
            K::TatamiPlatform => {
                add(0, 0, 0, w, d, h * 7 / 8, M::Wood);
                add(10, 10, h * 7 / 8, w / 2 - 5, d - 10, h, M::Tatami);
                add(w / 2 + 5, 10, h * 7 / 8, w - 10, d - 10, h, M::Tatami);
            }
            K::StairChest => {
                // Each step is the top of a cupboard. They rise to the east.
                let steps = stair_steps(h);
                for n in 0..steps {
                    let (x0, x1) = (w * n / steps, w * (n + 1) / steps);
                    let z = h * (n + 1) / steps;
                    let m = if n % 2 == 0 { M::Wood } else { M::DarkWood };
                    add(x0, 0, 0, x1, d, z, m);
                }
            }
            K::Ladder => {
                // It leans on its back edge.
                let rail = 40.min(w / 4);
                let rungs = (h / 280).max(2);
                for n in 0..rungs {
                    let foot = (d - 60).max(0) * (rungs - 1 - n) / (rungs - 1);
                    let (z0, z1) = (h * n / rungs, h * (n + 1) / rungs);
                    let back = foot + 60.min(d);
                    add(0, foot, z0, rail, back, z1, M::Wood);
                    add(w - rail, foot, z0, w, back, z1, M::Wood);
                    add(rail, foot, z1 - 40, w - rail, back, z1, M::DarkWood);
                }
            }
            K::KitchenCounter => {
                let top = h - 40.min(h / 2);
                add(0, 0, 0, w, d - 20.min(d / 2), top, M::Wood);
                add(0, 0, top, w, d, h, M::DarkWood);
                // The sink
                add(w / 10, d / 5, h, w * 4 / 10, d * 4 / 5, h + 8, M::Metal);
            }
            K::CookingStove => {
                add(0, 0, 0, w, d, h - 20.min(h / 2), M::Ceramic);
                add(0, 0, h - 20.min(h / 2), w, d, h, M::Alert);
            }
            K::WoodStove | K::SaunaStove => {
                add(0, 0, h / 6, w, d, h, M::Metal);
                add(w / 8, d / 8, 0, w * 7 / 8, d * 7 / 8, h / 6, M::Metal);
                if f.kind == K::WoodStove {
                    add(w / 5, d, h * 2 / 5, w * 4 / 5, d + 10, h * 4 / 5, M::Glass);
                } else {
                    add(
                        w / 10,
                        d / 10,
                        h,
                        w * 9 / 10,
                        d * 9 / 10,
                        h + 80,
                        M::Ceramic,
                    );
                }
            }
            K::Toilet => {
                add(0, 0, 0, w, d / 3, h, M::Ceramic);
                add(w / 12, d / 3, 0, w * 11 / 12, d, h / 2, M::Ceramic);
            }
            K::Shower => {
                add(0, 0, 0, w, d, 40.min(h), M::Ceramic);
                add(w / 2 - 15, 0, 40.min(h), w / 2 + 15, 30.min(d), h, M::Metal);
                add(
                    w / 2 - 80,
                    0,
                    h - 30.min(h),
                    w / 2 + 80,
                    250.min(d),
                    h,
                    M::Metal,
                );
            }
        }
        for ([x0, y0, z0, x1, y1, z1], m) in parts {
            let r = turned(Rect { x0, y0, x1, y1 }, w, d, f.quarter_turns);
            let r = Rect {
                x0: r.x0 + f.x,
                y0: r.y0 + f.y,
                x1: r.x1 + f.x,
                y1: r.y1 + f.y,
            };
            self.block(r, z0 + f.z, z1 + f.z, m, Some(id));
        }
        if f.kind.has_flue() {
            let r = f.rect();
            let (x, y) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
            let b = &self.cabin.building;
            let above = b.roof_height(f64::from(x), f64::from(y)) as Mm + b.roof.thickness + 800;
            let pipe = Rect::sized(x - 75, y - 75, 150, 150);
            self.block(pipe, f.z + h, above, M::Metal, Some(id));
        }
    }
}

/// The strips along a loft's edges where one could fall: not at an outer wall, nor where stairs
/// or a ladder come up.
pub fn open_sides(cabin: &Cabin, loft: &Loft) -> Vec<Rect> {
    const WIDE: Mm = 40;
    let (r, inner) = (loft.rect(), cabin.building.inner());
    let mut out = Vec::new();
    let sides = [
        (
            r.x0 > inner.x0 + 50,
            Rect {
                x1: r.x0 + WIDE,
                ..r
            },
            true,
        ),
        (
            r.x1 < inner.x1 - 50,
            Rect {
                x0: r.x1 - WIDE,
                ..r
            },
            true,
        ),
        (
            r.y0 > inner.y0 + 50,
            Rect {
                y1: r.y0 + WIDE,
                ..r
            },
            false,
        ),
        (
            r.y1 < inner.y1 - 50,
            Rect {
                y0: r.y1 - WIDE,
                ..r
            },
            false,
        ),
    ];
    for (_, strip, north_south) in sides.into_iter().filter(|s| s.0) {
        let near = Rect {
            x0: strip.x0 - 100,
            y0: strip.y0 - 100,
            x1: strip.x1 + 100,
            y1: strip.y1 + 100,
        };
        let span = |r: &Rect| {
            if north_south {
                (r.y0, r.y1)
            } else {
                (r.x0, r.x1)
            }
        };
        let mut gaps: Vec<(Mm, Mm)> = cabin
            .furniture()
            .filter(|(_, f)| f.kind.is_climb() && f.z < loft.level)
            .filter(|(_, f)| f.z + f.height >= loft.level - 300)
            .filter(|(_, f)| {
                // It comes up at this side, not merely past its corner.
                near.intersection(&f.rect())
                    .is_some_and(|i| span(&i).1 - span(&i).0 > 200)
            })
            .map(|(_, f)| span(&f.rect()))
            .collect();
        gaps.sort_unstable();
        let (mut at, end) = span(&strip);
        gaps.push((end, end));
        for (from, to) in gaps {
            let until = from.min(end);
            if until - at > 50 {
                out.push(match north_south {
                    true => Rect {
                        y0: at,
                        y1: until,
                        ..strip
                    },
                    false => Rect {
                        x0: at,
                        x1: until,
                        ..strip
                    },
                });
            }
            at = at.max(to);
        }
    }
    out
}

/// A rectangle inside a `w` by `d` piece, after clockwise quarter turns of the piece.
pub fn turned(r: Rect, w: Mm, d: Mm, quarter_turns: u8) -> Rect {
    match quarter_turns % 4 {
        0 => r,
        1 => Rect {
            x0: d - r.y1,
            y0: r.x0,
            x1: d - r.y0,
            y1: r.x1,
        },
        2 => Rect {
            x0: w - r.x1,
            y0: d - r.y1,
            x1: w - r.x0,
            y1: d - r.y0,
        },
        _ => Rect {
            x0: r.y0,
            y0: w - r.x1,
            x1: r.y1,
            y1: w - r.x0,
        },
    }
}

/// The number of steps in a stair chest of this height: at most 260 mm each.
pub fn stair_steps(height: Mm) -> Mm {
    (height + 259) / 260
}

pub fn solids(cabin: &Cabin, view: View) -> Vec<Solid> {
    let mut b = Builder {
        cabin,
        solids: Vec::new(),
        open_doors: view.open_doors,
    };
    let floor = cabin.building.floor_thickness.max(1);
    b.block(cabin.building.outer(), -floor, 0, Material::Floor, None);
    for wall in [WallRef::North, WallRef::South, WallRef::East, WallRef::West] {
        b.wall(wall, view.cut);
    }
    for item in &cabin.items {
        match &item.element {
            Element::Partition(_) => b.wall(WallRef::Partition(item.id), view.cut),
            Element::Loft(l) if view.lofts => {
                b.block(
                    l.rect(),
                    l.level - l.thickness,
                    l.level,
                    Material::Loft,
                    Some(item.id),
                );
                b.railing(item.id, l);
            }
            Element::Furniture(f) => {
                let on_loft = cabin
                    .lofts()
                    .any(|(_, l)| f.z >= l.level && l.rect().intersection(&f.rect()).is_some());
                if view.lofts || !on_loft {
                    b.furniture(item.id, f);
                }
            }
            _ => {}
        }
    }
    if view.roof {
        b.roof();
    }
    b.solids
}
