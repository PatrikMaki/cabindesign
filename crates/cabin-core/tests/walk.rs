use cabin_core::{
    walk::{Person, World},
    *,
};

struct Walker {
    world: World,
    at: Person,
}

impl Walker {
    fn new(cabin: &Cabin) -> Self {
        let world = World::new(cabin);
        let (at, _) = world.entrance(cabin).unwrap();
        Self { world, at }
    }
    /// Walks straight towards a point, as with a key held down. Returns whether it got there.
    fn to(&mut self, x: f64, y: f64) -> bool {
        for _ in 0..2000 {
            let (dx, dy) = (x - self.at.x, y - self.at.y);
            let far = dx.hypot(dy);
            if far < 1.0 {
                return true;
            }
            let step = far.min(25.0) / far;
            let went = self.world.walk(&mut self.at, dx * step, dy * step);
            self.land();
            if went < 0.01 {
                return false;
            }
        }
        false
    }
    fn land(&mut self) {
        while self.world.fall(&mut self.at, 0.016) {}
    }
}

fn with(furniture: Furniture) -> Cabin {
    let mut history = History::new(Cabin::empty());
    let element = Element::Furniture(furniture);
    history.apply(Command::Add { element }).unwrap();
    history.cabin().clone()
}

#[test]
fn one_begins_inside_the_door_looking_in() {
    let cabin = Cabin::example();
    let (person, angle) = World::new(&cabin).entrance(&cabin).unwrap();
    assert_eq!(
        (person.x, person.y, person.z, angle),
        (3150.0, 3800.0, 0.0, 0.0)
    );
}

#[test]
fn walls_and_windows_stop_but_doors_do_not() {
    let mut w = Walker::new(&Cabin::example());
    assert!(!w.to(3150.0, -2000.0), "the stairs or the north wall");
    let mut w = Walker::new(&Cabin::empty());
    assert!(!w.to(9000.0, 3800.0) && (w.at.x - 6200.0).abs() < 25.0);
    // Out of the door and down to the ground, and back in.
    let mut w = Walker::new(&Cabin::empty());
    assert!(w.to(3150.0, 6000.0) && w.at.z == -300.0);
    assert!(w.to(3150.0, 3800.0) && w.at.z == 0.0);
}

#[test]
fn a_wall_is_slid_along() {
    let mut w = Walker::new(&Cabin::empty());
    w.to(6000.0, 3800.0);
    w.world.walk(&mut w.at, 1000.0, -1000.0);
    assert!((w.at.y - 2800.0).abs() < 1.0 && w.at.x < 6201.0);
}

#[test]
fn the_stairs_go_up_to_the_loft_and_down() {
    let mut w = Walker::new(&Cabin::example());
    assert!(w.to(3950.0, 3800.0) && w.to(3950.0, 2175.0));
    assert!(w.to(1800.0, 2175.0), "{:?}", w.at);
    assert_eq!(w.at.z, 2300.0);
    // The loft is too low to stand on, and lowest by the eaves.
    assert!((w.world.headroom(1200.0, 2250.0, 2300.0) - 1599.0).abs() < 1.0);
    assert!(w.world.eyes(&w.at) < 1500.0);
    assert!(!w.to(1800.0, 250.0) && w.at.z == 2300.0);
    // The railing holds.
    let mut w2 = Walker::new(&Cabin::example());
    (w2.at.x, w2.at.y, w2.at.z) = (1800.0, 3200.0, 2300.0);
    assert!(!w2.to(3000.0, 3200.0) && w2.at.z == 2300.0);
    assert!(w.to(1800.0, 2175.0) && w.to(3950.0, 2175.0) && w.at.z == 0.0);
}

#[test]
fn a_ladder_is_climbed_from_the_front_only() {
    let mut cabin = Cabin::example();
    let mut ladder = Furniture::new(FurnitureKind::Ladder, 2000, 1950);
    ladder.quarter_turns = 3;
    for item in &mut cabin.items {
        if let Element::Furniture(f) = &mut item.element
            && f.kind == FurnitureKind::StairChest
        {
            *f = ladder.clone();
        }
    }
    let mut w = Walker::new(&cabin);
    assert!(w.to(3150.0, 2175.0));
    assert!(w.to(2300.0, 2175.0) && w.world.on_ladder(&w.at));
    assert!((w.at.z - 1150.0).abs() < 30.0, "{:?}", w.at);
    assert!(w.to(1800.0, 2175.0) && w.at.z == 2300.0, "{:?}", w.at);
    assert!(w.to(3150.0, 2175.0) && w.at.z == 0.0);
    // Its side is in the way.
    assert!(w.to(2150.0, 3300.0) && !w.to(2150.0, 2175.0));
    assert_eq!(w.at.z, 0.0);
}

#[test]
fn one_steps_on_a_platform_but_not_on_a_table_or_a_sofa_back() {
    let mut w = Walker::new(&with(Furniture::new(
        FurnitureKind::TatamiPlatform,
        200,
        200,
    )));
    assert!(w.to(1000.0, 1000.0) && w.at.z == 400.0);
    let mut w = Walker::new(&with(Furniture::new(FurnitureKind::Table, 2500, 1500)));
    assert!(!w.to(3150.0, 1900.0) && w.at.z == 0.0);
    // Onto the seat from the front (south), and no further.
    let mut w = Walker::new(&with(Furniture::new(FurnitureKind::Sofa, 2200, 1500)));
    assert!(!w.to(3150.0, 500.0) && w.at.z == 400.0, "{:?}", w.at);
}

#[test]
fn without_a_railing_one_falls_off() {
    let mut cabin = Cabin::example();
    for item in &mut cabin.items {
        if let Element::Loft(l) = &mut item.element {
            l.railing = 0;
        }
    }
    let mut w = Walker::new(&cabin);
    (w.at.x, w.at.y, w.at.z) = (1800.0, 3200.0, 2300.0);
    assert!(w.to(3000.0, 3200.0) && w.at.z == 0.0);
}

#[test]
fn one_walks_out_of_a_bed_put_on_them() {
    let mut cabinet = Furniture::new(FurnitureKind::Cabinet, 2750, 3500);
    cabinet.height = 2000;
    let mut w = Walker::new(&Cabin::empty());
    w.world = World::new(&with(cabinet));
    assert!(w.to(3150.0, 2500.0) && w.at.z == 0.0);
}

#[test]
fn a_full_cabin_has_no_entrance() {
    let mut cabinet = Furniture::new(FurnitureKind::Cabinet, 200, 200);
    (cabinet.width, cabinet.depth) = (6200, 4100);
    let cabin = with(cabinet);
    assert!(World::new(&cabin).entrance(&cabin).is_none());
}
