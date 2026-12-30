//! Cabindesign: design a small cabin in 2D and 3D.

mod editor;
mod files;
mod plan;
mod ui;
mod view3d;

use bevy::{
    camera::{CameraOutputMode, visibility::RenderLayers},
    prelude::*,
    render::{
        render_resource::BlendState,
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
    winit::WinitSettings,
};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext,
};
use cabin_core::{Cabin, FurnitureKind, Lang};
use editor::{Editor, Layout};
use files::Files;
use std::path::PathBuf;
use view3d::{Orbit, SpaceRect};

const HELP: &str = "\
cabindesign [FILE.json]

  --dir FOLDER         where cabins are saved (default: ~/Documents/Cabindesign)
  --lang fi|en         language
  --view 2d|split|3d   which views to show
  --roof               show the roof
  --screenshot FILE    save a picture of the window as PNG and quit
  --select KIND        with --screenshot: choose the first piece of this kind (e.g. sofa)";

#[derive(Default)]
struct Args {
    file: Option<PathBuf>,
    dir: Option<PathBuf>,
    lang: Lang,
    layout: Option<Layout>,
    roof: bool,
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
    let mut files = Files::new(args.dir.clone().unwrap_or_else(Files::default_dir));
    if let Some(path) = &args.file {
        let cabin = files::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Saving goes back to the same file.
        if path.extension().is_some_and(|e| e == "json")
            && let (Some(dir), Some(stem)) = (path.parent(), path.file_stem())
        {
            files.dir = match dir.as_os_str().is_empty() {
                true => ".".into(),
                false => dir.to_owned(),
            };
            files.name = stem.to_str().map(str::to_owned);
        }
        return Ok(Editor::new(cabin, files));
    }
    if args.screenshot.is_some() {
        return Ok(Editor::new(Cabin::example(), files));
    }
    match files.load_autosave() {
        Some(Ok(cabin)) => {
            files.saved = None;
            Ok(Editor::new(cabin, files))
        }
        Some(Err(error)) => {
            files.keep_bad_autosave();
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
    ed.layout = args.layout.unwrap_or(Layout::Split);
    ed.show_roof = args.roof;
    if let Some(kind) = args.select {
        let first = ed.cabin().furniture().find(|(_, f)| f.kind == kind);
        ed.selected = first.map(|(id, _)| id);
    }

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Cabindesign".into(),
            resolution: (1500, 900).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    .insert_resource(GlobalAmbientLight {
        brightness: 700.0,
        ..default()
    })
    .insert_resource(ed)
    .init_resource::<SpaceRect>()
    .init_resource::<Orbit>()
    .add_systems(Startup, (setup_egui, view3d::setup))
    .add_systems(Update, (view3d::orbit, view3d::rebuild))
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
        app.insert_resource(WinitSettings::desktop_app())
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

fn autosave(mut ed: ResMut<Editor>, buttons: Res<ButtonInput<MouseButton>>) {
    let revision = ed.history.revision();
    if ed.files.autosaved == revision || buttons.get_pressed().next().is_some() {
        return;
    }
    // Tried once for each change, so a full disk does not make it try on every frame.
    ed.files.autosaved = revision;
    if let Err(error) = ed.files.autosave(ed.cabin()) {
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

    #[test]
    fn files_and_autosave() {
        let dir = std::env::temp_dir().join(format!("cabindesign-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut start = Args {
            dir: Some(dir.clone()),
            ..default()
        };
        let mut ed = first_editor(&start).unwrap();
        ed.apply(Command::SetName { name: "Koe".into() });
        ed.files.save("Järvi mökki", ed.cabin()).unwrap();
        assert_eq!(ed.files.list(), ["Järvi mökki"]);
        assert_eq!(&ed.files.load("Järvi mökki").unwrap(), ed.cabin());

        // The work in hand comes back, marked as not saved.
        ed.files.autosave(ed.cabin()).unwrap();
        let again = first_editor(&start).unwrap();
        assert_eq!(again.cabin().name, "Koe");
        assert_eq!(again.files.saved, None);
        assert_eq!(again.files.list().len(), 1);

        // A broken one is put aside, not lost.
        std::fs::write(dir.join(".autosave.json"), "{").unwrap();
        assert!(first_editor(&start).unwrap().notice.is_some());
        assert!(dir.join(".autosave-unreadable.json").exists());

        start.file = Some(ed.files.path("Järvi mökki"));
        let opened = first_editor(&start).unwrap();
        assert_eq!(opened.files.name.as_deref(), Some("Järvi mökki"));
        start.file = Some(dir.join("missing.json"));
        assert!(first_editor(&start).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn file_names() {
        for good in ["Mökki 1", "a.b"] {
            assert!(files::good_name(good));
        }
        for bad in ["", ".x", "../x", "a/b", " a", "a:b", "a\n"] {
            assert!(!files::good_name(bad), "{bad:?}");
        }
    }
}
