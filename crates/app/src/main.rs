mod action;
mod card;
mod empty;
mod face;
mod filter_row;
#[cfg(test)]
mod fixture;
mod folders;
mod folders_view;
mod grid;
mod notice;
mod ordering;
mod picker;
mod preferences;
mod settings_view;
mod theme;
mod toolbar;

use std::process;

use browser_launcher_core::session::Session;
use browser_launcher_platform::{directories, installed_browsers, starter};
use gpui_kit::assets::Assets;
use gpui_kit::{App, AppContext as _, TitlebarOptions, WindowBounds, WindowOptions, px, size};

use crate::picker::{Picker, SystemSession};

const TITLE: &str = "Browser Launcher";
const APP_ID: &str = "browser-launcher";

fn main() {
    let session = Session::start(directories(), installed_browsers(), starter());
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        if let Err(error) = open(session, cx) {
            eprintln!("The window cannot be opened: {error:#}");
            process::exit(1);
        }
    });
}

fn open(session: SystemSession, cx: &mut App) -> gpui_kit::Result<()> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(size(px(960.), px(640.)), cx)),
        window_min_size: Some(size(px(420.), px(320.))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..TitlebarOptions::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Picker::new(session, window, cx))
    })?;
    Ok(())
}
