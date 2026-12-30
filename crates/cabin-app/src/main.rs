//! Cabindesign: design a small cabin in 2D and 3D.

// The packaged program opens no console window of its own on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;
mod files;
mod plan;
mod ui;
mod view3d;
mod walk;
#[cfg(target_arch = "wasm32")]
mod web;

use bevy::{
    camera::{CameraOutputMode, visibility::RenderLayers},
    prelude::*,
    render::{
        render_resource::BlendState,
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    winit::{UpdateMode, WinitSettings},
};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext,
};
use cabin_core::{Cabin, FurnitureKind, Lang, store::Store};
use editor::{Editor, Layout};
use files::Files;
use std::{path::PathBuf, time::Duration};
use view3d::{Orbit, SpaceRect};

const HELP: &str = "\
cabindesign [FILE.json]

  --dir FOLDER         where cabins are saved (default: ~/Documents/Cabindesign)
  --lang fi|en         language
  --view 2d|split|3d   which views to show
  --roof               show the roof
  --walk               begin walking inside
  --screenshot FILE    save a picture of the window as PNG and quit
  --select KIND        with --screenshot: choose the first piece of this kind (e.g. sofa)";

#[derive(Default)]
struct Args {
    file: Option<PathBuf>,
    dir: Option<PathBuf>,
    lang: Lang,
    layout: Option<Layout>,
    roof: bool,
    walk: bool,
    screenshot: Option<PathBuf>,
    select: Option<FurnitureKind>,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--dir" => out.dir = Some(value()?.into()),
            "--roof" => out.roof = true,
            "--walk" => out.walk = true,
            "--screenshot" => out.screenshot = Some(value()?.into()),
            "--lang" => {
                out.lang = match value()?.as_str() {
                    "fi" => Lang::Fi,
                    "en" => Lang::En,
                    other => return Err(format!("unknown language {other}")),
                }
            }
            "--view" => {
                out.layout = Some(match value()?.as_str() {
                    "2d" => Layout::Plan,
                    "split" => Layout::Split,
                    "3d" => Layout::Space,
                    other => return Err(format!("unknown view {other}")),
                })
            }
            "--select" => {
                let name = value()?;
                out.select = FurnitureKind::ALL
                    .into_iter()
                    .find(|k| k.name(Lang::En).to_lowercase() == name.to_lowercase());
                if out.select.is_none() {
                    return Err(format!("unknown kind {name}"));
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            file => out.file = Some(file.into()),
        }
    }
    Ok(out)
}

/// Opens the given file, or the work left from last time, or the example.
fn first_editor(args: &Args) -> Result<Editor, String> {
    let mut files = Files::new(args.dir.clone().unwrap_or_else(Store::default_dir));
    if let Some(path) = &args.file {
        let cabin =
            cabin_core::store::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Saving goes back to the same file.
        if path.extension().is_some_and(|e| e == "json")
            && let (Some(dir), Some(stem)) = (path.parent(), path.file_stem())
        {
            files.store.dir = match dir.as_os_str().is_empty() {
                true => ".".into(),
                false => dir.to_owned(),
            };
            files.name = stem.to_str().map(str::to_owned);
            files.seen = files.name.as_ref().and_then(|n| files.store.stamp(n));
        }
        return Ok(Editor::new(cabin, files));
    }
    if args.screenshot.is_some() {
        return Ok(Editor::new(Cabin::example(), files));
    }
    match files.resume() {
        Some(Ok(cabin)) => Ok(Editor::new(cabin, files)),
        Some(Err(error)) => {
            files.keep_bad_autosave();
            (files.name, files.saved) = (None, Some(0));
            let mut ed = Editor::new(Cabin::example(), files);
            ed.notice = Some((format!("autosave: {error}"), true));
            Ok(ed)
        }
        None => Ok(Editor::new(Cabin::example(), files)),
    }
}

#[derive(Resource)]
struct Shot {
    path: PathBuf,
    frames: u32,
}

fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return;
    }
    let (args, mut ed) = match parse(std::env::args().skip(1))
        .and_then(|args| first_editor(&args).map(|ed| (args, ed)))
    {
        Ok(ready) => ready,
        Err(error) => {
            eprintln!("{error}\n\n{HELP}");
            std::process::exit(2);
        }
    };
    ed.lang = args.lang;
    #[cfg(target_arch = "wasm32")]
    {
        ed.lang = web::language();
    }
    ed.layout = args.layout.unwrap_or(Layout::Split);
    ed.show_roof = args.roof;
    if let Some(kind) = args.select {
        let first = ed.cabin().furniture().find(|(_, f)| f.kind == kind);
        ed.selected = first.map(|(id, _)| id);
    }

    if args.walk {
        ed.start_walk();
    }

    let mut app = App::new();
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Cabindesign".into(),
            resolution: (1500, 900).into(),
            // In a browser: fill the page, and leave the browser's own keys to it.
            canvas: Some("#cabindesign".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: false,
            ..default()
        }),
        ..default()
    });
    // With a render thread of its own the program sometimes hangs when it closes: the two threads
    // wait for each other. There is not much to draw, so one will do.
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    app.add_plugins(plugins)
        .add_plugins(EguiPlugin::default())
        .insert_resource(GlobalAmbientLight {
            brightness: 700.0,
            ..default()
        })
        .insert_resource(ed)
        .init_resource::<SpaceRect>()
        .init_resource::<Orbit>()
        .add_systems(Startup, (setup_egui, view3d::setup))
        .add_systems(Update, (walk::walk, view3d::orbit, view3d::rebuild).chain())
        .add_systems(
            EguiPrimaryContextPass,
            (draw_ui, view3d::fit_viewport).chain(),
        );
    if let Some(path) = args.screenshot {
        app.insert_resource(Shot { path, frames: 0 })
            .insert_resource(WinitSettings::continuous())
            .add_systems(Update, take_shot);
    } else {
        // Draws only when something happens, to save the battery.
        // Once a second it looks whether another program has changed the open cabin.
        app.insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_secs(1)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs(1)),
        })
        .add_systems(First, look_for_changes)
        .add_systems(Last, autosave);
    }
    app.run();
}

/// egui gets a camera of its own over the whole window; the 3D one has only its part.
fn setup_egui(mut commands: Commands, mut settings: ResMut<EguiGlobalSettings>) {
    settings.auto_create_primary_context = false;
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

fn draw_ui(
    mut contexts: EguiContexts,
    mut ed: ResMut<Editor>,
    mut space: ResMut<SpaceRect>,
) -> Result {
    space.0 = ui::ui(contexts.ctx_mut()?, &mut ed);
    Ok(())
}

fn look_for_changes(mut ed: ResMut<Editor>, mut last: Local<Duration>, time: Res<Time<Real>>) {
    if time.elapsed().saturating_sub(*last) >= Duration::from_millis(500) {
        *last = time.elapsed();
        #[cfg(target_arch = "wasm32")]
        ui::take_picked_file(&mut ed);
        ed.look_for_changes();
    }
}

fn autosave(mut ed: ResMut<Editor>, buttons: Res<ButtonInput<MouseButton>>) {
    let revision = ed.history.revision();
    if buttons.get_pressed().next().is_some() {
        return;
    }
    let mut done = Ok(());
    if ed.files.autosaved != revision {
        // Tried once for each change, so a full disk does not make it try on every frame.
        ed.files.autosaved = revision;
        done = ed.files.autosave(ed.cabin());
    }
    if let Err(error) = done.and(ed.files.keep_session(revision)) {
        ed.notice = Some((format!("autosave: {error}"), true));
    }
}

fn take_shot(mut commands: Commands, mut shot: ResMut<Shot>) {
    shot.frames += 1;
    if shot.frames == 60 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.path.clone()))
            .observe(
                |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cabin_core::Command;

    fn args(list: &[&str]) -> Result<Args, String> {
        parse(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn arguments() {
        let a = args(&["--view", "3d", "--lang", "en", "x.json", "--roof"]).unwrap();
        assert!(a.roof && a.layout == Some(Layout::Space) && a.lang == Lang::En);
        assert_eq!(a.file, Some("x.json".into()));
        assert!(args(&["--view"]).is_err());
        assert!(args(&["--nope"]).is_err());
    }

    /// A folder of its own for each test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("cabindesign-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }
        fn args(&self) -> Args {
            Args {
                dir: Some(self.0.clone()),
                ..default()
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn name(ed: &mut Editor, name: &str) {
        ed.apply(Command::SetName { name: name.into() });
        ed.history.end_gesture();
    }

    /// Saves as the app does.
    fn save(ed: &mut Editor, file: &str) {
        ed.files.store.save(file, ed.cabin()).unwrap();
        ed.files.name = Some(file.into());
        ed.files.seen = ed.files.store.stamp(file);
        ed.files.saved = Some(ed.history.revision());
    }

    fn close(ed: &mut Editor) {
        ed.files.autosave(ed.cabin()).unwrap();
        ed.files.keep_session(ed.history.revision()).unwrap();
    }

    fn change_elsewhere(ed: &Editor, file: &str, name: &str) {
        let mut cabin = ed.files.store.load(file).unwrap();
        cabin.name = name.into();
        ed.files.store.save(file, &cabin).unwrap();
    }

    #[test]
    fn unsaved_work_comes_back_with_its_file() {
        let folder = Folder::new("unsaved");
        let mut ed = first_editor(&folder.args()).unwrap();
        save(&mut ed, "Järvi");
        name(&mut ed, "Koe");
        close(&mut ed);
        let again = first_editor(&folder.args()).unwrap();
        assert_eq!(again.cabin().name, "Koe");
        assert_eq!(again.files.name.as_deref(), Some("Järvi"));
        assert_eq!(again.files.saved, None);
    }

    #[test]
    fn saved_work_comes_back_as_others_left_it() {
        let folder = Folder::new("saved");
        let mut ed = first_editor(&folder.args()).unwrap();
        save(&mut ed, "Järvi");
        close(&mut ed);
        change_elsewhere(&ed, "Järvi", "Tekoäly");
        let mut again = first_editor(&folder.args()).unwrap();
        assert_eq!(again.cabin().name, "Tekoäly");
        assert_eq!(again.files.saved, Some(0));
        again.look_for_changes();
        assert!(again.files.dialog.is_none() && !again.history.can_undo());
    }

    #[test]
    fn a_broken_automatic_copy_is_put_aside() {
        let folder = Folder::new("broken");
        std::fs::create_dir_all(&folder.0).unwrap();
        std::fs::write(folder.0.join(".autosave.json"), "{").unwrap();
        assert!(first_editor(&folder.args()).unwrap().notice.is_some());
        assert!(folder.0.join(".autosave-unreadable.json").exists());
    }

    #[test]
    fn a_file_can_be_named() {
        let folder = Folder::new("named");
        let mut ed = first_editor(&folder.args()).unwrap();
        save(&mut ed, "Järvi");
        let mut start = folder.args();
        start.file = Some(folder.0.join("Järvi.json"));
        let mut opened = first_editor(&start).unwrap();
        assert_eq!(opened.files.name.as_deref(), Some("Järvi"));
        opened.look_for_changes();
        assert!(opened.notice.is_none());
        start.file = Some(folder.0.join("missing.json"));
        assert!(first_editor(&start).is_err());
    }

    #[test]
    fn changes_from_elsewhere_show_and_can_be_undone() {
        let folder = Folder::new("elsewhere");
        let mut ed = first_editor(&folder.args()).unwrap();
        save(&mut ed, "Järvi");
        let mine = ed.cabin().name.clone();
        ed.look_for_changes();
        assert!(ed.notice.is_none());
        change_elsewhere(&ed, "Järvi", "Tekoäly");
        ed.look_for_changes();
        assert_eq!(ed.cabin().name, "Tekoäly");
        assert_eq!(ed.files.saved, Some(ed.history.revision()));
        ed.undo();
        assert_eq!(ed.cabin().name, mine);
        // Undone here, it is unsaved work, and the file does not come back by itself.
        ed.look_for_changes();
        assert_eq!(ed.cabin().name, mine);
        assert!(ed.files.dialog.is_none());
    }

    #[test]
    fn unsaved_work_is_never_replaced_unasked() {
        let folder = Folder::new("conflict");
        let mut ed = first_editor(&folder.args()).unwrap();
        save(&mut ed, "Järvi");
        name(&mut ed, "Oma");
        change_elsewhere(&ed, "Järvi", "Tekoäly");
        ed.look_for_changes();
        assert_eq!(ed.cabin().name, "Oma");
        let Some(files::Dialog::Changed { theirs, stamp }) = ed.files.dialog.take() else {
            panic!("it should ask");
        };
        ed.take_theirs(*theirs, stamp);
        assert_eq!(ed.cabin().name, "Tekoäly");
        ed.undo();
        assert_eq!(ed.cabin().name, "Oma");
    }
}
