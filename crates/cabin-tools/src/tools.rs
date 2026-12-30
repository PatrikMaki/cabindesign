//! The tools themselves. MCP, HTTP and the command line all call [`call`], so they can do the
//! same things in the same way.

use cabin_core::{
    rules::{Severity, check},
    store::{Session, Store, good_name},
    *,
};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::fs;

pub const INSTRUCTIONS: &str = "\
Design small cabins (Finnish rules: under 30 m² and 120 m³, no cooking stove, usually needs no permit).
Lengths are whole millimetres. In plan, the origin is the outer north-west corner, x grows east and y \
grows south. Heights are from the finished floor. The room begins at wall_thickness from each outer edge.
Start with list_cabins, then get_cabin to see its parts and their ids. Every change is saved at once, \
shows in the open Cabindesign app within about a second, and returns the size and findings: fix findings \
of severity 'design', avoid 'permit', and tell the user about 'ask'. undo takes back the last change.
Never tell the user that a design is legal: the municipality's building control decides. Use rules_guide \
for the rules and their sources.";

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub read_only: bool,
    pub destructive: bool,
    schema: fn() -> schemars::Schema,
    run: fn(&Store, Value) -> Result<Value, String>,
}

impl Tool {
    pub fn schema(&self) -> Map<String, Value> {
        let mut schema = (self.schema)();
        schema.remove("$schema");
        schema.remove("title");
        match schema.to_value() {
            Value::Object(map) => map,
            _ => unreachable!("a struct's schema is an object"),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Named {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
}

#[derive(Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Language {
    #[default]
    Fi,
    En,
}

impl From<Language> for Lang {
    fn from(l: Language) -> Self {
        match l {
            Language::Fi => Lang::Fi,
            Language::En => Lang::En,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct InLanguage {
    #[serde(default)]
    language: Language,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Start {
    #[default]
    Empty,
    Example,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Create {
    /// A name not yet in use.
    cabin: String,
    /// empty: a 6.6 x 4.5 m shell with a door. example: a furnished cabin with a sleeping loft.
    #[serde(default)]
    from: Start,
}

/// Only the fields to change.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RoofChanges {
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<RoofKind>,
    /// 0 to 60.
    #[serde(skip_serializing_if = "Option::is_none")]
    pitch_deg: Option<f64>,
    /// true: the ridge runs east-west, and a shed roof is high in the north.
    /// false: north-south, high in the west.
    #[serde(skip_serializing_if = "Option::is_none")]
    ridge_east_west: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thickness: Option<Mm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overhang: Option<Mm>,
}

/// Only the fields to change.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SetBuilding {
    /// The cabin's name, as list_cabins gives it.
    #[serde(skip_serializing)]
    cabin: String,
    /// Outer size east-west.
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<Mm>,
    /// Outer size north-south.
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<Mm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wall_thickness: Option<Mm>,
    /// From the floor to the roof's underside at the low eave.
    #[serde(skip_serializing_if = "Option::is_none")]
    wall_height: Option<Mm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    floor_thickness: Option<Mm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    roof: Option<RoofChanges>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddFurniture {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    /// cooking_stove makes the building a home, which needs a permit.
    kind: FurnitureKind,
    /// The west edge of the footprint, after turning.
    x: Mm,
    /// The north edge of the footprint, after turning.
    y: Mm,
    /// The height it stands at: 0 on the floor (the default), a loft's level on a loft.
    #[serde(default)]
    z: Mm,
    /// Clockwise quarter turns, 0 to 3. At 0 a piece's back is to the north, and a stair_chest
    /// rises to the east; at 2 it rises to the west.
    #[serde(default)]
    quarter_turns: u8,
    /// Size before turning; the usual size if left out.
    width: Option<Mm>,
    depth: Option<Mm>,
    height: Option<Mm>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddOpening {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    kind: OpeningKind,
    /// north, south, east, west, or {"partition": id}.
    wall: WallRef,
    /// From the wall's west end (north end for a north-south wall), from the outer corner.
    offset: Mm,
    /// Defaults: door 900 x 2100, sliding door 900 x 2000, window 1000 x 1000.
    width: Option<Mm>,
    height: Option<Mm>,
    /// The height of the lower edge: 900 for a window and 0 for a door if left out.
    sill: Option<Mm>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddPartition {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    /// The west edge.
    x: Mm,
    /// The north edge.
    y: Mm,
    length: Mm,
    /// true: runs north-south. false: runs east-west.
    north_south: bool,
    /// 100 if left out.
    thickness: Option<Mm>,
    /// Up to the roof if left out. Under a loft, give the height of the loft's underside.
    height: Option<Mm>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddLoft {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    x: Mm,
    y: Mm,
    width: Mm,
    depth: Mm,
    /// The height of the loft's floor. The underside is `thickness` lower: keep it at 2100 or more.
    level: Mm,
    /// 200 if left out.
    thickness: Option<Mm>,
    /// The height of the railing on the open sides; 900 if left out, 0 for none.
    railing: Option<Mm>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct UpdatePart {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    id: Id,
    /// The fields to change and their new values, as get_cabin names them, such as
    /// {"x": 1200, "quarter_turns": 1}. The type cannot be changed.
    changes: Map<String, Value>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RemovePart {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    id: Id,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CheckRules {
    /// The cabin's name, as list_cabins gives it.
    cabin: String,
    #[serde(default)]
    language: Language,
}

macro_rules! tool {
    ($name:literal, $title:literal, $args:ty, $kind:ident, $run:expr, $description:literal) => {
        Tool {
            name: $name,
            title: $title,
            description: $description,
            read_only: matches!(Kind::$kind, Kind::Reads),
            destructive: matches!(Kind::$kind, Kind::Changes),
            schema: || schema_for!($args),
            run: |store, args| {
                let args: $args = parse(args)?;
                #[allow(clippy::redundant_closure_call)]
                ($run)(store, args)
            },
        }
    };
}

enum Kind {
    Reads,
    Adds,
    Changes,
}

pub static TOOLS: &[Tool] = &[
    tool!(
        "list_cabins",
        "List cabins",
        Nothing,
        Reads,
        |s, _| list(s),
        "The saved cabins, and which one was last open in the Cabindesign app."
    ),
    tool!(
        "create_cabin",
        "Create a cabin",
        Create,
        Adds,
        create,
        "Make and save a new cabin. Never replaces one."
    ),
    tool!(
        "get_cabin",
        "Look at a cabin",
        Named,
        Reads,
        get,
        "The building, every part with its id, the sizes and the findings."
    ),
    tool!(
        "check_rules",
        "Check the rules",
        CheckRules,
        Reads,
        |s: &Store, a: CheckRules| Ok(report(&load(s, &a.cabin)?, a.language.into())),
        "Floor area, volume and what the Finnish rules and plain sense say, in Finnish or English."
    ),
    tool!(
        "rules_guide",
        "Read about the rules",
        InLanguage,
        Reads,
        |_, a: InLanguage| Ok(guide(a.language.into())),
        "The rules for small cabins in Finland in plain words, each with its source and link."
    ),
    tool!(
        "set_building",
        "Change the building",
        SetBuilding,
        Changes,
        set_building,
        "Change the outer size, wall height or roof. Parts do not move with the walls: check the findings."
    ),
    tool!(
        "add_furniture",
        "Add furniture",
        AddFurniture,
        Adds,
        add_furniture,
        "Add a piece of furniture, stairs, a ladder, a stove or a fixture."
    ),
    tool!(
        "add_opening",
        "Add a door or window",
        AddOpening,
        Adds,
        add_opening,
        "Add a door, sliding door or window to a wall."
    ),
    tool!(
        "add_partition",
        "Add an inner wall",
        AddPartition,
        Adds,
        add_partition,
        "Add an inner wall."
    ),
    tool!(
        "add_loft",
        "Add a loft",
        AddLoft,
        Adds,
        add_loft,
        "Add a sleeping loft. It also needs a way up (ladder or stair_chest) and a window to escape by."
    ),
    tool!(
        "update_part",
        "Change a part",
        UpdatePart,
        Changes,
        update,
        "Move, turn, resize or otherwise change one part."
    ),
    tool!(
        "remove_part",
        "Remove a part",
        RemovePart,
        Changes,
        |s: &Store, a: RemovePart| edit(s, &a.cabin, |_| Ok(Command::Remove { id: a.id })),
        "Remove a part. An inner wall takes its doors and windows with it."
    ),
    tool!(
        "undo",
        "Undo",
        Named,
        Changes,
        undo,
        "Take back the last change made with these tools, unless the cabin was changed elsewhere since."
    ),
];

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

impl Tool {
    /// Runs the tool. One runs at a time, over all programs that use the folder.
    pub fn call(&self, store: &Store, args: Value) -> Result<Value, String> {
        if self.read_only {
            return (self.run)(store, args);
        }
        let place = |e| format!("{}: {e}", store.dir.display());
        fs::create_dir_all(&store.dir).map_err(place)?;
        let lock = fs::File::create(store.dir.join(".lock")).map_err(place)?;
        lock.lock().map_err(place)?;
        (self.run)(store, args)
    }
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("bad arguments: {e}"))
}

fn load(store: &Store, name: &str) -> Result<Cabin, String> {
    if !good_name(name) || !store.path(name).exists() {
        let names = store.list();
        return Err(format!("no cabin named {name:?}; there are {names:?}"));
    }
    store.load(name)
}

fn save(store: &Store, name: &str, cabin: &Cabin) -> Result<(), String> {
    store.save(name, cabin).map_err(|e| format!("{name}: {e}"))
}

fn list(store: &Store) -> Result<Value, String> {
    Ok(json!({
        "cabins": store.list(),
        "last_open_in_app": Session::load(store).name,
        "folder": store.dir,
    }))
}

fn create(store: &Store, a: Create) -> Result<Value, String> {
    if !good_name(&a.cabin) {
        return Err(format!("{:?} cannot be a file name", a.cabin));
    }
    if store.path(&a.cabin).exists() {
        return Err(format!("there is a cabin named {:?} already", a.cabin));
    }
    let mut cabin = match a.from {
        Start::Empty => Cabin::empty(),
        Start::Example => Cabin::example(),
    };
    cabin.name = a.cabin.clone();
    save(store, &a.cabin, &cabin)?;
    get(store, Named { cabin: a.cabin })
}

fn get(store: &Store, a: Named) -> Result<Value, String> {
    let c = load(store, &a.cabin)?;
    let inner = c.building.inner();
    Ok(json!({
        "cabin": a.cabin,
        "title": c.name,
        "building": c.building,
        "room": { "x": [inner.x0, inner.x1], "y": [inner.y0, inner.y1] },
        "parts": c.items,
        "check": report(&c, Lang::En),
    }))
}

fn report(c: &Cabin, lang: Lang) -> Value {
    let r = check(c);
    let m = &r.measures;
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let findings: Vec<Value> = r
        .findings
        .iter()
        .map(|f| {
            let severity = match f.severity {
                Severity::Permit => "permit",
                Severity::Design => "design",
                Severity::Ask => "ask",
                Severity::Note => "note",
            };
            json!({ "severity": severity, "message": f.message(lang), "parts": f.items })
        })
        .collect();
    json!({
        "over_permit_limits": r.needs_permit(),
        "floor_area_m2": round(m.floor_area),
        "volume_m3": round(m.volume),
        "room_area_m2": round(m.room_area),
        "loft_area_m2": round(m.loft_area),
        "loft_counted_as_floor_area_m2": round(m.loft_counted),
        "ridge_height_mm": m.ridge_height.round(),
        "findings": findings,
    })
}

fn guide(lang: Lang) -> Value {
    let entries: Vec<Value> = guide::ENTRIES
        .iter()
        .map(|e| {
            json!({ "title": e.title(lang), "text": e.text(lang), "source": e.source, "url": e.url })
        })
        .collect();
    let note = lang.pick(
        "Ei oikeudellista neuvontaa. Kunnan rakennusvalvonta päättää.",
        "Not legal advice. The municipality's building control decides.",
    );
    json!({ "note": note, "read_on": "2026-12-30", "entries": entries })
}

/// Makes one change, saves it and keeps the way back.
fn edit(
    store: &Store,
    name: &str,
    command: impl FnOnce(&Cabin) -> Result<Command, String>,
) -> Result<Value, String> {
    let before = load(store, name)?;
    let mut after = before.clone();
    let id = after.apply(command(&before)?)?;
    let mut steps = Steps::load(store, name);
    save(store, name, &after)?;
    let check = report(&after, Lang::En);
    if before != after {
        steps.0.push(Step { before, after });
        steps.save(store, name)?;
    }
    Ok(match id {
        Some(id) => json!({ "id": id, "check": check }),
        None => json!({ "check": check }),
    })
}

/// The changes made with the tools, oldest first, kept beside the cabins so that undo works from
/// one run of the program to the next.
#[derive(Default, Serialize, Deserialize)]
struct Steps(Vec<Step>);

#[derive(Serialize, Deserialize)]
struct Step {
    before: Cabin,
    after: Cabin,
}

impl Steps {
    const KEPT: usize = 30;

    fn path(store: &Store, name: &str) -> std::path::PathBuf {
        store.dir.join(".undo").join(format!("{name}.json"))
    }
    fn load(store: &Store, name: &str) -> Self {
        fs::read_to_string(Self::path(store, name))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }
    fn save(&mut self, store: &Store, name: &str) -> Result<(), String> {
        let extra = self.0.len().saturating_sub(Self::KEPT);
        self.0.drain(..extra);
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        store::write(&Self::path(store, name), &json).map_err(|e| format!("undo: {e}"))
    }
}

fn undo(store: &Store, a: Named) -> Result<Value, String> {
    let now = load(store, &a.cabin)?;
    let mut steps = Steps::load(store, &a.cabin);
    let Some(step) = steps.0.pop() else {
        return Err("nothing to undo".into());
    };
    if step.after != now {
        return Err(
            "the cabin was changed elsewhere since, such as in the app: undo it there".into(),
        );
    }
    save(store, &a.cabin, &step.before)?;
    steps.save(store, &a.cabin)?;
    Ok(json!({ "check": report(&step.before, Lang::En) }))
}

/// Puts the changes into `value`, and refuses names it does not have.
fn merge(value: &mut Value, changes: Map<String, Value>) -> Result<(), String> {
    let Value::Object(fields) = value else {
        return Err("not an object".into());
    };
    for (name, new) in changes {
        let known: Vec<String> = fields.keys().cloned().collect();
        let Some(old) = fields.get_mut(&name) else {
            return Err(format!("no field {name:?}; there are {known:?}"));
        };
        match new {
            Value::Object(inner) if old.is_object() && name == "roof" => merge(old, inner)?,
            new => *old = new,
        }
    }
    Ok(())
}

fn set_building(store: &Store, a: SetBuilding) -> Result<Value, String> {
    edit(store, &a.cabin, |c| {
        let mut building = json!(c.building);
        if let Value::Object(changes) = json!(a) {
            merge(&mut building, changes)?;
        }
        Ok(Command::SetBuilding {
            building: parse(building)?,
        })
    })
}

fn update(store: &Store, a: UpdatePart) -> Result<Value, String> {
    edit(store, &a.cabin, |c| {
        let old = c
            .get(a.id)
            .ok_or_else(|| format!("no part with id {}", a.id))?;
        let mut element = json!(old);
        if a.changes.contains_key("type") {
            return Err("the type cannot be changed".into());
        }
        merge(&mut element, a.changes)?;
        Ok(Command::Update {
            id: a.id,
            element: parse(element)?,
        })
    })
}

fn add_furniture(store: &Store, a: AddFurniture) -> Result<Value, String> {
    edit(store, &a.cabin, |_| {
        let mut f = Furniture::new(a.kind, a.x, a.y);
        (f.z, f.quarter_turns) = (a.z, a.quarter_turns);
        f.width = a.width.unwrap_or(f.width);
        f.depth = a.depth.unwrap_or(f.depth);
        f.height = a.height.unwrap_or(f.height);
        Ok(Command::Add {
            element: Element::Furniture(f),
        })
    })
}

fn add_opening(store: &Store, a: AddOpening) -> Result<Value, String> {
    let (width, height, sill) = a.kind.default_size();
    edit(store, &a.cabin, |_| {
        Ok(Command::Add {
            element: Element::Opening(Opening {
                kind: a.kind,
                wall: a.wall,
                offset: a.offset,
                width: a.width.unwrap_or(width),
                height: a.height.unwrap_or(height),
                sill: a.sill.unwrap_or(sill),
            }),
        })
    })
}

fn add_partition(store: &Store, a: AddPartition) -> Result<Value, String> {
    edit(store, &a.cabin, |_| {
        Ok(Command::Add {
            element: Element::Partition(Partition {
                x: a.x,
                y: a.y,
                length: a.length,
                north_south: a.north_south,
                thickness: a.thickness.unwrap_or(100),
                height: a.height,
            }),
        })
    })
}

fn add_loft(store: &Store, a: AddLoft) -> Result<Value, String> {
    edit(store, &a.cabin, |_| {
        Ok(Command::Add {
            element: Element::Loft(Loft {
                x: a.x,
                y: a.y,
                width: a.width,
                depth: a.depth,
                level: a.level,
                thickness: a.thickness.unwrap_or(200),
                railing: a.railing.unwrap_or(900),
            }),
        })
    })
}
