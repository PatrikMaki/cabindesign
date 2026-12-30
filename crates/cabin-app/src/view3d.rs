//! The 3D view: the core's solids as meshes, and a camera that goes round the cabin.

use crate::editor::Editor;
use bevy::{
    asset::RenderAssetUsages,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    mesh::PrimitiveTopology,
    platform::collections::HashMap,
    prelude::*,
    window::PrimaryWindow,
};
use bevy_egui::{EguiContexts, egui};
use cabin_core::{
    Building, Id,
    geometry::{Material as Stuff, Solid, View, solids},
};

/// Where on the window the 3D view is, in egui points. `None`: it is not shown.
#[derive(Resource, Default)]
pub struct SpaceRect(pub Option<egui::Rect>);

#[derive(Component)]
pub struct SpaceCamera;

#[derive(Component)]
pub struct CabinMesh;

#[derive(Component)]
pub struct Ground;

/// Lights the rooms while one walks inside.
#[derive(Component)]
pub struct Lamp;

#[derive(Resource)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    /// A drag that began in the view, and goes on wherever the pointer is.
    held: bool,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.6,
            pitch: 0.75,
            distance: 12.0,
            target: Vec3::new(0.0, 1.0, 0.0),
            held: false,
        }
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        SpaceCamera,
        Camera3d::default(),
        Transform::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb(0.70, 0.80, 0.88)),
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            shadows_enabled: true,
            ..default()
        },
        // From the south-west, the Finnish afternoon sun.
        Transform::from_xyz(-5.0, 9.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
        bevy::light::CascadeShadowConfigBuilder {
            maximum_distance: 50.0,
            first_cascade_far_bound: 15.0,
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        Lamp,
        PointLight {
            intensity: 120_000.0,
            range: 20.0,
            radius: 0.1,
            ..default()
        },
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.spawn((
        Ground,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(80.0, 80.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.47, 0.28),
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::default(),
    ));
}

/// From the model's millimetres (x east, y south, z up) to metres round the cabin's middle.
pub fn to_space(b: &Building, p: [f64; 3]) -> Vec3 {
    Vec3::new(
        (p[0] - f64::from(b.width) / 2.0) as f32,
        p[2] as f32,
        (p[1] - f64::from(b.depth) / 2.0) as f32,
    ) / 1000.0
}

const FACES: [[usize; 4]; 6] = [
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
];

/// One mesh of many solids, each side flat and facing out.
fn mesh_of(b: &Building, solids: &[Solid]) -> Mesh {
    let mut positions: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    for solid in solids {
        let corners = solid.corners.map(|c| to_space(b, c));
        let middle = corners.iter().sum::<Vec3>() / 8.0;
        for face in FACES {
            let q = face.map(|i| corners[i]);
            for [i, j, k] in [[0, 1, 2], [0, 2, 3]] {
                let (p, mut r, mut s) = (q[i], q[j], q[k]);
                let mut normal = (r - p).cross(s - p);
                if normal.length() < 1e-9 {
                    continue;
                }
                if normal.dot(p - middle) < 0.0 {
                    (r, s) = (s, r);
                    normal = -normal;
                }
                positions.extend([p, r, s]);
                normals.extend([normal.normalize(); 3]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

fn material_of(stuff: Stuff, chosen: bool) -> StandardMaterial {
    let (r, g, b, rough) = match stuff {
        Stuff::OuterWall => (0.80, 0.66, 0.48, 0.9),
        Stuff::InnerWall => (0.90, 0.86, 0.78, 0.9),
        Stuff::Floor => (0.72, 0.56, 0.38, 0.7),
        Stuff::Loft => (0.82, 0.68, 0.46, 0.8),
        Stuff::Roof => (0.20, 0.21, 0.23, 0.8),
        Stuff::Ceiling => (0.86, 0.76, 0.60, 0.9),
        Stuff::Glass => (0.65, 0.82, 0.92, 0.1),
        Stuff::Door => (0.30, 0.42, 0.38, 0.7),
        Stuff::Wood => (0.76, 0.58, 0.38, 0.7),
        Stuff::DarkWood => (0.42, 0.29, 0.19, 0.7),
        Stuff::Textile => (0.33, 0.45, 0.52, 1.0),
        Stuff::Bedding => (0.92, 0.91, 0.88, 1.0),
        Stuff::Tatami => (0.70, 0.73, 0.46, 1.0),
        Stuff::Metal => (0.16, 0.16, 0.17, 0.5),
        Stuff::Ceramic => (0.93, 0.94, 0.95, 0.3),
        Stuff::Alert => (0.85, 0.20, 0.12, 0.5),
    };
    let glass = stuff == Stuff::Glass;
    StandardMaterial {
        base_color: Color::srgba(r, g, b, if glass { 0.35 } else { 1.0 }),
        alpha_mode: if glass {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        perceptual_roughness: rough,
        emissive: if chosen {
            LinearRgba::rgb(0.03, 0.18, 0.45)
        } else {
            LinearRgba::BLACK
        },
        ..default()
    }
}

/// Builds the meshes anew when the cabin, the choice or the view settings change.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn rebuild(
    mut commands: Commands,
    ed: Res<Editor>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<CabinMesh>>,
    mut ground: Single<&mut Transform, With<Ground>>,
    mut lamp: Single<(&mut Transform, &mut Visibility), (With<Lamp>, Without<Ground>)>,
    mut done: Local<Option<(u64, Option<Id>, View)>>,
    mut palette: Local<HashMap<(Stuff, bool), Handle<StandardMaterial>>>,
) {
    let view = View {
        roof: ed.show_roof || ed.walk.is_some(),
        lofts: ed.show_lofts || ed.walk.is_some(),
        cut: ed.low_walls.then_some(1200).filter(|_| ed.walk.is_none()),
        open_doors: ed.walk.is_some(),
    };
    let now = (ed.history.revision(), ed.selected, view);
    if done.replace(now) == Some(now) {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let b = &ed.cabin().building;
    let mut groups: HashMap<(Stuff, bool), Vec<Solid>> = HashMap::default();
    for solid in solids(ed.cabin(), view) {
        let chosen = solid.item.is_some() && solid.item == ed.selected;
        groups
            .entry((solid.material, chosen))
            .or_default()
            .push(solid);
    }
    for (key, group) in groups {
        let material = palette
            .entry(key)
            .or_insert_with(|| materials.add(material_of(key.0, key.1)));
        let mut part = commands.spawn((
            CabinMesh,
            Mesh3d(meshes.add(mesh_of(b, &group))),
            MeshMaterial3d(material.clone()),
        ));
        if key.0 == Stuff::Glass {
            // The sun shines in.
            part.insert(bevy::light::NotShadowCaster);
        }
    }
    let (x, y) = (f64::from(b.width) / 2.0, f64::from(b.depth) / 2.0);
    lamp.0.translation = to_space(b, [x, y, b.roof_height(x, y) - 400.0]);
    *lamp.1 = match ed.walk.is_some() {
        true => Visibility::Visible,
        false => Visibility::Hidden,
    };
    ground.translation.y = -(b.floor_thickness as f32) / 1000.0 - 0.005;
}

#[allow(clippy::too_many_arguments)]
pub fn orbit(
    mut contexts: EguiContexts,
    ed: Res<Editor>,
    space: Res<SpaceRect>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut orbit: ResMut<Orbit>,
    mut camera: Single<&mut Transform, With<SpaceCamera>>,
) -> Result {
    if ed.walk.is_some() {
        orbit.held = false;
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let inside = space.0.is_some_and(|r| {
        ctx.pointer_latest_pos()
            .is_some_and(|p| r.shrink(4.0).contains(p))
    }) && !ctx.is_pointer_over_area();
    let (turn, pan) = (MouseButton::Left, MouseButton::Right);
    if buttons.any_just_pressed([turn, pan]) {
        orbit.held = inside;
    }
    if !buttons.any_pressed([turn, pan]) {
        orbit.held = false;
    }
    if orbit.held {
        let by = motion.delta;
        if buttons.pressed(turn) {
            orbit.yaw -= by.x * 0.006;
            orbit.pitch = (orbit.pitch + by.y * 0.006).clamp(-0.05, 1.55);
        } else {
            let step = orbit.distance * 0.0012;
            let shift = camera.right() * -by.x * step + camera.up() * by.y * step;
            orbit.target = (orbit.target + shift).clamp(Vec3::splat(-12.0), Vec3::splat(12.0));
        }
    }
    if inside {
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y * 0.1,
            MouseScrollUnit::Pixel => scroll.delta.y * 0.003,
        };
        orbit.distance = (orbit.distance * (-lines).exp()).clamp(1.5, 45.0);
    }
    // In a narrow view the camera stands further off, so the cabin still fits.
    let narrow = space
        .0
        .map_or(1.0, |r| (1.3 * r.height() / r.width().max(1.0)).max(1.0));
    let away = Quat::from_rotation_y(orbit.yaw) * Quat::from_rotation_x(-orbit.pitch) * Vec3::Z;
    let mut place = Transform::from_translation(orbit.target + away * orbit.distance * narrow);
    place.look_at(orbit.target, Vec3::Y);
    **camera = place;
    Ok(())
}

/// Keeps the 3D picture in the space the panels leave.
pub fn fit_viewport(
    mut contexts: EguiContexts,
    space: Res<SpaceRect>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Camera, With<SpaceCamera>>,
) -> Result {
    let scale = contexts.ctx_mut()?.pixels_per_point();
    let whole = window.physical_size();
    // Hidden under the plan the camera goes on drawing, so the window is always cleared.
    let viewport = space.0.and_then(|r| {
        let min = UVec2::new((r.min.x * scale) as u32, (r.min.y * scale) as u32);
        let max = UVec2::new((r.max.x * scale) as u32, (r.max.y * scale) as u32).min(whole);
        (max.x > min.x + 8 && max.y > min.y + 8).then(|| bevy::camera::Viewport {
            physical_position: min,
            physical_size: max - min,
            ..default()
        })
    });
    let same = match (&camera.viewport, &viewport) {
        (Some(a), Some(b)) => {
            a.physical_position == b.physical_position && a.physical_size == b.physical_size
        }
        (None, None) => true,
        _ => false,
    };
    if !same {
        camera.viewport = viewport;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cabin_core::Cabin;

    #[test]
    fn every_side_faces_out() {
        let cabin = Cabin::example();
        let view = View {
            roof: true,
            lofts: true,
            cut: None,
            open_doors: false,
        };
        for solid in solids(&cabin, view) {
            let b = &cabin.building;
            let middle = solid.corners.iter().map(|c| to_space(b, *c)).sum::<Vec3>() / 8.0;
            let mesh = mesh_of(b, std::slice::from_ref(&solid));
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .unwrap();
            assert!(!positions.is_empty() && positions.len() <= 36);
            for t in positions.chunks(3) {
                let [p, q, r] = [t[0], t[1], t[2]].map(Vec3::from);
                assert!((q - p).cross(r - p).dot(p - middle) > 0.0);
            }
        }
    }

    #[test]
    fn south_is_towards_the_viewer_and_up_is_up() {
        let b = Cabin::empty().building;
        let south_east = to_space(&b, [f64::from(b.width), f64::from(b.depth), 1000.0]);
        assert_eq!(south_east, Vec3::new(3.3, 1.0, 2.25));
    }
}
