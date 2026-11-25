#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod action;
mod address;
mod assets;
mod avatar;
mod bounded;
mod caps;
mod controls;
mod empty;
mod filter_row;
mod first_run;
#[cfg(test)]
mod fixture;
mod focus;
mod folders;
mod folders_view;
mod fonts;
mod footer;
mod icon;
mod images;
mod keys;
mod link;
mod mark;
mod measure;
mod message;
mod message_view;
mod metrics;
mod more_menu;
mod name;
mod notice;
mod palette;
mod picker;
mod placement;
mod preferences;
mod reading;
mod sections;
mod settings_view;
mod text;
mod theme;
mod tile;
mod tile_menu;
mod tip;
mod tip_place;
mod toast;
mod top_row;

use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;
use std::{future, mem, process};

use browser_launcher_core::identity::{APP_ID, PRODUCT};
use browser_launcher_core::instance::{Claim, Holder, Request, Requests, claim};
use browser_launcher_core::session::{Opening, Session};
use browser_launcher_platform::{
    directories, installed_browsers, links_by_callback, privacy, starter,
};
use clap::Parser;
use gpui_kit::{AnyWindowHandle, App, AppContext, Entity, TitlebarOptions, WindowOptions};

use crate::assets::AppAssets;
use crate::link::{Arguments, Arrival, Opened, arrival, handed_over};
use crate::notice::{told, unrecorded};
use crate::picker::{Answer, Picker, Setbacks, SystemSession, release};

fn main() {
    let arrival = arrival(&Arguments::parse().links);
    let directories = directories();
    let requests = Arc::new(Requests::default());
    let pushing = Arc::clone(&requests);
    let handing = handed_over(&arrival);
    let (holder, unclaimed) = match claim(&directories, &privacy(), &handing, move |request| {
        pushing.push(request);
    }) {
        Claim::Answered => return,
        Claim::Holding(holder) => (Some(holder), None),
        Claim::Unclaimed(reason) => (None, Some(reason)),
    };
    let mut session = Session::start(directories, installed_browsers(), starter());
    let mut opening = Opening::default();
    let plain = matches!(arrival, Arrival::Nothing);
    let awaits_callback = plain && links_by_callback();
    if !plain {
        session.arrive(&mut opening, handing, SystemTime::now());
    }
    take_waiting(&mut session, &mut opening, &requests);
    if plain && !awaits_callback {
        opening.started_plainly(false);
    }
    if !awaits_callback && !held_open(&mut session, &mut opening, holder.as_ref(), &requests) {
        release(holder.as_ref());
        return;
    }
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
        if awaits_callback {
            take_waiting(&mut session, &mut opening, &requests);
            opening.started_plainly(true);
            if !held_open(
                &mut session,
                &mut opening,
                holder.as_ref().as_ref(),
                &requests,
            ) {
                drop(session);
                release(holder.as_ref().as_ref());
                process::exit(0);
            }
        }
        let closing = Rc::clone(&holder);
        cx.on_window_closed(move |cx, _| {
            release(closing.as_ref().as_ref());
            cx.quit();
        })
        .detach();
        let role = (Rc::clone(&holder), Arc::clone(&requests));
        let setbacks = Setbacks {
            unclaimed,
            font: fonts::install(cx).err(),
        };
        let opened = Opened::new(mem::take(&mut opening), &arrival, awaits_callback);
        match open(session, setbacks, opened, role, cx) {
            Ok((window, picker)) => answer(window, &picker, requests, cx),
            Err(error) => {
                release(holder.as_ref().as_ref());
                eprintln!("The window cannot be opened: {error:#}");
                process::exit(1);
            }
        }
    });
}

fn take_waiting(session: &mut SystemSession, opening: &mut Opening, requests: &Requests) {
    while let Some(request) = requests.take() {
        session.arrive(opening, request, SystemTime::now());
    }
}

fn held_open(
    session: &mut SystemSession,
    opening: &mut Opening,
    holder: Option<&Holder>,
    requests: &Requests,
) -> bool {
    if !opening.window {
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        take_waiting(session, opening, requests);
        if !opening.window {
            for error in &opening.unrecorded {
                eprintln!("{}", told(&unrecorded(error)));
            }
            return false;
        }
        if let Some(holder) = holder {
            holder.answer_again();
        }
    }
    true
}

fn open(
    session: SystemSession,
    setbacks: Setbacks,
    opened: Opened,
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
        cx.new(|cx| Picker::new(session, setbacks, opened, holder, requests, window, cx))
    })
}

fn answer(window: AnyWindowHandle, picker: &Entity<Picker>, requests: Arc<Requests>, cx: &App) {
    let picker = picker.downgrade();
    cx.spawn(async move |cx| {
        loop {
            let request = future::poll_fn(|waiting| requests.poll_next(waiting)).await;
            let answered = picker
                .update(cx, |picker, cx| picker.answer(request, cx))
                .unwrap_or(Answer::Quiet);
            match answered {
                Answer::Quiet => {}
                Answer::Forward => {
                    window
                        .update(cx, |_, window, cx| {
                            cx.activate(true);
                            window.activate_window();
                        })
                        .ok();
                }
                Answer::Close => {
                    let closes = picker.update(cx, Picker::may_close).unwrap_or(false);
                    if closes {
                        window
                            .update(cx, |_, window, _| window.remove_window())
                            .ok();
                    }
                }
            }
        }
    })
    .detach();
}
