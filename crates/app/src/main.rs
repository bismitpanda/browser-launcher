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
mod progress;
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

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};
use std::{future, mem, process};

use browser_launcher_core::identity::{APP_ID, PRODUCT};
use browser_launcher_core::instance::{Claim, Holder, Request, Requests, claim};
use browser_launcher_core::launch::Link;
use browser_launcher_core::session::{Opening, Reader, Session, Ticket};
use browser_launcher_platform::{
    directories, installed_browsers, links_by_callback, privacy, starter,
};
use clap::Parser;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, AsyncApp, Entity, TitlebarOptions, WeakEntity, WindowOptions,
};

use crate::assets::AppAssets;
use crate::link::{Arguments, Arrival, Opened, arrival, handed_over};
use crate::notice::{told, unrecorded};
use crate::picker::{Answer, Picker, Setbacks, SystemSession, release};
use crate::progress::SHOWN_AFTER;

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
    let mut session = Session::open(directories, installed_browsers(), starter());
    let reader = Arc::new(Reader::default());
    let mut asked: HashMap<Ticket, Instant> = HashMap::new();
    session.reread();
    ask(&mut session, &reader, &mut asked);
    let mut opening = Opening::default();
    let plain = matches!(arrival, Arrival::Nothing);
    let awaits_callback = plain && links_by_callback();
    let mut at_start = Starting {
        session: &mut session,
        reader: &reader,
        asked: &mut asked,
        opening: &mut opening,
        requests: &requests,
    };
    if !plain {
        at_start.arrive(handing);
    }
    at_start.take_waiting();
    if plain && !awaits_callback {
        at_start.opening.started_plainly(false);
    }
    if !awaits_callback && !at_start.held_open(holder.as_ref()) {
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
            let mut at_start = Starting {
                session: &mut session,
                reader: &reader,
                asked: &mut asked,
                opening: &mut opening,
                requests: &requests,
            };
            at_start.take_waiting();
            at_start.opening.started_plainly(true);
            if !at_start.held_open(holder.as_ref().as_ref()) {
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
        let role = (
            Rc::clone(&holder),
            Arc::clone(&requests),
            Arc::clone(&reader),
        );
        let setbacks = Setbacks {
            unclaimed,
            font: fonts::install(cx).err(),
        };
        while let Some(answered) = reader.take() {
            session.take(answered);
            ask(&mut session, &reader, &mut asked);
        }
        let opened = Opened::new(mem::take(&mut opening), &arrival, awaits_callback);
        match open(session, setbacks, opened, (role, mem::take(&mut asked)), cx) {
            Ok((window, picker)) => {
                answer(window, &picker, requests, cx);
                take_answers(window, &picker, Arc::clone(&reader), cx);
            }
            Err(error) => {
                release(holder.as_ref().as_ref());
                eprintln!("The window cannot be opened: {error:#}");
                process::exit(1);
            }
        }
    });
}

struct Starting<'a> {
    session: &'a mut SystemSession,
    reader: &'a Arc<Reader>,
    asked: &'a mut HashMap<Ticket, Instant>,
    opening: &'a mut Opening,
    requests: &'a Requests,
}

fn ask(session: &mut SystemSession, reader: &Arc<Reader>, asked: &mut HashMap<Ticket, Instant>) {
    let reads = session.reads();
    let now = Instant::now();
    asked.extend(reads.iter().map(|read| (read.ticket(), now)));
    reader.ask(reads);
}

impl Starting<'_> {
    fn arrive(&mut self, request: Request) {
        if let Request::Open(link) = &request {
            self.settle(link);
        }
        self.session
            .arrive(self.opening, request, SystemTime::now());
    }

    fn settle(&mut self, link: &Link) {
        let until = Instant::now() + SHOWN_AFTER;
        while self.session.awaits(link) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            if let Some(answered) = self.reader.wait_for(left) {
                self.session.take(answered);
                ask(self.session, self.reader, self.asked);
            }
        }
    }

    fn take_waiting(&mut self) {
        while let Some(request) = self.requests.take() {
            self.arrive(request);
        }
    }

    fn held_open(&mut self, holder: Option<&Holder>) -> bool {
        if !self.opening.window {
            if let Some(holder) = holder {
                holder.stop_answering();
            }
            self.take_waiting();
            if !self.opening.window {
                for error in &self.opening.unrecorded {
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
}

type Role = (Rc<Option<Holder>>, Arc<Requests>, Arc<Reader>);

fn open(
    session: SystemSession,
    setbacks: Setbacks,
    opened: Opened,
    (role, asked): (Role, HashMap<Ticket, Instant>),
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
        cx.new(|cx| Picker::new(session, setbacks, opened, role, asked, window, cx))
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
            act(window, &picker, answered, cx);
        }
    })
    .detach();
}

fn take_answers(window: AnyWindowHandle, picker: &Entity<Picker>, reader: Arc<Reader>, cx: &App) {
    let picker = picker.downgrade();
    cx.spawn(async move |cx| {
        if let Ok(Some(answer)) = picker.update(cx, Picker::settle_held) {
            act(window, &picker, answer, cx);
        }
        loop {
            let answered = future::poll_fn(|waiting| reader.poll_next(waiting)).await;
            let answers = picker
                .update(cx, |picker, cx| picker.take(answered, cx))
                .unwrap_or_default();
            for answer in answers {
                act(window, &picker, answer, cx);
            }
        }
    })
    .detach();
}

fn act(window: AnyWindowHandle, picker: &WeakEntity<Picker>, answer: Answer, cx: &mut AsyncApp) {
    match answer {
        Answer::Quiet => {}
        Answer::Held => {
            let picker = picker.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(SHOWN_AFTER).await;
                let answers = picker.update(cx, Picker::overdue).unwrap_or_default();
                for answer in answers {
                    act(window, &picker, answer, cx);
                }
            })
            .detach();
        }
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
