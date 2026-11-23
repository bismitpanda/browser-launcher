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
mod placement;
mod preferences;
mod settings_view;
mod theme;
mod toolbar;

use std::rc::Rc;
use std::sync::Arc;
use std::{future, process};

use browser_launcher_core::instance::{Claim, ClaimError, Holder, Request, Requests, claim};
use browser_launcher_core::session::Session;
use browser_launcher_platform::{directories, installed_browsers, starter};
use gpui_kit::assets::Assets;
use gpui_kit::{AnyWindowHandle, App, AppContext as _, TitlebarOptions, WindowOptions};

use crate::picker::{Picker, SystemSession};

const TITLE: &str = "Browser Launcher";
const APP_ID: &str = "browser-launcher";

fn main() {
    let directories = directories();
    let requests = Arc::new(Requests::default());
    let pushing = Arc::clone(&requests);
    let (holder, unclaimed) = match claim(&directories, move |request| pushing.push(request)) {
        Claim::Answered => return,
        Claim::Holding(holder) => (Some(holder), None),
        Claim::Unclaimed(reason) => (None, Some(reason)),
    };
    let session = Session::start(directories, installed_browsers(), starter());
    let holder = Rc::new(holder);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        let closing = Rc::clone(&holder);
        cx.on_window_closed(move |cx, _| {
            release(closing.as_ref().as_ref());
            cx.quit();
        })
        .detach();
        let quitting = Rc::clone(&holder);
        cx.on_app_quit(move |_| {
            release(quitting.as_ref().as_ref());
            async {}
        })
        .detach();
        match open(session, unclaimed, cx) {
            Ok(window) => answer(window, requests, cx),
            Err(error) => {
                release(holder.as_ref().as_ref());
                eprintln!("The window cannot be opened: {error:#}");
                process::exit(1);
            }
        }
    });
}

fn release(holder: Option<&Holder>) {
    if let Some(Err(error)) = holder.map(Holder::release) {
        eprintln!("The note telling a second start where to reach this one stays behind: {error}");
    }
}

fn open(
    session: SystemSession,
    unclaimed: Option<ClaimError>,
    cx: &mut App,
) -> gpui_kit::Result<AnyWindowHandle> {
    let (window_bounds, display_id) = placement::opening(session.settings().geometry, cx);
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        window_min_size: Some(placement::MIN_SIZE),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..TitlebarOptions::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    };
    let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Picker::new(session, unclaimed, window, cx))
    })?;
    Ok(window)
}

fn answer(window: AnyWindowHandle, requests: Arc<Requests>, cx: &App) {
    cx.spawn(async move |cx| {
        loop {
            match future::poll_fn(|waiting| requests.poll_next(waiting)).await {
                Request::Show => {
                    window
                        .update(cx, |_, window, cx| {
                            cx.activate(true);
                            window.activate_window();
                        })
                        .ok();
                }
            }
        }
    })
    .detach();
}
