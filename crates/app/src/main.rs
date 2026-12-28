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
mod drawing;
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
mod frame;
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
mod numbers;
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
mod window_buttons;

use std::collections::HashMap;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::task::{Context, Poll};
use std::time::Instant;
use std::{future, process, thread};

use browser_launcher_core::identity::{APP_ID, PRODUCT};
use browser_launcher_core::instance::{
    Claim, ClaimError, Holder, Requests, claim, keep_launcher_dir_private,
};
use browser_launcher_core::session::{
    Answered, Asking, Delivered, Opening, Read, Session, SessionError, Ticket,
};
use browser_launcher_core::window::Controls;
use browser_launcher_platform::{
    controls, directories, installed_browsers, links_by_callback, privacy, starter,
};
use clap::Parser;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, AsyncApp, BackgroundExecutor, Entity, Task, TitlebarOptions,
    WeakEntity, WindowDecorations, WindowOptions,
};

use crate::assets::AppAssets;
use crate::frame::Buttons;
use crate::link::{Arguments, Arrival, Opened, Reached, arrival, handed_over, reached};
use crate::notice::{not_kept, told};
use crate::picker::{Answer, Picker, Setbacks, SystemSession, release};
use crate::progress::SHOWN_AFTER;

fn main() {
    let arrival = arrival(&Arguments::parse().links);
    let places = directories();
    let received = match &arrival {
        Arrival::Pending(link) => {
            keep_launcher_dir_private(&places, &privacy()).ok();
            let mut session = Session::open_reading(directories(), installed_browsers(), starter());
            match session.receive(link.clone(), answered_within(Instant::now() + SHOWN_AFTER)) {
                Delivered::Opened => return,
                Delivered::Asking(asking) => Some((session, asking)),
            }
        }
        Arrival::Nothing | Arrival::Refused(..) => None,
    };
    let requests: Arc<Requests<Reached>> = Arc::new(Requests::default());
    let pushing = Arc::clone(&requests);
    let handing = handed_over(&arrival, received.as_ref().map(|(_, asking)| asking));
    let (holder, unclaimed) = match claim(&places, &privacy(), &handing, move |request| {
        pushing.push(Reached::Request(request));
    }) {
        Claim::Answered => {
            if let Some((_, asking)) = received {
                told_aside(asking);
            }
            return;
        }
        Claim::Holding(holder) => (Some(holder), None),
        Claim::Unclaimed(reason) => (None, Some(reason)),
    };
    let plain = matches!(arrival, Arrival::Nothing);
    let mut opening = Opening::default();
    opening.window = !plain;
    let session = match received {
        Some((mut session, asking)) => {
            session.abandon_reads();
            opening.asking = Some(asking);
            session
        }
        None => Session::open(places, installed_browsers(), starter()),
    };
    let awaits_callback = plain && links_by_callback();
    let holder = Rc::new(holder);
    let application = gpui_kit::application().with_assets(AppAssets);
    let delivering = Arc::clone(&requests);
    application.on_open_urls(move |urls| {
        urls.iter()
            .filter_map(|url| reached(url))
            .for_each(|reached| delivering.push(reached));
    });
    application.run(move |cx| {
        let mut starting = Starting {
            session,
            reading: Vec::new(),
            asked: HashMap::new(),
            opening,
            requests,
        };
        starting.session.reread();
        starting.ask(cx.background_executor());
        cx.spawn(async move |cx| {
            let executor = cx.background_executor().clone();
            let mut plainly = plain.then_some(awaits_callback);
            let mut stopped = false;
            let window = loop {
                while let Some(reached) = starting.requests.take() {
                    match reached {
                        Reached::Link(link) => {
                            let mut waited = executor.timer(SHOWN_AFTER);
                            while starting.session.awaits(&link) {
                                let Some(answered) =
                                    answer_within(&mut starting.reading, &mut waited).await
                                else {
                                    break;
                                };
                                starting.take(answered, &executor);
                            }
                            let delivered = starting.session.deliver(link);
                            starting.opening.delivered(delivered);
                        }
                        Reached::Request(request) => {
                            starting.session.arrive(&mut starting.opening, request);
                        }
                    }
                }
                if let Some(callback) = plainly.take() {
                    starting.opening.started_plainly(callback);
                }
                if let Some(window) = starting.held_open(holder.as_ref().as_ref(), stopped) {
                    break window;
                }
                stopped = true;
            };
            if !window {
                drop(starting);
                release(holder.as_ref().as_ref());
                process::exit(0);
            }
            while let Some(answered) =
                answer_within(&mut starting.reading, &mut Task::ready(())).await
            {
                starting.take(answered, &executor);
            }
            cx.update(|cx| {
                starting.open_window(&holder, unclaimed, &arrival, awaits_callback, cx);
            });
        })
        .detach();
    });
}

fn answered_within(deadline: Instant) -> impl FnMut(Vec<Read>) -> Option<Answered> {
    let (sender, receiver) = mpsc::channel();
    move |reads| {
        for read in reads {
            let sender = sender.clone();
            thread::Builder::new()
                .name("read".to_owned())
                .spawn(move || {
                    sender.send(read.answer()).ok();
                })
                .ok();
        }
        receiver
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .ok()
    }
}

fn told_aside(asking: Asking) {
    if let Some(error) = asking.unkept {
        eprintln!("{}", told(&not_kept(&SessionError::Edit(error))));
    }
}

struct Starting {
    session: SystemSession,
    reading: Vec<Task<Answered>>,
    asked: HashMap<Ticket, Instant>,
    opening: Opening,
    requests: Arc<Requests<Reached>>,
}

fn answering(read: Read, executor: &BackgroundExecutor) -> Task<Answered> {
    executor.spawn(async move { read.answer() })
}

impl Starting {
    fn ask(&mut self, executor: &BackgroundExecutor) {
        let reads = self.session.reads();
        let now = Instant::now();
        self.asked
            .extend(reads.iter().map(|read| (read.ticket(), now)));
        self.reading
            .extend(reads.into_iter().map(|read| answering(read, executor)));
    }

    fn take(&mut self, answered: Answered, executor: &BackgroundExecutor) {
        self.session.take(answered);
        self.ask(executor);
    }

    fn held_open(&self, holder: Option<&Holder>, stopped: bool) -> Option<bool> {
        if self.opening.window {
            if stopped && let Some(holder) = holder {
                holder.answer_again();
            }
            return Some(true);
        }
        if stopped {
            return Some(false);
        }
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        None
    }

    fn open_window(
        self,
        holder: &Rc<Option<Holder>>,
        unclaimed: Option<ClaimError>,
        arrival: &Arrival,
        awaits_callback: bool,
        cx: &mut App,
    ) {
        gpui_kit::init(cx);
        let closing = Rc::clone(holder);
        cx.on_window_closed(move |cx, _| {
            release(closing.as_ref().as_ref());
            cx.quit();
        })
        .detach();
        let setbacks = Setbacks {
            unclaimed,
            font: fonts::install(cx).err(),
        };
        let Self {
            session,
            reading,
            asked,
            opening,
            requests,
        } = self;
        let opened = Opened::new(opening, arrival, awaits_callback);
        let role = (Rc::clone(holder), Arc::clone(&requests));
        let holder = Rc::clone(holder);
        let window = open(session, setbacks, opened, (role, reading, asked), cx);
        cx.spawn(async move |cx| match window.await {
            Ok((window, picker)) => cx.update(|cx| answer(window, &picker, requests, cx)),
            Err(error) => {
                release(holder.as_ref().as_ref());
                eprintln!("The window cannot be opened: {error:#}");
                process::exit(1);
            }
        })
        .detach();
    }
}

fn answer_within<'a>(
    reading: &'a mut Vec<Task<Answered>>,
    waited: &'a mut Task<()>,
) -> impl Future<Output = Option<Answered>> + 'a {
    future::poll_fn(move |context| {
        if let Some(answered) = first_ready(reading, context) {
            return Poll::Ready(Some(answered));
        }
        Pin::new(&mut *waited).poll(context).map(|()| None)
    })
}

fn first_ready(reading: &mut Vec<Task<Answered>>, context: &mut Context<'_>) -> Option<Answered> {
    let (at, answered) = reading.iter_mut().enumerate().find_map(|(at, task)| {
        match Pin::new(task).poll(context) {
            Poll::Ready(answered) => Some((at, answered)),
            Poll::Pending => None,
        }
    })?;
    drop(reading.swap_remove(at));
    Some(answered)
}

type Role = (Rc<Option<Holder>>, Arc<Requests<Reached>>);

type Reading = (Role, Vec<Task<Answered>>, HashMap<Ticket, Instant>);

fn open(
    session: SystemSession,
    setbacks: Setbacks,
    opened: Opened,
    (role, reading, asked): Reading,
    cx: &mut App,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<Picker>)>> {
    let controls = controls();
    let (window_bounds, display_id) = placement::opening(session.settings().geometry, controls, cx);
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        window_min_size: Some(placement::least_size(controls, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(PRODUCT.into()),
            appears_transparent: controls != Controls::Acted,
            traffic_light_position: match frame::buttons(controls) {
                Buttons::System { at } => Some(at),
                Buttons::Own { .. } => None,
            },
        }),
        app_owns_titlebar_drag: controls == Controls::System,
        window_decorations: (controls == Controls::Acted).then_some(WindowDecorations::Client),
        app_id: Some(APP_ID.to_owned()),
        icon: icon::window_icon().ok().map(Arc::new),
        ..WindowOptions::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        placement::draw_frame_around(window, cx);
        cx.new(|cx| {
            Picker::new(
                session,
                setbacks,
                opened,
                role,
                (reading, asked),
                window,
                cx,
            )
        })
    })
}

fn answer(
    window: AnyWindowHandle,
    picker: &Entity<Picker>,
    requests: Arc<Requests<Reached>>,
    cx: &App,
) {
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
            picker.update(cx, |picker, _| picker.close()).ok();
            window
                .update(cx, |_, window, _| window.remove_window())
                .ok();
        }
    }
}
