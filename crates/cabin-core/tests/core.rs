use cabin_core::{
    geometry::{Material, View, solids, turned},
    measure::measure,
    rules::{Code, Severity, check},
    *,
};

const FULL: View = View {
    roof: true,
    lofts: true,
    cut: None,
    open_doors: false,
};

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

fn sized(width: Mm, depth: Mm) -> Cabin {
    let mut c = Cabin::empty();
    (c.building.width, c.building.depth) = (width, depth);
    c
}

fn loft(x: Mm, y: Mm, width: Mm, depth: Mm, level: Mm) -> Element {
    Element::Loft(Loft {
        x,
        y,
        width,
        depth,
        level,
        thickness: 200,
        railing: 0,
    })
}

fn add(c: &mut Cabin, element: Element) -> Id {
    c.apply(Command::Add { element }).unwrap().unwrap()
}

fn put(c: &mut Cabin, kind: FurnitureKind, x: Mm, y: Mm) -> Id {
    add(c, Element::Furniture(Furniture::new(kind, x, y)))
}

#[test]
fn the_example_is_under_the_limits_and_well_formed() {
    let report = check(&Cabin::example());
    close(report.measures.floor_area, 29.7);
    assert!(report.measures.volume < 120.0, "{:?}", report.measures);
    assert!(!report.needs_permit());
    let faults: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.severity >= Severity::Design)
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(!report.has(Code::LoftTooLarge));
    // Sleeping in it is still a question for the municipality.
    assert!(report.has(Code::SleepingPlace));
}

#[test]
fn exactly_thirty_square_metres_needs_a_permit() {
    let mut c = sized(6000, 5000);
    c.building.wall_height = 2000;
    c.building.roof.pitch_deg = 0.0;
    let report = check(&c);
    assert!(report.has(Code::AreaOverLimit));
    assert!(!report.has(Code::VolumeOverLimit));
    c.building.width = 5999;
    assert!(!check(&c).needs_permit());
}

#[test]
fn volume_alone_can_need_a_permit() {
    let mut c = sized(6600, 4500);
    c.building.wall_height = 3500;
    let report = check(&c);
    assert!(report.has(Code::VolumeOverLimit) && !report.has(Code::AreaOverLimit));
}

#[test]
fn volumes_by_hand() {
    let mut c = sized(6000, 4000);
    c.building.wall_height = 2500;
    c.building.floor_thickness = 0;
    c.building.roof.thickness = 0;
    c.building.roof.pitch_deg = 45.0;
    // 24 m² x 2.5 m, and a prism with a 4 m base and 2 m height, 6 m long.
    close(measure(&c).volume, 60.0 + 24.0);
    c.building.roof.kind = RoofKind::Shed;
    // Rises 4 m over 4 m.
    close(measure(&c).volume, 60.0 + 48.0);
    close(measure(&c).ridge_height, 6500.0);
}

#[test]
fn loft_counts_where_headroom_is_over_1600() {
    let mut c = sized(6000, 4000);
    c.building.wall_height = 2500;
    c.building.roof.pitch_deg = 45.0;
    // Clear of the walls to the east and west; to the outer faces in the north and south.
    add(&mut c, loft(1000, 200, 2000, 3600, 2500));
    // 1.6 m of headroom from 1.6 m to 2.4 m across: 0.8 m x 2 m.
    close(measure(&c).loft_counted, 1.6);
    close(measure(&c).floor_area, 25.6);
    // Turned a quarter: the same cabin the other way round.
    let mut t = sized(4000, 6000);
    t.building = Building {
        width: 4000,
        depth: 6000,
        ..c.building.clone()
    };
    t.building.roof.ridge_east_west = false;
    add(&mut t, loft(200, 1000, 3600, 2000, 2500));
    close(measure(&t).loft_counted, 1.6);
    // Shed: high in the north, 1.6 m of headroom up to 2.4 m from there, from the outer face.
    c.building.roof.kind = RoofKind::Shed;
    close(measure(&c).loft_counted, 2.4 * 2.0);
}

#[test]
fn a_flat_roof_counts_all_or_nothing() {
    let mut c = sized(6000, 4000);
    c.building.roof.pitch_deg = 0.0;
    c.building.wall_height = 4000;
    let id = add(&mut c, loft(1000, 1000, 2000, 2000, 2400));
    close(measure(&c).loft_counted, 0.0);
    c.apply(Command::Update {
        id,
        element: loft(1000, 1000, 2000, 2000, 2399),
    })
    .unwrap();
    close(measure(&c).loft_counted, 4.0);
}

#[test]
fn a_loft_can_push_the_cabin_over_the_limit() {
    let mut c = Cabin::example();
    assert!(!check(&c).needs_permit());
    c.building.wall_height = 2700;
    let report = check(&c);
    assert!(report.has(Code::LoftCounted) && report.has(Code::AreaOverLimit));
}

#[test]
fn crossing_partitions_are_counted_once() {
    let mut c = sized(6000, 4000);
    for north_south in [true, false] {
        add(
            &mut c,
            Element::Partition(Partition {
                x: 1000,
                y: 1000,
                length: 1000,
                north_south,
                thickness: 100,
                height: None,
            }),
        );
    }
    close(measure(&c).room_area, 5.6 * 3.6 - 0.1 - 0.1 + 0.01);
}

#[test]
fn only_a_cooking_stove_makes_it_a_home() {
    let mut c = Cabin::empty();
    put(&mut c, FurnitureKind::WoodStove, 1000, 1000);
    put(&mut c, FurnitureKind::SaunaStove, 2000, 1000);
    put(&mut c, FurnitureKind::KitchenCounter, 3000, 1000);
    assert!(!check(&c).needs_permit());
    let id = put(&mut c, FurnitureKind::CookingStove, 5000, 1000);
    let report = check(&c);
    assert!(report.needs_permit());
    assert_eq!(report.findings[0].code, Code::CookingStove);
    assert_eq!(report.findings[0].items, [id]);
}

#[test]
fn faults_in_the_design_are_found() {
    let mut c = Cabin::empty();
    add(&mut c, loft(200, 200, 1800, 4100, 2300));
    let report = check(&c);
    assert!(report.has(Code::LoftNoWayUp) && report.has(Code::LoftNoWindow));
    put(&mut c, FurnitureKind::Ladder, 2000, 1000);
    assert!(!check(&c).has(Code::LoftNoWayUp));

    put(&mut c, FurnitureKind::Table, 3000, 1000);
    assert!(!check(&c).has(Code::FurnitureOverlap));
    let chair = put(&mut c, FurnitureKind::Chair, 3100, 1100);
    assert!(check(&c).has(Code::FurnitureOverlap));
    let mut raised = Furniture::new(FurnitureKind::Chair, 3100, 1100);
    raised.z = 740;
    c.apply(Command::Update {
        id: chair,
        element: Element::Furniture(raised),
    })
    .unwrap();
    assert!(!check(&c).has(Code::FurnitureOverlap));
    put(&mut c, FurnitureKind::Chair, 0, 1100);
    assert!(check(&c).has(Code::FurnitureOutside));

    let door = c.openings().next().unwrap().0;
    c.apply(Command::Remove { id: door }).unwrap();
    assert!(check(&c).has(Code::NoDoor));
    add(
        &mut c,
        Element::Opening(Opening {
            kind: OpeningKind::Window,
            wall: WallRef::North,
            offset: 1000,
            width: 500,
            height: 1000,
            sill: 2000,
        }),
    );
    assert!(check(&c).has(Code::OpeningDoesNotFit));
}

#[test]
fn bad_edits_change_nothing() {
    let mut c = Cabin::example();
    let before = c.clone();
    let mut b = c.building.clone();
    b.roof.pitch_deg = f64::NAN;
    assert!(c.apply(Command::SetBuilding { building: b }).is_err());
    assert!(c.apply(Command::Remove { id: 9999 }).is_err());
    let loft_id = c.lofts().next().unwrap().0;
    let chair = Element::Furniture(Furniture::new(FurnitureKind::Chair, 0, 0));
    assert!(
        c.apply(Command::Update {
            id: loft_id,
            element: chair
        })
        .is_err()
    );
    let window = Element::Opening(Opening {
        kind: OpeningKind::Window,
        wall: WallRef::Partition(9999),
        offset: 0,
        width: 500,
        height: 500,
        sill: 0,
    });
    assert!(c.apply(Command::Add { element: window }).is_err());
    assert_eq!(c, before);
}

#[test]
fn a_partition_takes_its_door_with_it() {
    let mut c = Cabin::example();
    let (door, wall) = c
        .openings()
        .find_map(|(id, o)| match o.wall {
            WallRef::Partition(wall) => Some((id, wall)),
            _ => None,
        })
        .unwrap();
    c.apply(Command::Remove { id: wall }).unwrap();
    assert!(c.get(door).is_none());
}

#[test]
fn a_gesture_is_one_undo_step() {
    let mut h = History::new(Cabin::example());
    let start = h.cabin().clone();
    for name in ["a", "ab", "abc"] {
        h.apply(Command::SetName { name: name.into() }).unwrap();
    }
    h.end_gesture();
    h.apply(Command::SetName { name: "x".into() }).unwrap();
    h.undo();
    assert_eq!(h.cabin().name, "abc");
    h.undo();
    assert_eq!(*h.cabin(), start);
    assert!(!h.can_undo());
    h.redo();
    h.redo();
    assert_eq!(h.cabin().name, "x");
    h.undo();
    h.apply(Command::SetName { name: "y".into() }).unwrap();
    assert!(!h.can_redo());
}

#[test]
fn files_round_trip_and_bad_ones_are_refused() {
    let c = Cabin::example();
    let json = c.to_json();
    assert_eq!(Cabin::from_json(&json).unwrap(), c);
    assert!(Cabin::from_json("{}").is_err());
    assert!(Cabin::from_json(&json.replace("\"version\": 1", "\"version\": 2")).is_err());
    assert!(Cabin::from_json(&json.replace("\"width\": 6600", "\"width\": 0")).is_err());
    assert!(Cabin::from_json(&json.replacen("\"id\": 2,", "\"id\": 1,", 1)).is_err());
    // A new part never gets an id in use, even if the file's counter is wrong.
    let wrong = json.replace(&format!("\"next_id\": {}", c.next_id), "\"next_id\": 1");
    let mut wrong = Cabin::from_json(&wrong).unwrap();
    let id = put(&mut wrong, FurnitureKind::Chair, 3000, 1000);
    assert_eq!(wrong.items.iter().filter(|i| i.id == id).count(), 1);
}

fn volume(corners: &[[f64; 3]; 8]) -> f64 {
    // All solids stand on rectangles; the mean height is exact for the shapes used here.
    let w = corners[1][0] - corners[0][0];
    let d = corners[3][1] - corners[0][1];
    let h: f64 = (0..4).map(|i| corners[i + 4][2] - corners[i][2]).sum();
    w * d * h / 4.0 / 1e9
}

#[test]
fn walls_have_holes_and_reach_the_roof() {
    let mut c = sized(6000, 4000);
    c.building.wall_height = 2500;
    c.building.roof.pitch_deg = 45.0;
    let walls = |c: &Cabin| -> f64 {
        solids(c, FULL)
            .iter()
            .filter(|s| s.material == Material::OuterWall)
            .map(|s| volume(&s.corners))
            .sum()
    };
    // The door is 0.9 x 2.1 m. Long walls: 2.6 m high in the middle. Gable walls: 3.6 m long,
    // 2.7 m high at the ends and 4.5 m at the ridge.
    let whole = 2.0 * 6.0 * 0.2 * 2.6 + 2.0 * 3.6 * 0.2 * 3.6;
    close(walls(&c), whole - 0.9 * 2.1 * 0.2);
    let window = |sill| {
        Element::Opening(Opening {
            kind: OpeningKind::Window,
            wall: WallRef::East,
            offset: 1500,
            width: 1000,
            height: 1000,
            sill,
        })
    };
    let id = add(&mut c, window(1000));
    close(walls(&c), whole - (0.9 * 2.1 + 1.0) * 0.2);
    // Two overlapping windows are one hole, not a negative wall.
    add(&mut c, window(1500));
    close(walls(&c), whole - (0.9 * 2.1 + 1.5) * 0.2);
    assert!(solids(&c, FULL).iter().any(|s| s.item == Some(id)));
}

#[test]
fn cut_walls_stop_at_the_cut() {
    let view = View {
        roof: false,
        lofts: false,
        cut: Some(1200),
        open_doors: false,
    };
    for s in solids(&Cabin::example(), view) {
        if matches!(s.material, Material::OuterWall | Material::InnerWall) {
            assert!(s.corners.iter().all(|c| c[2] <= 1200.0));
        }
        assert_ne!(s.material, Material::Roof);
        assert_ne!(s.material, Material::Loft);
    }
}

#[test]
fn every_piece_stays_in_its_footprint_however_turned() {
    for kind in FurnitureKind::ALL {
        for turns in 0..4 {
            for small in [false, true] {
                let mut c = Cabin::empty();
                let mut f = Furniture::new(kind, 2000, 1500);
                f.quarter_turns = turns;
                if small {
                    (f.width, f.depth, f.height) = (100, 100, 100);
                }
                let r = f.rect();
                let id = add(&mut c, Element::Furniture(f));
                let parts: Vec<_> = solids(&c, FULL)
                    .into_iter()
                    .filter(|s| s.item == Some(id))
                    .collect();
                assert!(!parts.is_empty());
                for corner in parts.iter().flat_map(|s| s.corners) {
                    let out = (f64::from(r.x0) - corner[0])
                        .max(corner[0] - f64::from(r.x1))
                        .max(f64::from(r.y0) - corner[1])
                        .max(corner[1] - f64::from(r.y1));
                    // The flue and a stove's door may stand out of a tiny piece.
                    assert!(out <= 30.0, "{kind:?} turned {turns}: {out}");
                    assert!(corner[2] >= 0.0 && corner.iter().all(|v| v.is_finite()));
                }
            }
        }
    }
}

#[test]
fn turning_four_times_is_no_turn() {
    let mut f = Furniture::new(FurnitureKind::Sofa, 1000, 1000);
    let start = f.clone();
    for _ in 0..4 {
        f.turn();
    }
    assert!((f.x - start.x).abs() <= 1 && (f.y - start.y).abs() <= 1);
    assert_eq!(f.rect().width(), start.rect().width());
    let r = Rect::sized(10, 20, 30, 40);
    assert_eq!(turned(turned(r, 100, 200, 1), 200, 100, 3), r);
}

#[test]
fn a_loft_needs_a_railing_where_one_can_fall() {
    let mut c = Cabin::example();
    assert!(!check(&c).has(Code::LoftNoRailing));
    let (id, mut l) = c.lofts().next().map(|(id, l)| (id, l.clone())).unwrap();
    // The stairs come up in the open side, which leaves a strip on each side of them.
    let sides = geometry::open_sides(&c, &l);
    assert_eq!(sides.len(), 2, "{sides:?}");
    assert_eq!((sides[0].y0, sides[0].y1), (200, 1850));
    assert_eq!((sides[1].y0, sides[1].y1), (2500, 4300));
    l.railing = 800;
    c.apply(Command::Update {
        id,
        element: Element::Loft(l.clone()),
    })
    .unwrap();
    assert!(check(&c).has(Code::LoftNoRailing));
    // From wall to wall there is nothing to fall from.
    l.width = 6200;
    assert!(geometry::open_sides(&c, &l).is_empty());
}

#[test]
fn an_escape_window_has_its_least_size() {
    for (width, height, fits) in [
        (900, 600, true),
        (899, 600, false),
        (1200, 599, false),
        (499, 1200, false),
        (500, 1000, true),
    ] {
        let mut c = Cabin::example();
        let (id, mut o) = c
            .openings()
            .find(|(_, o)| o.wall == WallRef::West)
            .map(|(id, o)| (id, o.clone()))
            .unwrap();
        (o.width, o.height) = (width, height);
        c.apply(Command::Update {
            id,
            element: Element::Opening(o),
        })
        .unwrap();
        let small = check(&c).has(Code::LoftWindowSmall);
        assert_eq!(!small, fits, "{width} x {height}");
    }
}

#[test]
fn steep_stairs_and_waste_water_are_asked_about() {
    let mut c = Cabin::example();
    assert!(check(&c).has(Code::SteepStairs) && check(&c).has(Code::WasteWater));
    let (id, mut f) = c
        .furniture()
        .find(|(_, f)| f.kind == FurnitureKind::StairChest)
        .map(|(id, f)| (id, f.clone()))
        .unwrap();
    // Eight steps of 238 mm on, but 237 mm up.
    (f.height, f.width) = (1900, 8 * 238);
    c.apply(Command::Update {
        id,
        element: Element::Furniture(f),
    })
    .unwrap();
    assert!(check(&c).has(Code::SteepStairs));
    // Five steps, 220 mm each way.
    let (id, mut f) = c
        .furniture()
        .find(|(i, _)| *i == id)
        .map(|(i, f)| (i, f.clone()))
        .unwrap();
    (f.height, f.width) = (1100, 1100);
    c.apply(Command::Update {
        id,
        element: Element::Furniture(f),
    })
    .unwrap();
    assert!(!check(&c).has(Code::SteepStairs));
    assert!(!check(&Cabin::empty()).has(Code::WasteWater));
}

#[test]
fn files_from_before_railings_still_open() {
    let old = Cabin::example()
        .to_json()
        .replace(",\n      \"railing\": 900", "");
    assert!(!old.contains("railing"));
    assert_eq!(
        Cabin::from_json(&old)
            .unwrap()
            .lofts()
            .next()
            .unwrap()
            .1
            .railing,
        0
    );
}

#[test]
fn a_change_from_elsewhere_is_one_undo_step() {
    let mut h = History::new(Cabin::example());
    h.take(Cabin::empty());
    assert_eq!(*h.cabin(), Cabin::empty());
    h.undo();
    assert_eq!(*h.cabin(), Cabin::example());
}

#[test]
fn the_store_keeps_cabins_by_name() {
    use store::{Store, good_name};
    let dir = std::env::temp_dir().join(format!("cabin-store-{}", std::process::id()));
    let store = Store::new(dir.clone());
    assert!(store.list().is_empty() && store.stamp("a").is_none());
    store.save("Järvi mökki", &Cabin::example()).unwrap();
    assert_eq!(store.list(), ["Järvi mökki"]);
    assert_eq!(store.load("Järvi mökki").unwrap(), Cabin::example());
    let before = store.stamp("Järvi mökki").unwrap();
    store.save("Järvi mökki", &Cabin::empty()).unwrap();
    assert_ne!(store.stamp("Järvi mökki").unwrap(), before);
    std::fs::remove_dir_all(&dir).unwrap();
    for good in ["Mökki 1", "a.b"] {
        assert!(good_name(good));
    }
    for bad in ["", ".x", "../x", "a/b", " a", "a:b", "a\n"] {
        assert!(!good_name(bad), "{bad:?}");
    }
}
