mod app;
mod geometry;
mod hit_test;
mod icons;
mod io;
mod render;
mod scene;
mod ui;

use std::path::PathBuf;

use gpui::{
    App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use crate::app::CanvasApp;
use crate::io::default_scene_path;

fn main() {
    let scene_path: PathBuf = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(default_scene_path);

    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(err) = cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(
            include_bytes!("../assets/fonts/Excalifont-Regular.ttf") as &[u8],
        )]) {
            eprintln!("warning: failed to load bundled Excalifont: {err}");
        }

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
