//! The panels around the plan and the 3D view.

use crate::{
    editor::{Editor, Layout},
    files::{Dialog, Next},
    plan::plan_ui,
};
use bevy_egui::egui::{self, Color32, Key, KeyboardShortcut, Modifiers, RichText};
use cabin_core::{
    guide,
    rules::{AREA_LIMIT, LOFT_SHARE, Severity, VOLUME_LIMIT},
    store::good_name,
    *,
};
use std::ops::RangeInclusive;

const GREEN: Color32 = Color32::from_rgb(90, 180, 110);
const YELLOW: Color32 = Color32::from_rgb(230, 180, 70);
const ORANGE: Color32 = Color32::from_rgb(240, 140, 70);
const RED: Color32 = Color32::from_rgb(235, 90, 80);

/// Draws everything but the 3D view and returns the space left for it.
pub fn ui(ctx: &egui::Context, ed: &mut Editor) -> Option<egui::Rect> {
    ctx.style_mut(|s| s.visuals.override_text_color = Some(Color32::from_gray(215)));
    gestures(ctx, ed);
    shortcuts(ctx, ed);
    egui::TopBottomPanel::top("top").show(ctx, |ui| top_bar(ui, ed));
    egui::SidePanel::left("parts")
        .default_width(235.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                add_ui(ui, ed);
                ui.separator();
                building_ui(ui, ed);
            });
        });
    egui::SidePanel::right("report")
        .default_width(290.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                gauges(ui, ed);
                ui.separator();
                selection_ui(ui, ed);
                ui.separator();
                findings_ui(ui, ed);
                ui.separator();
                guide_ui(ui, ed.lang);
            });
        });
    let space = match ed.layout {
        Layout::Plan => {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| plan_ui(ui, ed));
            None
        }
        Layout::Split => {
            let half = ctx.available_rect().width() / 2.0;
            egui::SidePanel::left("plan")
                .frame(egui::Frame::NONE)
                .resizable(false)
                .exact_width(half)
                .show(ctx, |ui| plan_ui(ui, ed));
            Some(ctx.available_rect())
        }
        Layout::Space => Some(ctx.available_rect()),
    };
    if let Some(space) = space {
        walk_help(ctx, ed, space);
    }
    dialogs(ctx, ed);
    space
}

/// A gesture is over when no button is down and no field is being typed in.
pub fn gestures(ctx: &egui::Context, ed: &mut Editor) {
    if !ctx.input(|i| i.pointer.any_down()) && !ctx.wants_keyboard_input() {
        ed.history.end_gesture();
    }
}

fn shortcuts(ctx: &egui::Context, ed: &mut Editor) {
    let pressed = |modifiers: Modifiers, key: Key| {
        ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)))
    };
    if ed.files.dialog.is_some() {
        let must_choose = matches!(ed.files.dialog, Some(Dialog::Changed { .. }));
        if !must_choose && pressed(Modifiers::NONE, Key::Escape) {
            ed.files.dialog = None;
        }
        return;
    }
    if pressed(Modifiers::COMMAND, Key::S) {
        save(ed);
    }
    if ctx.wants_keyboard_input() {
        return;
    }
    if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y)
    {
        ed.redo();
    }
    if pressed(Modifiers::COMMAND, Key::Z) {
        ed.undo();
    }
    if pressed(Modifiers::COMMAND, Key::D) {
        ed.duplicate_selected();
    }
    // Walking has the plain keys to itself.
    if ed.drag.is_none() && ed.walk.is_none() {
        if pressed(Modifiers::NONE, Key::R) {
            ed.turn_selected();
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            ed.remove_selected();
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            ed.selected = None;
        }
    }
}

/// Over the view: the keys, and how high the ceiling is at this spot.
fn walk_help(ctx: &egui::Context, ed: &Editor, space: egui::Rect) {
    let Some(walk) = &ed.walk else { return };
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    let room = walk.headroom();
    let mut lines = vec![(
        match walk.looking {
            true => t("Esc: vapauta hiiri", "Esc: free the mouse"),
            false => t(
                "Klikkaa: katsele hiirellä · Esc: lopeta",
                "Click: look with the mouse · Esc: stop",
            ),
        }
        .to_owned(),
        Color32::WHITE,
    )];
    let keys = t(
        "W A S D: kävele · Vaihto: nopeammin · Nuolet: käänny",
        "W A S D: walk · Shift: faster · Arrows: turn",
    );
    lines.push((keys.into(), Color32::WHITE));
    // Outdoors there is none.
    if room < 20_000.0 {
        let text = format!(
            "{}: {} m",
            t("Vapaa korkeus", "Headroom"),
            lang.number((room / 10.0).floor() / 100.0, 2)
        );
        let low = room < f64::from(cabin_core::rules::WALKING_HEIGHT);
        lines.push((text, if low { YELLOW } else { Color32::WHITE }));
    }
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, "walk".into()));
    let p = p.with_clip_rect(space);
    let font = egui::FontId::proportional(14.0);
    let mut at = space.left_bottom() + egui::vec2(12.0, -10.0);
    for (text, color) in lines {
        let text = p.layout(text, font.clone(), color, space.width() - 24.0);
        at.y -= text.size().y;
        let back = egui::Rect::from_min_size(at, text.size()).expand2(egui::vec2(6.0, 2.0));
        p.rect_filled(back, 3.0, Color32::from_black_alpha(150));
        p.galley(at, text, color);
        at.y -= 5.0;
    }
}

fn unsaved(ed: &Editor) -> bool {
    ed.files.saved != Some(ed.history.revision())
}

fn top_bar(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    ui.horizontal_wrapped(|ui| {
        ui.menu_button(t("Tiedosto", "File"), |ui| {
            let mut leave = None;
            if ui
                .button(t("Uusi: tyhjä mökki", "New: empty cabin"))
                .clicked()
            {
                leave = Some(Next::Empty);
            }
            if ui.button(t("Uusi: esimerkki", "New: example")).clicked() {
                leave = Some(Next::Example);
            }
            if ui.button(t("Avaa…", "Open…")).clicked() {
                leave = Some(Next::Open);
            }
            #[cfg(target_arch = "wasm32")]
            if ui.button(t("Tuo tiedosto…", "Import a file…")).clicked() {
                leave = Some(Next::Import);
            }
            if let Some(next) = leave {
                if unsaved(ed) {
                    ed.files.dialog = Some(Dialog::Leave { next });
                } else {
                    go_on(ed, next);
                }
            }
            ui.separator();
            if ui.button(t("Tallenna", "Save")).clicked() {
                save(ed);
            }
            if ui.button(t("Tallenna nimellä…", "Save as…")).clicked() {
                save_as(ed);
            }
            #[cfg(target_arch = "wasm32")]
            if ui
                .button(t("Lataa tiedostona", "Download as a file"))
                .clicked()
            {
                download(ed);
            }
        });
        if ui
            .add_enabled(ed.history.can_undo(), egui::Button::new(t("Kumoa", "Undo")))
            .clicked()
        {
            ed.undo();
        }
        if ui
            .add_enabled(
                ed.history.can_redo(),
                egui::Button::new(t("Tee uudelleen", "Redo")),
            )
            .clicked()
        {
            ed.redo();
        }
        ui.separator();
        ui.selectable_value(&mut ed.layout, Layout::Plan, "2D");
        ui.selectable_value(&mut ed.layout, Layout::Split, "2D + 3D");
        ui.selectable_value(&mut ed.layout, Layout::Space, "3D");
        let walks = ed.walk.is_some();
        if ui
            .selectable_label(walks, t("Kävele sisällä", "Walk inside"))
            .clicked()
        {
            match walks {
                true => ed.stop_walk(),
                false => ed.start_walk(),
            }
        }
        ui.separator();
        ui.checkbox(&mut ed.show_roof, t("Katto", "Roof"));
        ui.checkbox(&mut ed.show_lofts, t("Parvi", "Loft"));
        ui.checkbox(&mut ed.low_walls, t("Matalat seinät", "Low walls"));
        ui.separator();
        ui.selectable_value(&mut ed.lang, Lang::Fi, "Suomi");
        ui.selectable_value(&mut ed.lang, Lang::En, "English");
        ui.separator();
        let mut name = ed.cabin().name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(130.0))
            .changed()
        {
            ed.apply(Command::SetName { name });
        }
        if unsaved(ed) {
            quiet(ui, t("tallentamatta", "not saved"));
        }
        if let Some((text, error)) = &ed.notice {
            ui.colored_label(if *error { RED } else { GREEN }, text);
        }
    });
}

fn add_ui(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    ui.heading(t("Lisää", "Add"));
    ui.label(RichText::new(t("Rakenteet", "Structure")).strong());
    ui.horizontal_wrapped(|ui| {
        for kind in [
            OpeningKind::Door,
            OpeningKind::SlidingDoor,
            OpeningKind::Window,
        ] {
            if ui
                .button(kind.name(lang))
                .on_hover_text(t(
                    "Tulee valittuun seinään, muuten eteläseinään",
                    "Goes to the chosen wall, or else the south wall",
                ))
                .clicked()
            {
                ed.add_opening(kind);
            }
        }
        if ui.button(t("Väliseinä", "Partition")).clicked() {
            ed.add_partition();
        }
        if ui.button(t("Parvi", "Loft")).clicked() {
            ed.add_loft();
        }
    });
    use FurnitureKind as F;
    let groups: [(&str, &[F]); 3] = [
        (
            t("Sisustus", "Furnishing"),
            &[
                F::Sofa,
                F::Chair,
                F::Table,
                F::LowTable,
                F::Bed,
                F::Futon,
                F::Cabinet,
                F::Shelf,
            ],
        ),
        (
            t("Tilaa säästävät", "Space savers"),
            &[F::StairChest, F::Ladder, F::TatamiPlatform],
        ),
        (
            t("Vesi ja lämpö", "Water and heat"),
            &[
                F::KitchenCounter,
                F::WoodStove,
                F::Toilet,
                F::Shower,
                F::SaunaStove,
                F::CookingStove,
            ],
        ),
    ];
    for (title, kinds) in groups {
        ui.label(RichText::new(title).strong());
        ui.horizontal_wrapped(|ui| {
            for kind in kinds {
                let mut text = RichText::new(kind.name(lang));
                if *kind == F::CookingStove {
                    text = text.color(ORANGE);
                }
                if ui.button(text).clicked() {
                    ed.add_furniture(*kind);
                }
            }
        });
    }
}

fn quiet(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(Color32::from_gray(165)));
}

/// A length to drag or type.
fn mm(ui: &mut egui::Ui, label: &str, value: &mut Mm, range: RangeInclusive<Mm>) {
    ui.label(label);
    ui.add(
        egui::DragValue::new(value)
            .speed(10)
            .range(range)
            .clamp_existing_to_range(false)
            .update_while_editing(false)
            .suffix(" mm"),
    );
    ui.end_row();
}

fn building_ui(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    ui.heading(t("Rakennus", "Building"));
    let mut b = ed.cabin().building.clone();
    egui::Grid::new("building").num_columns(2).show(ui, |ui| {
        let w = t("Leveys (itä–länsi)", "Width (east–west)");
        mm(ui, w, &mut b.width, 1500..=20_000);
        let d = t("Syvyys (pohj.–etelä)", "Depth (north–south)");
        mm(ui, d, &mut b.depth, 1500..=20_000);
        let h = t("Seinän korkeus", "Wall height");
        mm(ui, h, &mut b.wall_height, 1800..=6000);
        let th = t("Seinän paksuus", "Wall thickness");
        mm(ui, th, &mut b.wall_thickness, 50..=600);
        let ft = t("Alapohja", "Floor structure");
        mm(ui, ft, &mut b.floor_thickness, 0..=1000);
        ui.label(t("Katto", "Roof"));
        ui.horizontal(|ui| {
            let kind = &mut b.roof.kind;
            ui.selectable_value(kind, RoofKind::Gable, t("Harja", "Gable"));
            ui.selectable_value(kind, RoofKind::Shed, t("Pulpetti", "Shed"));
        });
        ui.end_row();
        ui.label(t("Harjan suunta", "Ridge"));
        ui.horizontal(|ui| {
            let east_west = &mut b.roof.ridge_east_west;
            ui.selectable_value(east_west, true, t("itä–länsi", "east–west"));
            ui.selectable_value(east_west, false, t("p–e", "n–s"));
        });
        ui.end_row();
        ui.label(t("Kattokulma", "Pitch"));
        ui.add(
            egui::DragValue::new(&mut b.roof.pitch_deg)
                .speed(0.25)
                .range(0.0..=60.0)
                .max_decimals(1)
                .update_while_editing(false)
                .suffix("°"),
        );
        ui.end_row();
        let rt = t("Yläpohja", "Roof structure");
        mm(ui, rt, &mut b.roof.thickness, 20..=1000);
        mm(ui, t("Räystäs", "Eaves"), &mut b.roof.overhang, 0..=2000);
    });
    if b != ed.cabin().building {
        ed.apply(Command::SetBuilding { building: b });
    }
}

fn gauge(ui: &mut egui::Ui, lang: Lang, name: &str, value: f64, limit: f64, unit: &str) {
    let part = (value / limit) as f32;
    let color = match part {
        p if p >= 1.0 => RED,
        p if p >= 0.97 => YELLOW,
        _ => GREEN,
    };
    ui.label(name);
    let text = format!(
        "{} / {} {unit}",
        lang.number(value, 2),
        lang.number(limit, 0)
    );
    ui.add(
        egui::ProgressBar::new(part.min(1.0))
            .fill(color)
            .text(RichText::new(text).strong().color(Color32::BLACK)),
    );
}

fn gauges(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    let report = ed.report();
    let m = report.measures.clone();
    ui.heading(t("Mitat ja lupa", "Size and permit"));
    if report.needs_permit() {
        ui.colored_label(
            RED,
            RichText::new(t("Tarvitsee rakentamisluvan", "Needs a building permit")).strong(),
        );
    } else {
        ui.colored_label(
            GREEN,
            RichText::new(t(
                "Alle lain koko- ja hellarajojen",
                "Under the law's size and stove limits",
            ))
            .strong(),
        );
        quiet(
            ui,
            t(
                "Varmista aina kunnan rakennusvalvonnasta.",
                "Always confirm with the municipality's building control.",
            ),
        );
    }
    let area = t("Kerrosala (ulkomitoin)", "Floor area (outer)");
    gauge(ui, lang, area, m.floor_area, AREA_LIMIT, "m²");
    let volume = t("Tilavuus (ulkomitoin)", "Volume (outer)");
    gauge(ui, lang, volume, m.volume, VOLUME_LIMIT, "m³");
    egui::Grid::new("measures").num_columns(2).show(ui, |ui| {
        let mut row = |name, text: String| {
            ui.label(name);
            ui.label(text);
            ui.end_row();
        };
        row(
            t("Huoneala", "Room area"),
            format!("{} m²", lang.number(m.room_area, 2)),
        );
        if m.loft_area > 0.0 {
            row(
                t("Parvi", "Loft"),
                format!(
                    "{} m² ({} / {} %)",
                    lang.number(m.loft_area, 2),
                    lang.number(100.0 * m.loft_area / m.room_area, 0),
                    lang.number(100.0 * LOFT_SHARE, 0),
                ),
            );
            row(
                t("Parvesta kerrosalaan", "Loft in floor area"),
                format!("{} m²", lang.number(m.loft_counted, 2)),
            );
        }
        row(
            t("Sisäkorkeus enint.", "Greatest height"),
            format!("{} m", lang.number(m.ridge_height / 1000.0, 2)),
        );
    });
}

fn selection_ui(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    let Some((id, element)) = ed.selected_element() else {
        quiet(
            ui,
            t(
                "Valitse osa pohjasta. Raahaa siirtääksesi.",
                "Choose a part on the plan. Drag to move it.",
            ),
        );
        return;
    };
    ui.heading(element.name(lang));
    let mut new = element.clone();
    let position = -30_000..=30_000;
    let size = 50..=20_000;
    let (east, south) = (t("Lännestä", "From west"), t("Pohjoisesta", "From north"));
    let (width, depth) = (t("Leveys", "Width"), t("Syvyys", "Depth"));
    let height = t("Korkeus", "Height");
    let thickness = t("Paksuus", "Thickness");
    let level = ed.cabin().lofts().next().map(|(_, l)| l.level);
    egui::Grid::new(("selection", id))
        .num_columns(2)
        .show(ui, |ui| match &mut new {
            Element::Furniture(f) => {
                mm(ui, east, &mut f.x, position.clone());
                mm(ui, south, &mut f.y, position);
                mm(ui, width, &mut f.width, size.clone());
                mm(ui, depth, &mut f.depth, size.clone());
                mm(ui, height, &mut f.height, size);
                mm(ui, t("Lattiasta", "Above floor"), &mut f.z, 0..=20_000);
                if let Some(level) = level.filter(|_| !f.kind.is_climb()) {
                    ui.label(t("Taso", "Level"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut f.z, 0, t("Lattia", "Floor"));
                        ui.selectable_value(&mut f.z, level, t("Parvi", "Loft"));
                    });
                    ui.end_row();
                }
            }
            Element::Loft(l) => {
                mm(ui, east, &mut l.x, position.clone());
                mm(ui, south, &mut l.y, position);
                mm(ui, width, &mut l.width, size.clone());
                mm(ui, depth, &mut l.depth, size);
                let floor = t("Lattian korko", "Floor level");
                mm(ui, floor, &mut l.level, 500..=20_000);
                mm(ui, thickness, &mut l.thickness, 20..=600);
                mm(ui, t("Kaide", "Railing"), &mut l.railing, 0..=2000);
            }
            Element::Partition(p) => {
                mm(ui, east, &mut p.x, position.clone());
                mm(ui, south, &mut p.y, position);
                mm(ui, t("Pituus", "Length"), &mut p.length, size.clone());
                mm(ui, thickness, &mut p.thickness, 20..=600);
                ui.label(t("Suunta", "Direction"));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut p.north_south, true, t("p–e", "n–s"));
                    ui.selectable_value(&mut p.north_south, false, t("i–l", "e–w"));
                });
                ui.end_row();
                let mut to_roof = p.height.is_none();
                ui.label("");
                if ui
                    .checkbox(&mut to_roof, t("Kattoon asti", "Up to the roof"))
                    .changed()
                {
                    p.height = (!to_roof).then_some(2100);
                }
                ui.end_row();
                if let Some(h) = &mut p.height {
                    mm(ui, height, h, size);
                }
            }
            Element::Opening(o) => {
                if !matches!(o.wall, WallRef::Partition(_)) {
                    ui.label(t("Seinä", "Wall"));
                    ui.horizontal(|ui| {
                        for (wall, name) in [
                            (WallRef::North, t("P", "N")),
                            (WallRef::East, t("I", "E")),
                            (WallRef::South, t("E", "S")),
                            (WallRef::West, t("L", "W")),
                        ] {
                            ui.selectable_value(&mut o.wall, wall, name);
                        }
                    });
                    ui.end_row();
                }
                let from = t("Seinän alusta", "From wall's start");
                mm(ui, from, &mut o.offset, position);
                mm(ui, width, &mut o.width, size.clone());
                mm(ui, height, &mut o.height, size);
                mm(ui, t("Alareuna", "Sill"), &mut o.sill, 0..=20_000);
            }
        });
    if let (Element::Loft(old), Element::Loft(l)) = (&element, &new)
        && old.level != l.level
    {
        // What stands on the loft goes up and down with it.
        let on_it: Vec<(Id, Furniture)> = ed
            .cabin()
            .furniture()
            .filter(|(_, f)| f.z == old.level && f.rect().intersection(&old.rect()).is_some())
            .map(|(id, f)| (id, f.clone()))
            .collect();
        for (id, mut f) in on_it {
            f.z = l.level;
            ed.update(id, Element::Furniture(f));
        }
    }
    if new != element {
        ed.update(id, new);
    }
    ui.horizontal(|ui| {
        if matches!(element, Element::Furniture(_)) {
            if ui.button(t("Käännä (R)", "Turn (R)")).clicked() {
                ed.turn_selected();
            }
            if ui.button(t("Monista", "Copy")).clicked() {
                ed.duplicate_selected();
            }
        }
        if ui.button(t("Poista", "Delete")).clicked() {
            ed.remove_selected();
        }
    });
}

fn findings_ui(ui: &mut egui::Ui, ed: &mut Editor) {
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    ui.heading(t("Huomiot", "Findings"));
    let mut choose = None;
    for f in &ed.report().findings {
        let (color, name) = match f.severity {
            Severity::Permit => (RED, t("Lupa", "Permit")),
            Severity::Design => (ORANGE, t("Korjaa", "Fix")),
            Severity::Ask => (YELLOW, t("Kysy", "Ask")),
            Severity::Note => (Color32::GRAY, t("Tiedoksi", "Note")),
        };
        ui.horizontal_top(|ui| {
            ui.colored_label(color, RichText::new(name).strong());
            let text = egui::Label::new(f.message(lang)).wrap();
            if let Some(id) = f.items.first() {
                if ui.add(text.sense(egui::Sense::click())).clicked() {
                    choose = Some(*id);
                }
            } else {
                ui.add(text);
            }
        });
        ui.add_space(3.0);
    }
    if choose.is_some() {
        ed.selected = choose;
    }
}

fn guide_ui(ui: &mut egui::Ui, lang: Lang) {
    egui::CollapsingHeader::new(lang.pick("Säännöt ja lähteet", "The rules and their sources"))
        .id_salt("guide")
        .show(ui, |ui| {
            quiet(
                ui,
                lang.pick(
                    "Luettu 30.12.2026. Kunnan rakennusvalvonta päättää.",
                    "Read on 30 December 2026. The municipality's building control decides.",
                ),
            );
            for entry in guide::ENTRIES {
                egui::CollapsingHeader::new(entry.title(lang))
                    .id_salt(entry.title(Lang::Fi))
                    .show(ui, |ui| {
                        ui.label(entry.text(lang));
                        ui.hyperlink_to(entry.source, entry.url);
                    });
            }
        });
}

fn begin(ed: &mut Editor, cabin: Cabin, name: Option<String>) {
    ed.stop_walk();
    ed.history.reset(cabin);
    ed.selected = None;
    ed.drag = None;
    ed.files.seen = name.as_ref().and_then(|n| ed.files.store.stamp(n));
    ed.files.name = name;
    ed.files.saved = Some(ed.history.revision());
    ed.notice = None;
}

fn go_on(ed: &mut Editor, next: Next) {
    ed.files.dialog = None;
    match next {
        Next::Empty => begin(ed, Cabin::empty(), None),
        Next::Example => begin(ed, Cabin::example(), None),
        Next::Open => {
            let names = ed.files.store.list();
            ed.files.dialog = Some(Dialog::Open { names });
        }
        #[cfg(target_arch = "wasm32")]
        Next::Import => crate::web::pick_file(),
    }
}

#[cfg(target_arch = "wasm32")]
fn download(ed: &mut Editor) {
    let name = ed.files.name.as_ref().unwrap_or(&ed.cabin().name);
    let name = if good_name(name) { name } else { "cabin" };
    if crate::web::download(&format!("{name}.json"), &ed.cabin().to_json()).is_none() {
        let failed = ed.lang.pick("Lataus ei onnistunut", "The download failed");
        ed.notice = Some((failed.into(), true));
    }
}

/// Opens the file the user picked, once the browser has read it.
#[cfg(target_arch = "wasm32")]
pub fn take_picked_file(ed: &mut Editor) {
    let Some((name, json)) = crate::web::picked_file() else {
        return;
    };
    match Cabin::from_json(&json) {
        Ok(cabin) => {
            begin(ed, cabin, None);
            // The browser has no copy of it under a name yet.
            ed.files.saved = None;
        }
        Err(e) => ed.notice = Some((format!("{name}: {e}"), true)),
    }
}

/// Tells where the cabins are saved.
fn place(ui: &mut egui::Ui, ed: &Editor) {
    if cfg!(target_arch = "wasm32") {
        quiet(
            ui,
            ed.lang.pick(
                "Mökit tallentuvat vain tähän selaimeen. Lataa tärkeät myös tiedostona.",
                "Cabins are saved in this browser only. Download the important ones as files too.",
            ),
        );
    } else {
        quiet(ui, ed.files.store.dir.display().to_string());
    }
}

fn save(ed: &mut Editor) {
    // Never writes over what another program did a moment ago without asking.
    ed.look_for_changes();
    if ed.files.dialog.is_some() {
        return;
    }
    match ed.files.name.clone() {
        Some(name) => save_to(ed, &name),
        None => save_as(ed),
    }
}

fn save_as(ed: &mut Editor) {
    ed.files.dialog = Some(Dialog::SaveAs {
        name: ed
            .files
            .name
            .clone()
            .unwrap_or_else(|| ed.cabin().name.clone()),
        replace: false,
    });
}

fn save_to(ed: &mut Editor, name: &str) {
    let saved = ed.files.store.save(name, ed.cabin());
    ed.notice = Some(match saved {
        Ok(()) => {
            ed.files.name = Some(name.to_owned());
            ed.files.seen = ed.files.store.stamp(name);
            ed.files.saved = Some(ed.history.revision());
            let done = ed.lang.pick("Tallennettu", "Saved");
            (format!("{done}: {name}"), false)
        }
        Err(e) => (format!("{name}: {e}"), true),
    });
}

fn dialogs(ctx: &egui::Context, ed: &mut Editor) {
    let Some(mut dialog) = ed.files.dialog.take() else {
        return;
    };
    let lang = ed.lang;
    let t = |fi, en| lang.pick(fi, en);
    let mut stay = true;
    let mut next = None;
    egui::Modal::new("dialog".into()).show(ctx, |ui| {
        ui.set_width(340.0);
        match &mut dialog {
            Dialog::Open { names } => {
                ui.heading(t("Avaa mökki", "Open a cabin"));
                place(ui, ed);
                if names.is_empty() {
                    ui.label(t("Ei tallennettuja mökkejä.", "No saved cabins."));
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for name in names {
                            if ui.button(name.as_str()).clicked() {
                                stay = false;
                                match ed.files.store.load(name) {
                                    Ok(cabin) => begin(ed, cabin, Some(name.clone())),
                                    Err(e) => ed.notice = Some((format!("{name}: {e}"), true)),
                                }
                            }
                        }
                    });
            }
            Dialog::SaveAs { name, replace } => {
                ui.heading(t("Tallenna nimellä", "Save as"));
                place(ui, ed);
                if ui.text_edit_singleline(name).changed() {
                    *replace = false;
                }
                let good = good_name(name);
                if !good {
                    ui.colored_label(
                        ORANGE,
                        t("Nimi ei kelpaa tiedostolle.", "Not a good file name."),
                    );
                }
                if *replace {
                    ui.colored_label(
                        ORANGE,
                        t(
                            "Samanniminen mökki on jo tallennettu. Korvataanko se?",
                            "A cabin with this name exists. Replace it?",
                        ),
                    );
                }
                let text = match replace {
                    true => t("Korvaa", "Replace"),
                    false => t("Tallenna", "Save"),
                };
                if ui.add_enabled(good, egui::Button::new(text)).clicked() {
                    let own = ed.files.name.as_ref() == Some(name);
                    if !*replace && !own && ed.files.store.exists(name) {
                        *replace = true;
                    } else {
                        save_to(ed, name);
                        stay = false;
                    }
                }
            }
            Dialog::Changed { theirs, stamp } => {
                ui.heading(t(
                    "Toinen ohjelma muutti mökkiä",
                    "Another program changed the cabin",
                ));
                ui.label(t(
                    "Sinulla on tallentamattomia muutoksia. Kumpi jää? Jos otat toisen ohjelman version, voit palauttaa omasi kumoamalla.",
                    "You have unsaved changes. Which one stays? If you take the other program's version, undo brings yours back.",
                ));
                if ui
                    .button(t("Ota toisen ohjelman versio", "Take the other program's"))
                    .clicked()
                {
                    ed.take_theirs((**theirs).clone(), *stamp);
                    stay = false;
                }
                if ui
                    .button(t("Pidä omani", "Keep mine"))
                    .on_hover_text(t(
                        "Seuraava tallennus korvaa toisen ohjelman version.",
                        "Your next save replaces the other program's version.",
                    ))
                    .clicked()
                {
                    ed.files.seen = Some(*stamp);
                    stay = false;
                }
            }
            Dialog::Leave { next: to } => {
                ui.heading(t("Tallentamattomia muutoksia", "Unsaved changes"));
                ui.label(t(
                    "Nykyisen mökin muutokset häviävät, jos jatkat.",
                    "The changes to this cabin are lost if you go on.",
                ));
                if ui
                    .button(t("Jatka tallentamatta", "Go on without saving"))
                    .clicked()
                {
                    next = Some(*to);
                    stay = false;
                }
            }
        }
        let must_choose = matches!(dialog, Dialog::Changed { .. });
        if !must_choose && ui.button(t("Peruuta", "Cancel")).clicked() {
            stay = false;
        }
    });
    if let Some(next) = next {
        go_on(ed, next);
    } else if stay {
        ed.files.dialog = Some(dialog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;

    fn frame(ctx: &egui::Context, ed: &mut Editor, events: Vec<egui::Event>) -> Option<egui::Rect> {
        let mut space = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1500.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| space = ui(ctx, ed));
        space
    }

    fn key(key: Key, modifiers: Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }

    #[test]
    fn the_views_share_the_window_and_stay_put() {
        for lang in [Lang::Fi, Lang::En] {
            let ctx = egui::Context::default();
            let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
            ed.lang = lang;
            let mut last = None;
            for _ in 0..40 {
                last = frame(&ctx, &mut ed, vec![]);
            }
            let space = last.unwrap();
            assert!(space.width() > 400.0, "{space:?}");
            assert_eq!(frame(&ctx, &mut ed, vec![]), Some(space));
            ed.layout = Layout::Plan;
            assert_eq!(frame(&ctx, &mut ed, vec![]), None);
            ed.layout = Layout::Space;
            assert!(frame(&ctx, &mut ed, vec![]).unwrap().width() > 800.0);
        }
    }

    #[test]
    fn looking_at_a_part_changes_nothing() {
        let ids: Vec<Id> = Cabin::example().items.iter().map(|i| i.id).collect();
        let ctx = egui::Context::default();
        let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
        for id in ids {
            ed.selected = Some(id);
            frame(&ctx, &mut ed, vec![]);
            frame(&ctx, &mut ed, vec![]);
        }
        assert_eq!(*ed.cabin(), Cabin::example());
        assert!(!ed.history.can_undo() && ed.notice.is_none());
    }

    #[test]
    fn keys_turn_delete_and_undo() {
        let ctx = egui::Context::default();
        let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
        let id = ed.cabin().furniture().next().unwrap().0;
        ed.selected = Some(id);
        frame(&ctx, &mut ed, vec![]);
        frame(&ctx, &mut ed, key(Key::R, Modifiers::NONE));
        assert_ne!(*ed.cabin(), Cabin::example());
        frame(&ctx, &mut ed, key(Key::Delete, Modifiers::NONE));
        assert!(ed.cabin().get(id).is_none());
        frame(&ctx, &mut ed, key(Key::Z, Modifiers::COMMAND));
        assert!(ed.cabin().get(id).is_some());
        frame(&ctx, &mut ed, key(Key::Z, Modifiers::COMMAND));
        assert_eq!(*ed.cabin(), Cabin::example());
        frame(
            &ctx,
            &mut ed,
            key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        assert_ne!(*ed.cabin(), Cabin::example());
    }

    #[test]
    fn opening_another_cabin_cannot_be_undone_into_its_file() {
        let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
        ed.add_loft();
        assert!(unsaved(&ed));
        let before = ed.history.revision();
        begin(&mut ed, Cabin::empty(), Some("other".into()));
        assert!(!unsaved(&ed) && !ed.history.can_undo());
        assert!(ed.history.revision() > before);
    }
}
