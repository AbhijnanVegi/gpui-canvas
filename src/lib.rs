mod app;
mod geometry;
mod hit_test;
mod icons;
mod io;
mod render;
mod scene;
mod time;
mod ui;

#[cfg(not(target_family = "wasm"))]
use std::path::PathBuf;

use gpui::{App, AppContext, TaskExt, TitlebarOptions, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui::{Bounds, WindowBounds, px, size};

use crate::app::CanvasApp;
use crate::io::default_scene_path;

#[cfg(not(target_family = "wasm"))]
use crate::io::{default_pdf_path, export_pdf_to_file, load_scene};
#[cfg(not(target_family = "wasm"))]
use crate::render::CanvasTheme;

fn load_bundled_fonts(cx: &App) {
    #[cfg_attr(not(target_family = "wasm"), allow(unused_mut))]
    let mut fonts = vec![std::borrow::Cow::Borrowed(
        include_bytes!("../assets/fonts/Excalifont-Regular.ttf") as &[u8],
    )];
    #[cfg(target_family = "wasm")]
    {
        fonts.push(std::borrow::Cow::Borrowed(
            include_bytes!("../assets/fonts/DejaVuSans.ttf") as &[u8],
        ));
        fonts.push(std::borrow::Cow::Borrowed(
            include_bytes!("../assets/fonts/DejaVuSansMono.ttf") as &[u8],
        ));
    }
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        #[cfg(not(target_family = "wasm"))]
        eprintln!("warning: failed to load bundled Excalifont: {err}");
        #[cfg(target_family = "wasm")]
        let _ = err;
    }
}

#[cfg(not(target_family = "wasm"))]
fn run_cli_export_pdf(args: &[std::ffi::OsString]) -> anyhow::Result<()> {
    let mut dark = false;
    let mut positional: Vec<PathBuf> = Vec::new();
    for arg in args {
        if arg == "--dark" {
            dark = true;
        } else if arg == "--light" {
            dark = false;
        } else {
            positional.push(PathBuf::from(arg));
        }
    }
    let Some(input) = positional.first() else {
        anyhow::bail!("usage: gpui-canvas --export-pdf <input.gcanvas> [output.pdf] [--dark|--light]");
    };
    let output = positional
        .get(1)
        .cloned()
        .unwrap_or_else(|| default_pdf_path(input));
    let scene = load_scene(input)?;
    let theme = if dark {
        CanvasTheme::dark()
    } else {
        CanvasTheme::light()
    };
    let pages = export_pdf_to_file(&scene, &output, theme.dark, theme.bg_hex)?;
    let label = if pages == 1 { "page" } else { "pages" };
    println!("Exported {pages} {label} to {}", output.display());
    Ok(())
}

#[cfg(not(target_family = "wasm"))]
pub fn run_native() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--export-pdf") {
        if let Err(err) = run_cli_export_pdf(&args[1..]) {
            eprintln!("error: {err:#}");
            std::process::exit(1);
        }
        return;
    }

    let scene_path: PathBuf = args
        .into_iter()
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(default_scene_path);

    gpui_platform::application().run(move |cx: &mut App| {
        load_bundled_fonts(cx);

        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let path_for_view = scene_path.clone();

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("gpui-canvas".into()),
                    ..Default::default()
                }),
                focus: true,
                ..Default::default()
            },
            |window, cx| cx.new(|cx| CanvasApp::new(path_for_view, window, cx)),
        )
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _window_id| {
            cx.quit();
        })
        .detach();
        cx.activate(true);
    });
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn run_web() {
    gpui_platform::web_init();

    gpui_platform::single_threaded_web().run(move |cx: &mut App| {
        load_bundled_fonts(cx);

        let path_for_view = default_scene_path();
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("gpui-canvas".into()),
                    ..Default::default()
                }),
                focus: true,
                ..Default::default()
            },
            |window, cx| cx.new(|cx| CanvasApp::new(path_for_view, window, cx)),
        )
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
