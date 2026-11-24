#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod action;
mod assets;
mod avatar;
mod caps;
mod empty;
mod filter_row;
#[cfg(test)]
mod fixture;
mod folders;
mod folders_view;
mod fonts;
mod footer;
mod icon;
mod images;
mod keys;
mod link;
mod metrics;
mod name;
mod notice;
mod palette;
mod picker;
mod placement;
mod preferences;
mod settings_view;
mod theme;
mod tile;
mod tile_menu;
mod tip;
mod top_row;

use std::rc::Rc;
use std::sync::Arc;
use std::{future, process};

use browser_launcher_core::identity::{APP_ID, PRODUCT};
use browser_launcher_core::instance::{Claim, Holder, Request, Requests, claim};
use browser_launcher_core::session::Session;
use browser_launcher_platform::{directories, installed_browsers, starter};
use clap::Parser as _;
use gpui_kit::{AnyWindowHandle, App, AppContext as _, Entity, TitlebarOptions, WindowOptions};

use crate::assets::AppAssets;
use crate::link::{Arguments, Arrival, arrival, handed_over};
use crate::picker::{Picker, Setbacks, SystemSession, release};

fn main() {
    let arrival = arrival(&Arguments::parse().links);
    let directories = directories();
    let requests = Arc::new(Requests::default());
    let pushing = Arc::clone(&requests);
    let handing = handed_over(&arrival);
    let (holder, unclaimed) = match claim(&directories, &handing, move |request| {
        pushing.push(request);
    }) {
        Claim::Answered => return,
        Claim::Holding(holder) => (Some(holder), None),
        Claim::Unclaimed(reason) => (None, Some(reason)),
    };
    let session = Session::start(directories, installed_browsers(), starter());
    let holder = Rc::new(holder);
    let application = gpui_kit::application().with_assets(AppAssets);
    let delivering = Arc::clone(&requests);
    application.on_open_urls(move |urls| {
        urls.iter()
            .filter_map(|url| Request::for_link(url))
            .for_each(|request| delivering.push(request));
    });
    application.run(move |cx| {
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
        let role = (Rc::clone(&holder), Arc::clone(&requests));
        let setbacks = Setbacks {
            unclaimed,
            font: fonts::install(cx).err(),
        };
        match open(session, setbacks, arrival, role, cx) {
            Ok((window, picker)) => answer(window, &picker, requests, cx),
            Err(error) => {
                release(holder.as_ref().as_ref());
                eprintln!("The window cannot be opened: {error:#}");
                process::exit(1);
            }
        }
    });
}

fn open(
    session: SystemSession,
    setbacks: Setbacks,
    arrival: Arrival,
    (holder, requests): (Rc<Option<Holder>>, Arc<Requests>),
    cx: &mut App,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<Picker>)> {
    let (window_bounds, display_id) = placement::opening(session.settings().geometry, cx);
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        window_min_size: Some(placement::min_size()),
        titlebar: Some(TitlebarOptions {
            title: Some(PRODUCT.into()),
            ..TitlebarOptions::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        icon: icon::window_icon().ok().map(Arc::new),
        ..WindowOptions::default()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Picker::new(session, setbacks, arrival, holder, requests, window, cx))
    })
}

fn answer(window: AnyWindowHandle, picker: &Entity<Picker>, requests: Arc<Requests>, cx: &App) {
    let picker = picker.downgrade();
    cx.spawn(async move |cx| {
        loop {
            let request = future::poll_fn(|waiting| requests.poll_next(waiting)).await;
            picker
                .update(cx, |picker, cx| picker.answer(request, cx))
                .ok();
            window
                .update(cx, |_, window, cx| {
                    cx.activate(true);
                    window.activate_window();
                })
                .ok();
        }
    })
    .detach();
}
