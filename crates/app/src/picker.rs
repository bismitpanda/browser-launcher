use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use browser_launcher_core::catalog::{Order, Profile, ProfileId};
use browser_launcher_core::launch::LaunchRequest;
use browser_launcher_core::layout::Edit;
use browser_launcher_core::session::{Filter, Session, Shown, View, view};
use browser_launcher_core::settings::Theme;
use browser_launcher_platform::{SystemBrowsers, SystemDirectories, SystemStarter};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, Entity, Hsla, Image, ImageFormat,
    InteractiveElement as _, IntoElement, ParentElement as _, Point, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};

use crate::action::{CardAction, Choice};
use crate::card::{Choose, Portrait, card};
use crate::face::{Face, face};
use crate::filter_row::{entries, surviving};
use crate::grid::{empty_line, first};
use crate::notice::{edit_line, explained, start_line, store_line};
use crate::theme;
use crate::toolbar::{ChooseOrder, filter_row, search_field, top_row};

pub type SystemSession = Session<SystemDirectories, SystemBrowsers, SystemStarter>;

const PINNED: &str = "Pinned";

pub struct Picker {
    session: SystemSession,
    images: HashMap<ProfileId, Arc<Image>>,
    message: Option<String>,
    search: Entity<InputState>,
    query: String,
    filter: Filter,
    scroll: ScrollHandle,
    drawn: Option<Criteria>,
    _subscriptions: [Subscription; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Criteria {
    query: String,
    filter: Filter,
    order: Order,
}

struct Chosen {
    id: ProfileId,
    name: String,
    browser: String,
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
        let search = cx.new(|cx| search_field(window, cx));
        search.update(cx, |state, cx| state.focus(window, cx));
        let searching =
            cx.subscribe_in(
                &search,
                window,
                |picker, state, event, window, cx| match event {
                    InputEvent::Change => {
                        picker.query = state.read(cx).value().to_string();
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => picker.start_first(window, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            );
        Self {
            session,
            images: HashMap::new(),
            message: None,
            search,
            query: String::new(),
            filter: Filter::Every,
            scroll: ScrollHandle::new(),
            drawn: None,
            _subscriptions: [appearance, searching],
        }
    }

    fn choose(
        &mut self,
        chosen: &Chosen,
        action: CardAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action.choice(&chosen.id) {
            Choice::Launch(request) => self.start(chosen, &request, window, cx),
            Choice::Edit(edit) => self.edit(&edit, cx),
        }
    }

    fn start(
        &mut self,
        chosen: &Chosen,
        request: &LaunchRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.session.launch(&chosen.id, request) {
            Ok(()) if self.session.settings().close_after_launch => window.remove_window(),
            Ok(()) => self.message = None,
            Err(error) => {
                self.message = Some(start_line(&chosen.name, &chosen.browser, &error));
            }
        }
        cx.notify();
    }

    fn start_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = shown(&self.session, &self.query, &mut self.filter);
        if let Some(chosen) = first(&shown).map(Chosen::from) {
            self.start(&chosen, &LaunchRequest::default(), window, cx);
        }
    }

    fn edit(&mut self, edit: &Edit, cx: &mut Context<Self>) {
        self.message = self
            .session
            .edit_layout(edit)
            .err()
            .map(|error| edit_line(&error));
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.session.refresh() == Shown::Changed {
            self.images.clear();
            cx.notify();
        }
    }

    fn select(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }
}

fn shown<'a>(session: &'a SystemSession, query: &str, filter: &mut Filter) -> View<'a> {
    *filter = surviving(*filter, session.layout());
    view(session.profiles(), session.layout(), query, *filter)
}

fn scroll_to_top_on_change(drawn: &mut Option<Criteria>, scroll: &ScrollHandle, now: Criteria) {
    if drawn.as_ref() != Some(&now) {
        scroll.set_offset(Point::default());
        *drawn = Some(now);
    }
}

impl From<&Profile> for Chosen {
    fn from(profile: &Profile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            browser: profile.browser.clone(),
        }
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let choose_order: ChooseOrder = Rc::new(cx.listener(|picker, order: &Order, _, cx| {
            picker.edit(&Edit::ChooseOrder(*order), cx);
        }));
        let refresh = cx.listener(|picker, _: &ClickEvent, _, cx| picker.refresh(cx));
        let select = cx.listener(|picker, filter: &Filter, _, cx| picker.select(*filter, cx));
        let Self {
            session,
            images,
            message,
            search,
            query,
            filter,
            scroll,
            drawn,
            ..
        } = self;
        let layout = session.layout();
        let shown = shown(session, query, filter);
        scroll_to_top_on_change(
            drawn,
            scroll,
            Criteria {
                query: query.clone(),
                filter: *filter,
                order: layout.order,
            },
        );
        let pinned = cards("pinned", &shown.pinned, true, images, cx);
        let grid = cards("grid", &shown.grid, false, images, cx);
        let empty = empty_line(session.profiles(), &shown);
        let folders = entries(layout);
        let theme = cx.theme();
        let danger = theme.danger;
        let muted = theme.muted_foreground;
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
            .child(
                v_flex()
                    .px_4()
                    .pt_4()
                    .pb_2()
                    .gap_3()
                    .child(top_row(search, layout.order, choose_order, refresh))
                    .when(!folders.is_empty(), |this| {
                        this.child(filter_row(&folders, *filter, select))
                    })
                    .when_some(message.clone(), |this, line| {
                        this.child(notice(line, danger))
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("profiles")
                            .size_full()
                            .track_scroll(scroll)
                            .overflow_y_scroll()
                            .child(
                                v_flex()
                                    .px_4()
                                    .pt_2()
                                    .pb_4()
                                    .gap_4()
                                    .children(failures)
                                    .when(!pinned.is_empty(), |this| {
                                        this.child(
                                            v_flex()
                                                .gap_2()
                                                .child(
                                                    div().text_sm().text_color(muted).child(PINNED),
                                                )
                                                .child(row(pinned)),
                                        )
                                    })
                                    .when(!grid.is_empty(), |this| this.child(row(grid)))
                                    .when_some(empty, |this, line| {
                                        this.child(div().text_color(muted).child(line))
                                    }),
                            ),
                    )
                    .vertical_scrollbar(scroll),
            )
    }
}

fn cards(
    section: &'static str,
    profiles: &[&Profile],
    pinned: bool,
    images: &mut HashMap<ProfileId, Arc<Image>>,
    cx: &Context<Picker>,
) -> Vec<AnyElement> {
    profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let chosen = Chosen::from(*profile);
            let choose: Choose =
                Rc::new(cx.listener(move |picker, action: &CardAction, window, cx| {
                    picker.choose(&chosen, *action, window, cx);
                }));
            card(
                (section, index).into(),
                profile,
                portrait(profile, images),
                pinned,
                &choose,
                cx,
            )
            .into_any_element()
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

fn row(cards: Vec<AnyElement>) -> Div {
    h_flex().flex_wrap().items_start().gap_3().children(cards)
}

fn notice(line: String, colour: Hsla) -> Div {
    div().text_sm().text_color(colour).child(line)
}
