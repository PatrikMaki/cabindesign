//! Walking inside the cabin: keys and mouse move a person, and the 3D camera is their eyes.

use crate::{
    editor::{Editor, Layout},
    view3d::{SpaceCamera, SpaceRect, to_space},
};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow, RequestRedraw},
};
use bevy_egui::EguiContexts;
use cabin_core::walk::{EYES, Person, World as Surroundings};

/// Brisk walking and hurrying, in mm/s.
const WALK: f64 = 1700.0;
const HURRY: f64 = 3400.0;
/// Turning with the arrow keys, in radians a second.
const TURN: f64 = 2.0;
const LOOK: f64 = 0.0025;

pub struct Walk {
    pub person: Person,
    /// Clockwise from north, and up from the horizon.
    pub angle: f64,
    pub tilt: f64,
    /// The height of the eyes from the cabin's floor, which follows the feet smoothly.
    eyes: f64,
    /// The mouse turns the head without a button held.
    pub looking: bool,
    /// A drag that began in the view turns the head as well.
    held: bool,
    /// How far the mouse has moved since the button went down.
    dragged: f32,
    before: Layout,
    world: Surroundings,
    world_of: u64,
}

impl Walk {
    /// Forward and to the right, in mm.
    fn go(&mut self, forward: f64, right: f64) {
        let (sin, cos) = self.angle.sin_cos();
        let (dx, dy) = (sin * forward + cos * right, sin * right - cos * forward);
        self.world.walk(&mut self.person, dx, dy);
    }

    fn turn(&mut self, right: f64, up: f64) {
        self.angle = (self.angle + right).rem_euclid(std::f64::consts::TAU);
        self.tilt = (self.tilt + up).clamp(-1.5, 1.5);
    }

    pub fn headroom(&self) -> f64 {
        let p = &self.person;
        self.world.headroom(p.x, p.y, p.z)
    }

    /// Time goes on. Returns whether anything still moves.
    fn pass(&mut self, seconds: f64) -> bool {
        let falls = self.world.fall(&mut self.person, seconds);
        let goal = self.person.z + self.world.eyes(&self.person);
        self.eyes += (goal - self.eyes) * (1.0 - (-14.0 * seconds).exp());
        // The eyes never go through a ceiling on the way.
        self.eyes = self.eyes.min(self.person.z + self.headroom() - 60.0);
        falls || (goal - self.eyes).abs() > 1.0
    }
}

impl Editor {
    pub fn start_walk(&mut self) {
        let world = Surroundings::new(self.cabin());
        let Some((person, angle)) = world.entrance(self.cabin()) else {
            let text = "Sisällä ei ole tilaa seistä.";
            let text = self.lang.pick(text, "There is no room to stand inside.");
            self.notice = Some((text.into(), true));
            return;
        };
        let before = self.layout;
        if before == Layout::Plan {
            self.layout = Layout::Split;
        }
        self.selected = None;
        self.walk = Some(Walk {
            person,
            angle,
            tilt: -0.1,
            eyes: EYES,
            looking: false,
            held: false,
            dragged: 0.0,
            before,
            world,
            world_of: self.history.revision(),
        });
    }

    pub fn stop_walk(&mut self) {
        if let Some(walk) = self.walk.take()
            && walk.before == Layout::Plan
            && self.layout == Layout::Split
        {
            self.layout = Layout::Plan;
        }
    }
}

#[derive(Default)]
struct Keys {
    forward: f64,
    right: f64,
    turn: f64,
    hurry: bool,
}

fn keys(input: &mut ButtonInput<KeyCode>) -> Keys {
    use KeyCode as K;
    let moves = [
        K::KeyW,
        K::KeyA,
        K::KeyS,
        K::KeyD,
        K::ArrowUp,
        K::ArrowDown,
        K::ArrowLeft,
        K::ArrowRight,
    ];
    if input.any_pressed([K::SuperLeft, K::SuperRight, K::ControlLeft, K::ControlRight]) {
        // Cmd+S saves. A browser on a Mac never tells that the S came up again, so forget it here.
        for key in moves {
            input.reset(key);
        }
        return Keys::default();
    }
    let axis = |plus: &[K], minus: &[K]| {
        let on = |keys: &[K]| f64::from(u8::from(keys.iter().any(|k| input.pressed(*k))));
        on(plus) - on(minus)
    };
    Keys {
        forward: axis(&[K::KeyW, K::ArrowUp], &[K::KeyS, K::ArrowDown]),
        right: axis(&[K::KeyD], &[K::KeyA]),
        turn: axis(&[K::ArrowRight], &[K::ArrowLeft]),
        hurry: input.any_pressed([K::ShiftLeft, K::ShiftRight]),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn walk(
    mut contexts: EguiContexts,
    mut ed: ResMut<Editor>,
    space: Res<SpaceRect>,
    time: Res<Time<Real>>,
    mut input: ResMut<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut camera: Single<(&mut Transform, &mut Projection), With<SpaceCamera>>,
    mut window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut redraw: MessageWriter<RequestRedraw>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let ed = &mut *ed;
    if space.0.is_none() && ed.layout == Layout::Plan {
        ed.stop_walk();
    }
    let busy = ed.files.dialog.is_some() || ctx.wants_keyboard_input();
    if ed.walk.is_some() && !busy && input.just_pressed(KeyCode::Escape) {
        match ed.walk.as_mut() {
            Some(walk) if walk.looking => walk.looking = false,
            _ => ed.stop_walk(),
        }
    }
    let (view, lens) = &mut *camera;
    let looking = ed.walk.as_ref().is_some_and(|w| w.looking);
    let (window, cursor) = &mut *window;
    let grab = match looking {
        true => CursorGrabMode::Locked,
        false => CursorGrabMode::None,
    };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !looking;
    }
    let wide = match (&ed.walk, space.0) {
        (Some(_), Some(r)) => lens_for(r.width() / r.height().max(1.0)),
        _ => std::f32::consts::FRAC_PI_4,
    };
    if let Projection::Perspective(p) = &mut **lens
        && p.fov != wide
    {
        p.fov = wide;
        p.near = if ed.walk.is_some() { 0.02 } else { 0.1 };
    }

    let revision = ed.history.revision();
    let changed = ed.walk.as_ref().is_some_and(|w| w.world_of != revision);
    let world = changed.then(|| Surroundings::new(ed.cabin()));
    let Some(walk) = ed.walk.as_mut() else {
        return Ok(());
    };
    if let Some(world) = world {
        (walk.world, walk.world_of) = (world, revision);
    }

    // The mouse: a drag turns the head, and a click lets go of the button.
    let left = MouseButton::Left;
    let inside = space.0.is_some_and(|r| {
        ctx.pointer_latest_pos()
            .is_some_and(|p| r.shrink(4.0).contains(p))
    }) && !ctx.is_pointer_over_area();
    if buttons.just_pressed(left) {
        (walk.held, walk.dragged) = (inside && !busy, 0.0);
    }
    if walk.held || walk.looking {
        let by = motion.delta;
        walk.dragged += by.length();
        // Dragging pulls the picture along; looking about turns towards the movement.
        let sign = if walk.looking { 1.0 } else { -1.0 };
        walk.turn(
            sign * f64::from(by.x) * LOOK,
            -sign * f64::from(by.y) * LOOK,
        );
    }
    if buttons.just_released(left) {
        if walk.held && !walk.looking && walk.dragged < 4.0 {
            walk.looking = true;
        }
        walk.held = false;
    }
    if busy
        || !window.focused
        || lost_pointer(
            walk.looking && grab == CursorGrabMode::Locked,
            time.elapsed_secs_f64(),
        )
    {
        walk.looking = false;
    }

    // After a rest the first frame may be a second long.
    let seconds = time.delta_secs_f64().min(0.05);
    let keys = if busy {
        Keys::default()
    } else {
        keys(&mut input)
    };
    walk.turn(keys.turn * TURN * seconds, 0.0);
    let mut speed = if keys.hurry { HURRY } else { WALK };
    if walk.world.on_ladder(&walk.person) {
        speed *= 0.2;
    }
    let both = keys.forward.hypot(keys.right).max(1.0);
    walk.go(
        keys.forward / both * speed * seconds,
        keys.right / both * speed * seconds,
    );
    let moves = walk.pass(seconds);
    if moves || keys.forward != 0.0 || keys.right != 0.0 || keys.turn != 0.0 {
        redraw.write(RequestRedraw);
    }

    let eyes = [walk.person.x, walk.person.y, walk.eyes];
    let (angle, tilt) = (walk.angle as f32, walk.tilt as f32);
    **view = Transform::from_translation(to_space(&ed.cabin().building, eyes))
        .with_rotation(Quat::from_rotation_y(-angle) * Quat::from_rotation_x(tilt));
    Ok(())
}

/// The upright angle of view: taller in a narrow view, so that one still sees to the sides.
fn lens_for(aspect: f32) -> f32 {
    let across: f32 = 1.3;
    (2.0 * ((across / 2.0).tan() / aspect.max(0.1)).atan()).clamp(1.1, 1.6)
}

/// In a browser Esc frees the pointer without telling the app. Catching it takes a moment, and the
/// browser may refuse: then a new click tries again.
#[cfg(target_arch = "wasm32")]
fn lost_pointer(wanted: bool, now: f64) -> bool {
    use std::cell::Cell;
    thread_local!(static WAITS_UNTIL: Cell<Option<f64>> = const { Cell::new(None) });
    if !wanted {
        WAITS_UNTIL.set(None);
        return false;
    }
    if crate::web::has_pointer() {
        WAITS_UNTIL.set(Some(now));
        return false;
    }
    let until = WAITS_UNTIL.get().unwrap_or(now + 0.7);
    WAITS_UNTIL.set(Some(until));
    now > until
}

#[cfg(not(target_arch = "wasm32"))]
fn lost_pointer(_: bool, _: f64) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use cabin_core::{Cabin, Command};

    fn walking() -> Editor {
        let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
        ed.start_walk();
        ed
    }

    #[test]
    fn forward_is_where_one_looks() {
        for (angle, x, y) in [(0.0, 0.0, -100.0), (90.0, 100.0, 0.0), (270.0, -100.0, 0.0)] {
            let mut ed = walking();
            let walk = ed.walk.as_mut().unwrap();
            walk.angle = f64::to_radians(angle);
            let from = walk.person;
            walk.go(100.0, 0.0);
            assert!((walk.person.x - from.x - x).abs() < 0.01);
            assert!((walk.person.y - from.y - y).abs() < 0.01);
        }
        let mut ed = walking();
        let walk = ed.walk.as_mut().unwrap();
        let from = walk.person;
        walk.go(0.0, 100.0);
        assert!(
            (walk.person.x - from.x - 100.0).abs() < 0.01,
            "right is east"
        );
    }

    #[test]
    fn the_eyes_settle_and_the_drawing_rests() {
        let mut ed = walking();
        let walk = ed.walk.as_mut().unwrap();
        walk.eyes = 1000.0;
        let frames = (0..200).take_while(|_| walk.pass(0.016)).count();
        assert!((10..100).contains(&frames) && (walk.eyes - EYES).abs() < 2.0);
    }

    #[test]
    fn a_narrow_view_is_taller() {
        assert!(lens_for(0.5) > lens_for(1.0) && lens_for(1.0) > lens_for(1.8));
    }

    #[test]
    fn the_layout_comes_back() {
        let mut ed = Editor::new(Cabin::example(), Files::new("unused".into()));
        ed.layout = Layout::Plan;
        ed.start_walk();
        assert!(ed.layout == Layout::Split);
        ed.stop_walk();
        assert!(ed.layout == Layout::Plan && ed.walk.is_none());
    }

    #[test]
    fn cmd_s_does_not_leave_one_walking() {
        let mut input = ButtonInput::default();
        input.press(KeyCode::SuperLeft);
        input.press(KeyCode::KeyS);
        keys(&mut input);
        input.release(KeyCode::SuperLeft);
        assert_eq!(keys(&mut input).forward, 0.0);
        input.press(KeyCode::KeyW);
        assert_eq!(keys(&mut input).forward, 1.0);
    }

    #[test]
    fn another_cabin_is_walked_from_its_door() {
        let mut ed = walking();
        ed.apply(Command::SetName { name: "x".into() });
        assert!(ed.walk.is_some());
        ed.history.reset(Cabin::empty());
        ed.start_walk();
        assert!(ed.walk.is_some());
    }
}
