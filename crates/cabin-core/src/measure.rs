//! Areas and volume.

use crate::model::*;

/// Above this headroom a loft counts as floor area (Helsinki building control's loft guide,
/// November 2025).
pub const LOFT_COUNTED_HEADROOM: Mm = 1600;

#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    /// The footprint to the outer faces of the walls, in m².
    pub footprint: f64,
    /// The part of the lofts counted as floor area, in m².
    pub loft_counted: f64,
    /// Floor area (kerrosala): the two above together.
    pub floor_area: f64,
    /// The area inside the outer walls less the partitions, in m². Lofts are not in it.
    pub room_area: f64,
    pub loft_area: f64,
    /// The outer volume with the floor and roof structures, in m³.
    pub volume: f64,
    /// The highest point of the roof's underside, in mm.
    pub ridge_height: f64,
}

pub fn measure(c: &Cabin) -> Measures {
    let b = &c.building;
    let m2 = |mm2: i64| mm2 as f64 / 1e6;
    let footprint = m2(b.outer().area_mm2());
    let loft_counted = c.lofts().map(|(_, l)| counted_loft_area(b, l)).sum::<f64>();
    let inner = b.inner();
    let partitions: Vec<Rect> = c
        .partitions()
        .filter_map(|(_, p)| p.rect().intersection(&inner))
        .collect();
    let rise = f64::from(b.span()) * b.slope() / 1000.0;
    let (mean_rise, peak) = match b.roof.kind {
        RoofKind::Gable => (rise / 4.0, rise / 2.0),
        RoofKind::Shed => (rise / 2.0, rise),
    };
    let roof = f64::from(b.roof.thickness) / b.roof.pitch_deg.to_radians().cos();
    let structures = (f64::from(b.floor_thickness) + roof) / 1000.0;
    Measures {
        footprint,
        loft_counted,
        floor_area: footprint + loft_counted,
        room_area: m2(inner.area_mm2() - union_area(&partitions)),
        loft_area: c
            .lofts()
            .filter_map(|(_, l)| l.rect().intersection(&inner))
            .map(|r| m2(r.area_mm2()))
            .sum(),
        volume: footprint * (f64::from(b.wall_height) / 1000.0 + mean_rise + structures),
        ridge_height: f64::from(b.wall_height) + peak * 1000.0,
    }
}

/// The area covered by the rectangles, counting overlaps once.
fn union_area(rects: &[Rect]) -> i64 {
    let mut xs: Vec<Mm> = rects.iter().flat_map(|r| [r.x0, r.x1]).collect();
    xs.sort_unstable();
    xs.dedup();
    let mut area = 0;
    for pair in xs.windows(2) {
        let mut spans: Vec<(Mm, Mm)> = rects
            .iter()
            .filter(|r| r.x0 <= pair[0] && r.x1 >= pair[1])
            .map(|r| (r.y0, r.y1))
            .collect();
        spans.sort_unstable();
        let mut end = Mm::MIN;
        for (from, to) in spans {
            if to > end {
                area += i64::from(to - from.max(end)) * i64::from(pair[1] - pair[0]);
                end = to;
            }
        }
    }
    area
}

/// The loft's area with more than 1.6 m of headroom, in m². Where the loft reaches an outer wall
/// the area goes to the wall's outer face, as floor area does: the careful reading.
fn counted_loft_area(b: &Building, loft: &Loft) -> f64 {
    let (inner, outer) = (b.inner(), b.outer());
    let Some(mut r) = loft.rect().intersection(&inner) else {
        return 0.0;
    };
    for (edge, wall, face) in [
        (&mut r.x0, inner.x0, outer.x0),
        (&mut r.y0, inner.y0, outer.y0),
        (&mut r.x1, inner.x1, outer.x1),
        (&mut r.y1, inner.y1, outer.y1),
    ] {
        if (*edge - wall).abs() <= 50 {
            *edge = face;
        }
    }
    let (from, to, along) = if b.roof.ridge_east_west {
        (r.y0, r.y1, r.width())
    } else {
        (r.x0, r.x1, r.depth())
    };
    let span = f64::from(b.span());
    // How far from the eave the roof is 1.6 m above the loft.
    let missing = f64::from(loft.level + LOFT_COUNTED_HEADROOM - b.wall_height);
    let run = if missing < 0.0 {
        0.0
    } else if b.slope() < 1e-9 {
        return 0.0;
    } else {
        missing / b.slope()
    };
    let (high_from, high_to) = match b.roof.kind {
        RoofKind::Gable => (run, span - run),
        RoofKind::Shed => (0.0, span - run),
    };
    let across = (f64::from(to).min(high_to) - f64::from(from).max(high_from)).max(0.0);
    across * f64::from(along) / 1e6
}

/// The greatest headroom on a loft, in mm.
pub fn loft_headroom(b: &Building, loft: &Loft) -> f64 {
    let r = loft.rect();
    let (x0, x1) = (f64::from(r.x0), f64::from(r.x1));
    let (y0, y1) = (f64::from(r.y0), f64::from(r.y1));
    let middle = f64::from(b.span()) / 2.0;
    let (x, y) = if b.roof.ridge_east_west {
        (x0, middle.clamp(y0, y1))
    } else {
        (middle.clamp(x0, x1), y0)
    };
    [(x0, y0), (x1, y1), (x, y)]
        .into_iter()
        .map(|(x, y)| b.roof_height(x, y))
        .fold(f64::MIN, f64::max)
        - f64::from(loft.level)
}
