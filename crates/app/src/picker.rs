use std::collections::HashMap;
use std::sync::Arc;

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::launch::LaunchRequest;
use browser_launcher_core::session::{Filter, Session, view};
use browser_launcher_core::settings::Theme;
use browser_launcher_platform::{SystemBrowsers, SystemDirectories, SystemStarter};
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    ClickEvent, Context, Div, Hsla, Image, ImageFormat, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div,
};

use crate::card::{Portrait, card};
use crate::face::{Face, face};
use crate::notice::{explained, start_line, store_line};
use crate::theme;

pub type SystemSession = Session<SystemDirectories, SystemBrowsers, SystemStarter>;

const PINNED: &str = "Pinned";
const NOTHING_FOUND: &str = "No browser profiles were found.";

pub struct Picker {
    session: SystemSession,
    images: HashMap<ProfileId, Arc<Image>>,
    start_failure: Option<String>,
    _appearance: Subscription,
}

impl Picker {
    pub fn new(session: SystemSession, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(session.settings().theme, window, cx);
        let appearance = cx.observe_window_appearance(window, |picker, window, cx| {
            let chosen = picker.session.settings().theme;
            if chosen == Theme::System {
                theme::apply(chosen, window, cx);
            }
        });
        Self {
            session,
            images: HashMap::new(),
            start_failure: None,
            _appearance: appearance,
        }
    }

    fn start(&mut self, chosen: &Chosen, window: &mut Window, cx: &mut Context<Self>) {
        match self.session.launch(&chosen.id, &LaunchRequest::default()) {
            Ok(()) if self.session.settings().close_after_launch => window.remove_window(),
            Ok(()) => self.start_failure = None,
            Err(error) => {
                self.start_failure = Some(start_line(&chosen.name, &chosen.browser, &error));
            }
        }
        cx.notify();
    }
}

struct Chosen {
    id: ProfileId,
    name: String,
    browser: String,
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Self {
            session,
            images,
            start_failure,
            ..
        } = self;
        let shown = view(session.profiles(), session.layout(), "", Filter::Every);
        let pinned = cards("pinned", &shown.pinned, images, cx);
        let grid = cards("grid", &shown.grid, images, cx);
        let theme = cx.theme();
        let danger = theme.danger;
        let muted = theme.muted_foreground;
        let nothing = pinned.is_empty() && grid.is_empty();
        let failures = session
            .store_failure()
            .map(|failure| store_line(failure))
            .into_iter()
            .chain(session.failures().iter().map(|failure| explained(failure)))
            .map(|line| notice(line, danger));

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .when_some(start_failure.clone(), |this, line| {
                this.child(notice(line, danger).px_4().pt_3())
            })
            .child(
                v_flex()
                    .id("profiles")
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .gap_4()
                    .children(failures)
                    .when(!pinned.is_empty(), |this| {
                        this.child(
                            v_flex()
                                .gap_2()
                                .child(div().text_sm().text_color(muted).child(PINNED))
                                .child(row(pinned)),
                        )
                    })
                    .when(!grid.is_empty(), |this| this.child(row(grid)))
                    .when(nothing, |this| {
                        this.child(div().text_color(muted).child(NOTHING_FOUND))
                    })
                    .overflow_y_scrollbar(),
            )
    }
}

fn cards(
    section: &'static str,
    profiles: &[&Profile],
    images: &mut HashMap<ProfileId, Arc<Image>>,
    cx: &Context<Picker>,
) -> Vec<Button> {
    profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let chosen = Chosen {
                id: profile.id.clone(),
                name: profile.name.clone(),
                browser: profile.browser.clone(),
            };
            card(
                (section, index).into(),
                profile,
                portrait(profile, images),
                cx,
            )
            .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                picker.start(&chosen, window, cx);
            }))
        })
        .collect()
}

fn portrait(profile: &Profile, images: &mut HashMap<ProfileId, Arc<Image>>) -> Portrait {
    match face(profile) {
        Face::Picture(bytes) => {
            Portrait::Image(Arc::clone(images.entry(profile.id.clone()).or_insert_with(
                || Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())),
            )))
        }
        Face::Mark(mark) => Portrait::Mark(mark),
    }
}

fn row(cards: Vec<Button>) -> Div {
    h_flex().flex_wrap().items_start().gap_3().children(cards)
}

fn notice(line: String, colour: Hsla) -> Div {
    div().text_sm().text_color(colour).child(line)
}
