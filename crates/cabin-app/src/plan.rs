//! The 2D plan: drawing it, choosing parts and moving them.

use crate::editor::{Drag, Editor, clamp_into};
use bevy_egui::egui::{self, Align2, Color32, FontId, Pos2, Sense, Shape, Stroke, Vec2, pos2};
use cabin_core::{rules::Severity, *};

const SNAP: Mm = 50;
/// Parts closer than this to a wall or loft edge jump to it.
const MAGNET: Mm = 80;
const PAPER: Color32 = Color32::from_rgb(250, 248, 243);
const INK: Color32 = Color32::from_rgb(45, 42, 38);
const CHOSEN: Color32 = Color32::from_rgb(20, 110, 200);
const FAULT: Color32 = Color32::from_rgb(200, 60, 40);

/// From plan millimetres to the screen.
#[derive(Clone, Copy)]
pub struct Scale {
    origin: Pos2,
    per_mm: f32,
}

impl Scale {
    pub fn fit(area: egui::Rect, b: &Building) -> Self {
        let margin = 75.0;
        let room = (area.size() - Vec2::splat(2.0 * margin)).max(Vec2::splat(20.0));
        let per_mm = (room.x / b.width as f32).min(room.y / b.depth as f32);
        let size = Vec2::new(b.width as f32, b.depth as f32) * per_mm;
        Self {
            origin: area.center() - size / 2.0,
            per_mm,
        }
    }
    pub fn to_screen(self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, y) * self.per_mm
    }
    fn to_plan(self, p: Pos2) -> [f32; 2] {
        let v = (p - self.origin) / self.per_mm;
        [v.x, v.y]
    }
    fn rect(self, r: Rect) -> egui::Rect {
        egui::Rect::from_min_max(
            self.to_screen(r.x0 as f32, r.y0 as f32),
            self.to_screen(r.x1 as f32, r.y1 as f32),
        )
    }
}

/// Where a part is on the plan.
fn footprint(c: &Cabin, e: &Element) -> Option<Rect> {
    Some(match e {
        Element::Partition(p) => p.rect(),
        Element::Loft(l) => l.rect(),
        Element::Furniture(f) => f.rect(),
        Element::Opening(o) => c.wall(o.wall)?.slice(o.offset, o.offset + o.width),
    })
}

/// The part under a point: openings first, then what stands highest, and lofts last.
fn part_at(c: &Cabin, scale: Scale, at: Pos2, show_lofts: bool) -> Option<Id> {
    c.items
        .iter()
        .filter_map(|i| {
            let mut r = scale.rect(footprint(c, &i.element)?);
            let rank = match &i.element {
                Element::Opening(_) => 1_000_000,
                Element::Partition(_) => 900_000,
                Element::Furniture(f) => {
                    if !show_lofts && f.z >= 1500 {
                        return None;
                    }
                    f.z + 1
                }
                Element::Loft(_) if show_lofts => 0,
                Element::Loft(_) => return None,
            };
            if rank >= 900_000 {
                r = r.expand(4.0);
            }
            r.contains(at).then_some((rank, i.id))
        })
        .max()
        .map(|(_, id)| id)
}

fn snap(v: f32) -> Mm {
    (v / SNAP as f32).round() as Mm * SNAP
}

/// Moves `r` onto the nearest of the edges, if one is close.
fn magnet(from: Mm, size: Mm, edges: &[Mm]) -> Mm {
    edges
        .iter()
        .flat_map(|e| [e - from, e - (from + size)])
        .filter(|d| d.abs() <= MAGNET)
        .min_by_key(|d| d.abs())
        .map_or(from, |d| from + d)
}

fn moved(c: &Cabin, drag: &Drag, to: [f32; 2]) -> Element {
    let by = [to[0] - drag.from[0], to[1] - drag.from[1]];
    let inner = c.building.inner();
    let mut xs = vec![inner.x0, inner.x1];
    let mut ys = vec![inner.y0, inner.y1];
    for i in c.items.iter().filter(|i| i.id != drag.id) {
        let r = match &i.element {
            Element::Partition(p) => p.rect(),
            Element::Loft(l) => l.rect(),
            _ => continue,
        };
        xs.extend([r.x0, r.x1]);
        ys.extend([r.y0, r.y1]);
    }
    let place = |r: Rect| {
        let x = magnet(snap(r.x0 as f32 + by[0]), r.width(), &xs);
        let y = magnet(snap(r.y0 as f32 + by[1]), r.depth(), &ys);
        clamp_into(Rect::sized(x, y, r.width(), r.depth()), inner)
    };
    let mut element = drag.start.clone();
    match &mut element {
        Element::Partition(p) => (p.x, p.y) = place(p.rect()),
        Element::Loft(l) => (l.x, l.y) = place(l.rect()),
        Element::Furniture(f) => (f.x, f.y) = place(f.rect()),
        Element::Opening(o) => {
            // An opening in an outer wall may be carried to another one.
            let mut along = None;
            if !matches!(o.wall, WallRef::Partition(_)) {
                let (w, d) = (c.building.width as f32, c.building.depth as f32);
                let near = [
                    (WallRef::North, to[1].abs()),
                    (WallRef::South, (d - to[1]).abs()),
                    (WallRef::West, to[0].abs()),
                    (WallRef::East, (w - to[0]).abs()),
                ];
                let nearest = near.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                let own = near.iter().find(|n| n.0 == o.wall).unwrap();
                if nearest.0 != o.wall && nearest.1 + 300.0 < own.1 {
                    let half = o.width as f32 / 2.0;
                    let north_south = matches!(nearest.0, WallRef::West | WallRef::East);
                    along = Some(if north_south { to[1] } else { to[0] } - half);
                    o.wall = nearest.0;
                }
            }
            if let Some(wall) = c.wall(o.wall) {
                let corner = match o.wall {
                    WallRef::Partition(_) => 0,
                    _ => c.building.wall_thickness,
                };
                let by = if wall.north_south { by[1] } else { by[0] };
                let offset = snap(along.unwrap_or(o.offset as f32 + by));
                o.offset = offset.min(wall.length() - corner - o.width).max(corner);
            }
        }
    }
    element
}

pub fn plan_ui(ui: &mut egui::Ui, ed: &mut Editor) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let scale = Scale::fit(response.rect, &ed.cabin().building);

    if (response.drag_started() || response.clicked())
        && let Some(at) = ui
            .input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())
    {
        ed.selected = part_at(ed.cabin(), scale, at, ed.show_lofts);
        if response.drag_started()
            && let Some((id, start)) = ed.selected_element()
        {
            ed.drag = Some(Drag {
                id,
                start,
                from: scale.to_plan(at),
            });
        }
    }
    if response.dragged()
        && let (Some(drag), Some(at)) = (&ed.drag, response.interact_pointer_pos())
    {
        let (id, element) = (drag.id, moved(ed.cabin(), drag, scale.to_plan(at)));
        ed.update(id, element);
    }
    if !response.dragged() {
        ed.drag = None;
    }
    if response.hovered() && part_at_pointer(ui, ed, scale).is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let faulty: Vec<Id> = ed
        .report()
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::Design)
        .flat_map(|f| f.items.clone())
        .collect();
    draw(&painter, response.rect, scale, ed, &faulty);
    if let Some(walk) = &ed.walk {
        let at = scale.to_screen(walk.person.x as f32, walk.person.y as f32);
        let (sin, cos) = (walk.angle as f32).sin_cos();
        let (ahead, side) = (egui::vec2(sin, -cos), egui::vec2(cos, sin));
        let tip = |f: f32, s: f32| at + ahead * f + side * s;
        let nose = vec![tip(20.0, 0.0), tip(5.0, 7.0), tip(5.0, -7.0)];
        painter.add(egui::Shape::convex_polygon(nose, CHOSEN, Stroke::NONE));
        painter.circle(at, 8.0, CHOSEN, Stroke::new(2.0_f32, Color32::WHITE));
    }
}

fn part_at_pointer(ui: &egui::Ui, ed: &Editor, scale: Scale) -> Option<Id> {
    let at = ui.input(|i| i.pointer.hover_pos())?;
    part_at(ed.cabin(), scale, at, ed.show_lofts)
}

fn draw(p: &egui::Painter, area: egui::Rect, s: Scale, ed: &Editor, faulty: &[Id]) {
    let c = ed.cabin();
    let b = &c.building;
    let lang = ed.lang;
    p.rect_filled(area, 0.0, PAPER);
    grid(p, area, s);
    let thin = Stroke::new(1.0_f32, INK);
    let line = |id: Id| {
        if ed.selected == Some(id) {
            Stroke::new(2.5_f32, CHOSEN)
        } else if faulty.contains(&id) {
            Stroke::new(2.0_f32, FAULT)
        } else {
            thin
        }
    };
    let box_at = |r: egui::Rect, fill: Color32, stroke: Stroke| {
        p.rect(r, 1.0, fill, stroke, egui::StrokeKind::Inside);
    };

    box_at(s.rect(b.outer()), Color32::from_rgb(92, 84, 76), thin);
    box_at(s.rect(b.inner()), Color32::from_rgb(255, 254, 250), thin);

    let mut furniture: Vec<_> = c.furniture().collect();
    furniture.sort_by_key(|(_, f)| f.z);
    let on_loft = |f: &Furniture| f.z >= 1500;
    for (id, f) in furniture.iter().filter(|(_, f)| !on_loft(f)) {
        draw_furniture(p, s, f, line(*id), lang);
    }
    for (id, w) in c.partitions() {
        box_at(s.rect(w.rect()), Color32::from_rgb(150, 140, 128), line(id));
    }
    for (id, o) in c.openings() {
        if let Some(wall) = c.wall(o.wall) {
            draw_opening(p, s, b, o, &wall, line(id));
        }
    }
    if ed.show_lofts {
        for (id, l) in c.lofts() {
            let r = s.rect(l.rect());
            p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(214, 160, 70, 38));
            let stroke = match line(id) {
                l if l == thin => Stroke::new(1.5_f32, Color32::from_rgb(170, 110, 30)),
                l => l,
            };
            let points = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            p.extend(Shape::dashed_line(&points, stroke, 8.0, 5.0));
            p.text(
                r.right_bottom() - Vec2::new(5.0, 4.0),
                Align2::RIGHT_BOTTOM,
                format!("{} +{}", lang.pick("Parvi", "Loft"), l.level),
                FontId::proportional(12.0),
                Color32::from_rgb(140, 85, 15),
            );
        }
        for (id, f) in furniture.iter().filter(|(_, f)| on_loft(f)) {
            draw_furniture(p, s, f, line(*id), lang);
        }
    }

    // The outer sizes, and the chosen part's distances to the walls.
    let outer = s.rect(b.outer());
    dimension(
        p,
        outer.left_top() - Vec2::Y * 28.0,
        outer.right_top() - Vec2::Y * 28.0,
        b.width,
        INK,
    );
    dimension(
        p,
        outer.left_top() - Vec2::X * 28.0,
        outer.left_bottom() - Vec2::X * 28.0,
        b.depth,
        INK,
    );
    if let Some((_, e)) = ed.selected_element()
        && let Some(r) = footprint(c, &e)
    {
        let inner = b.inner();
        let (cx, cy) = ((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
        let at = |x: Mm, y: f32| s.to_screen(x as f32, y);
        if !matches!(e, Element::Opening(_)) {
            for (from, to) in [(inner.x0, r.x0), (r.x1, inner.x1)] {
                if to - from > 0 {
                    dimension(p, at(from, cy), at(to, cy), to - from, CHOSEN);
                }
            }
            for (from, to) in [(inner.y0, r.y0), (r.y1, inner.y1)] {
                if to - from > 0 {
                    let (a, z) = (s.to_screen(cx, from as f32), s.to_screen(cx, to as f32));
                    dimension(p, a, z, to - from, CHOSEN);
                }
            }
        }
        dimension(
            p,
            pos2(s.rect(r).left(), outer.bottom() + 24.0),
            pos2(s.rect(r).right(), outer.bottom() + 24.0),
            r.width(),
            CHOSEN,
        );
        dimension(
            p,
            pos2(outer.right() + 24.0, s.rect(r).top()),
            pos2(outer.right() + 24.0, s.rect(r).bottom()),
            r.depth(),
            CHOSEN,
        );
    }
    // North
    let n = area.right_top() + Vec2::new(-26.0, 38.0);
    p.arrow(n, Vec2::new(0.0, -22.0), Stroke::new(1.5_f32, INK));
    p.text(
        n + Vec2::Y * 9.0,
        Align2::CENTER_CENTER,
        lang.pick("P", "N"),
        FontId::proportional(13.0),
        INK,
    );
}

fn grid(p: &egui::Painter, area: egui::Rect, s: Scale) {
    let [x0, y0] = s.to_plan(area.min);
    let [x1, y1] = s.to_plan(area.max);
    let step = 500;
    for n in (x0 / step as f32).ceil() as i32..=(x1 / step as f32) as i32 {
        let x = s.to_screen((n * step) as f32, 0.0).x;
        p.vline(x, area.y_range(), grid_line(n));
    }
    for n in (y0 / step as f32).ceil() as i32..=(y1 / step as f32) as i32 {
        let y = s.to_screen(0.0, (n * step) as f32).y;
        p.hline(area.x_range(), y, grid_line(n));
    }
}

fn grid_line(n: i32) -> Stroke {
    let shade = if n % 2 == 0 { 222 } else { 236 };
    Stroke::new(1.0_f32, Color32::from_rgb(shade, shade, shade - 6))
}

fn dimension(p: &egui::Painter, from: Pos2, to: Pos2, mm: Mm, color: Color32) {
    let stroke = Stroke::new(1.0_f32, color);
    let along = (to - from).normalized();
    let across = Vec2::new(-along.y, along.x) * 4.0;
    p.line_segment([from, to], stroke);
    for end in [from, to] {
        p.line_segment([end - across, end + across], stroke);
    }
    let text = p.layout_no_wrap(mm.to_string(), FontId::proportional(12.0), color);
    let at = from + (to - from) / 2.0;
    let r = egui::Rect::from_center_size(at, text.size() + Vec2::new(4.0, 0.0));
    p.rect_filled(r, 2.0, PAPER.gamma_multiply(0.92));
    p.galley(at - text.size() / 2.0, text, color);
}

fn draw_opening(
    p: &egui::Painter,
    s: Scale,
    b: &Building,
    o: &Opening,
    wall: &WallShape,
    stroke: Stroke,
) {
    let r = s.rect(wall.slice(o.offset, o.offset + o.width));
    p.rect(r, 0.0, PAPER, stroke, egui::StrokeKind::Inside);
    let (start, end) = if wall.north_south {
        (r.center_top(), r.center_bottom())
    } else {
        (r.left_center(), r.right_center())
    };
    match o.kind {
        OpeningKind::Window => {
            p.line_segment(
                [start, end],
                Stroke::new(3.0_f32, Color32::from_rgb(95, 160, 205)),
            );
        }
        OpeningKind::SlidingDoor => {
            let along = end - start;
            let side = Vec2::new(along.y, along.x).normalized() * 2.5;
            let leaf = Stroke::new(2.0_f32, INK);
            p.line_segment([start + side, start + along * 0.55 + side], leaf);
            p.line_segment([start + along * 0.45 - side, end - side], leaf);
        }
        OpeningKind::Door => {
            // It opens outwards from an outer wall, and to the east or south from a partition.
            let out = match (wall.north_south, wall.rect.x0 == 0, wall.rect.y0 == 0) {
                (true, true, _) => -Vec2::X,
                (true, false, _) => Vec2::X,
                (false, _, true) => -Vec2::Y,
                (false, _, false) => Vec2::Y,
            };
            let hinge = start + out * (b.wall_thickness.min(200) as f32 / 2.0 * s.per_mm);
            let along = end - start;
            let tip = hinge + out * along.length();
            p.line_segment([hinge, tip], Stroke::new(2.0_f32, stroke.color));
            let arc: Vec<Pos2> = (0..=16)
                .map(|n| {
                    let a = std::f32::consts::FRAC_PI_2 * n as f32 / 16.0;
                    hinge + along * a.cos() + out * along.length() * a.sin()
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(1.0_f32, stroke.color)));
        }
    }
}

fn draw_furniture(p: &egui::Painter, s: Scale, f: &Furniture, stroke: Stroke, lang: Lang) {
    use FurnitureKind as K;
    let fill = match f.kind {
        K::CookingStove => Color32::from_rgb(245, 170, 150),
        K::Futon | K::Bed => Color32::from_rgb(222, 230, 242),
        K::Sofa => Color32::from_rgb(205, 222, 210),
        K::TatamiPlatform => Color32::from_rgb(220, 226, 184),
        K::WoodStove | K::SaunaStove => Color32::from_rgb(200, 198, 196),
        K::Toilet | K::Shower | K::KitchenCounter => Color32::from_rgb(232, 238, 240),
        _ => Color32::from_rgb(238, 220, 192),
    };
    let r = s.rect(f.rect());
    p.rect(r, 2.0, fill, stroke, egui::StrokeKind::Inside);
    // Lines in the piece's own frame, turned with it.
    let faint = Stroke::new(1.0_f32, INK.gamma_multiply(0.45));
    let line = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let at = |x: f32, y: f32| {
            let (x, y) = match f.quarter_turns {
                0 => (x, y),
                1 => (1.0 - y, x),
                2 => (1.0 - x, 1.0 - y),
                _ => (y, 1.0 - x),
            };
            r.lerp_inside(Vec2::new(x, y))
        };
        p.line_segment([at(x0, y0), at(x1, y1)], faint);
    };
    match f.kind {
        K::Futon | K::Bed => line(0.0, 0.25, 1.0, 0.25),
        K::Sofa => {
            line(0.0, 0.25, 1.0, 0.25);
            line(0.1, 0.25, 0.1, 1.0);
            line(0.9, 0.25, 0.9, 1.0);
        }
        K::Chair => line(0.0, 0.15, 1.0, 0.15),
        K::Cabinet | K::Toilet => line(0.0, 0.33, 1.0, 0.33),
        K::StairChest => {
            let steps = (f.height + 259) / 260;
            for n in 1..steps {
                let x = n as f32 / steps as f32;
                line(x, 0.0, x, 1.0);
            }
            // The arrow points up the stairs.
            line(0.1, 0.5, 0.9, 0.5);
            line(0.9, 0.5, 0.82, 0.35);
            line(0.9, 0.5, 0.82, 0.65);
        }
        K::Ladder => {
            for n in 1..5 {
                let y = n as f32 / 5.0;
                line(0.0, y, 1.0, y);
            }
        }
        K::TatamiPlatform => line(0.5, 0.0, 0.5, 1.0),
        _ => {}
    }
    let name = f.kind.name(lang);
    for size in [12.0, 10.0, 8.5] {
        let text = p.layout(
            name.to_owned(),
            FontId::proportional(size),
            INK,
            r.width() - 4.0,
        );
        let whole_words = text.rows.len() <= name.split([' ', '-']).count();
        if whole_words && text.size().x <= r.width() - 2.0 && text.size().y <= r.height() - 2.0 {
            p.galley(r.center() - text.size() / 2.0, text, INK);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;

    /// Runs the plan in a window of its own and plays pointer events to it, without a screen.
    struct Desk {
        ctx: egui::Context,
        ed: Editor,
    }

    const SIZE: Vec2 = Vec2::new(900.0, 700.0);

    impl Desk {
        fn new(cabin: Cabin) -> Self {
            let mut desk = Self {
                ctx: egui::Context::default(),
                ed: Editor::new(cabin, Files::new("unused".into())),
            };
            desk.frame(vec![]);
            desk
        }
        fn frame(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, SIZE)),
                events,
                ..Default::default()
            };
            let ed = &mut self.ed;
            let _ = self.ctx.run(input, |ctx| {
                crate::ui::gestures(ctx, ed);
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| plan_ui(ui, ed));
            });
        }
        fn at(&self, x: Mm, y: Mm) -> Pos2 {
            let area = egui::Rect::from_min_size(Pos2::ZERO, SIZE);
            Scale::fit(area, &self.ed.cabin().building).to_screen(x as f32, y as f32)
        }
        fn button(at: Pos2, pressed: bool) -> egui::Event {
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }
        }
        fn drag(&mut self, from: (Mm, Mm), to: (Mm, Mm)) {
            let (a, z) = (self.at(from.0, from.1), self.at(to.0, to.1));
            self.frame(vec![egui::Event::PointerMoved(a)]);
            self.frame(vec![Self::button(a, true)]);
            for n in 1..=5 {
                self.frame(vec![egui::Event::PointerMoved(a.lerp(z, n as f32 / 5.0))]);
            }
            self.frame(vec![Self::button(z, false)]);
            self.frame(vec![]);
        }
        fn click(&mut self, at: (Mm, Mm)) {
            let p = self.at(at.0, at.1);
            self.frame(vec![egui::Event::PointerMoved(p), Self::button(p, true)]);
            self.frame(vec![Self::button(p, false)]);
            self.frame(vec![]);
        }
    }

    fn with_table() -> (Desk, Id) {
        let mut c = Cabin::empty();
        let table = Element::Furniture(Furniture::new(FurnitureKind::Table, 2000, 2000));
        let id = c.apply(Command::Add { element: table }).unwrap().unwrap();
        (Desk::new(c), id)
    }

    fn place(ed: &Editor, id: Id) -> (Mm, Mm) {
        let r = footprint(ed.cabin(), ed.cabin().get(id).unwrap()).unwrap();
        (r.x0, r.y0)
    }

    #[test]
    fn furniture_is_dragged_in_steps_and_undone_at_once() {
        let (mut desk, id) = with_table();
        desk.drag((2500, 2300), (3520, 1810));
        assert_eq!(place(&desk.ed, id), (3000, 1500));
        assert_eq!(desk.ed.selected, Some(id));
        desk.ed.undo();
        assert_eq!(place(&desk.ed, id), (2000, 2000));
        assert!(!desk.ed.history.can_undo());
    }

    #[test]
    fn two_drags_are_two_steps() {
        let (mut desk, id) = with_table();
        desk.drag((2500, 2300), (3000, 2300));
        desk.drag((3000, 2300), (3500, 2300));
        assert_eq!(place(&desk.ed, id), (3000, 2000));
        desk.ed.undo();
        assert_eq!(place(&desk.ed, id), (2500, 2000));
    }

    #[test]
    fn furniture_stays_inside_and_snaps_to_walls() {
        let (mut desk, id) = with_table();
        desk.drag((2500, 2300), (-900, 2300));
        assert_eq!(place(&desk.ed, id).0, 200);
        // 60 mm off the north wall is close enough to jump to it.
        desk.drag((500, 2300), (500, 560));
        assert_eq!(place(&desk.ed, id).1, 200);
    }

    #[test]
    fn a_click_chooses_and_empty_floor_clears() {
        let (mut desk, id) = with_table();
        desk.click((2500, 2300));
        assert_eq!(desk.ed.selected, Some(id));
        desk.click((5000, 800));
        assert_eq!(desk.ed.selected, None);
        assert!(!desk.ed.history.can_undo());
    }

    #[test]
    fn a_door_slides_along_its_wall_and_changes_walls() {
        let mut desk = Desk::new(Cabin::empty());
        let id = desk.ed.cabin().openings().next().unwrap().0;
        desk.drag((3100, 4400), (4100, 4400));
        let door = |d: &Desk| d.ed.cabin().openings().next().unwrap().1.clone();
        assert_eq!(door(&desk).offset, 3700);
        desk.drag((4100, 4400), (6500, 2000));
        assert_eq!(door(&desk).wall, WallRef::East);
        assert_eq!(door(&desk).offset, 1550);
        assert_eq!(desk.ed.selected, Some(id));
    }

    #[test]
    fn added_parts_make_no_faults() {
        for kind in FurnitureKind::ALL {
            let mut ed = Editor::new(Cabin::empty(), Files::new("unused".into()));
            ed.add_furniture(kind);
            ed.history.end_gesture();
            ed.add_furniture(kind);
            let faults: Vec<_> = ed
                .report()
                .findings
                .iter()
                .filter(|f| f.severity == Severity::Design)
                .cloned()
                .collect();
            assert!(faults.is_empty(), "{kind:?}: {faults:?}");
        }
    }

    #[test]
    fn a_way_up_is_put_at_the_loft() {
        use cabin_core::rules::Code;
        for kind in [FurnitureKind::Ladder, FurnitureKind::StairChest] {
            let mut ed = Editor::new(Cabin::empty(), Files::new("unused".into()));
            ed.add_loft();
            assert!(ed.report().has(Code::LoftNoWayUp));
            ed.add_furniture(kind);
            assert!(!ed.report().has(Code::LoftNoWayUp), "{kind:?}");
        }
    }
}
