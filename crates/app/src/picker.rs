mod commands;
mod naming;
mod views;

use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf, is_separator};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use std::{iter, mem};

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::instance::{ClaimError, Holder, Request, Requests};
use browser_launcher_core::launch::Link;
use browser_launcher_core::layout::{FolderIcon, FolderId, Layout};
use browser_launcher_core::session::{
    Answered, Asking, Delivered, Filter, Session, Shown, Ticket, View, default_selection, kept,
    numbered, view,
};
use browser_launcher_core::settings::{BrowserId, SettingsEdit, Spacing, Theme, WorkMark};
use browser_launcher_core::window::{Activations, Controls, Frame, SETTLING, Settle, settle};
use browser_launcher_platform::{SystemBrowsers, SystemDirectories, SystemStarter, controls};
use gpui_kit::assets::IconName;
use gpui_kit::base::{Transition, transition};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{
    ActiveTheme, ElementExt, FocusableExt, VirtualListScrollHandle, h_flex, v_flex, v_virtual_list,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext, Bounds, ClickEvent, Context, Div, Entity,
    EntityId, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    ModifiersChangedEvent, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, PlatformInput,
    Point, Render, ScrollHandle, ScrollStrategy, SharedString, Size, StatefulInteractiveElement,
    Styled, Subscription, Task, Window, div, linear_color_stop, linear_gradient, point, px, size,
};

use crate::action::{Hint, OPEN};
use crate::address::{fitted_halves, fitted_keeping_end, fitted_longest_word, fitted_path};
use crate::avatar::{Avatar, avatar, initials, swatch};
use crate::bounded::{Bound, bounded};
use crate::controls::{
    Field, IconButton, Look as ButtonLook, OnClick, OnTip, TextButton, Tone, field, keyed, ring,
};
use crate::empty::{Glyph, Remedy, alone, balanced, empty_state};
use crate::filter_row::{
    Entry, LinePlace, Under, edge_band, edge_depth, edge_shown, entries, filter_left, filter_lift,
    filter_room_at, kept as kept_segments, label_line, line_label, line_place, line_top,
    pinned_away, revealed_at, room as filter_room, surviving,
};
use crate::first_run::{ADD_BY_HAND, Page as FirstRun, ReasonRow, first_run};
use crate::focus::{after_removal, wholly_inside};
use crate::folders::{Room, chooser_top, filed_count, profile_count};
use crate::folders_view::{
    self, Chooser, FolderForm, IconFor, NEW_FOLDER_ICON, Placed as ChooserPlace, Shelf,
    chooser_height, chooser_layer, counter, folder_icon_button, rename_button,
};
use crate::fonts::{FAMILY, FontError};
use crate::footer::{ALWAYS, Detail, Hints, MORE, PRIVATE, footer};
use crate::frame::leading;
use crate::images::Images;
use crate::keys::{self, MENU, Place, QUIT, SETTINGS, cap, numbering, primary_cap};
use crate::link::{BARE_START_GRACE, Opened, Pending};
use crate::mark::{in_footer, on_tile};
use crate::message::{Body, Card, Events, Held, Lines, Message, Slot, card_tip, stacked};
use crate::message_view::{
    CardHandlers, CardLook, Check, Content, DISMISS, card, fitted_address, fitted_message,
    text_lines,
};
use crate::metrics::{
    BAR, CLEAR, DOMAIN, EDGE_FADE, FIELD_ICON, FILTER_LABEL, FOOTER_PROFILE, FORM_LABEL, GUTTER,
    HAIRLINE, HEADING, ICON, ICON_BUTTON, LINE, LOCAL_NAME, MINI_AVATAR, MINI_BADGE, NAME_FIELD,
    NAME_FIELD_LIFT, NAME_TILE_LIFT, RADIUS, REASON_ICON, SENTENCE_MOST, SMALL, SPACE_2XL,
    SPACE_2XS, SPACE_L, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, TEXT, TILE_WIDTH, TIP_MARGIN,
    TIP_SKIPPED, TIP_WIDE, Tiles, VIEW_COLUMN, cell as cell_for, columns as columns_for,
    name_field_left, submenu_width, tiles,
};
use crate::more_menu::{
    Folded, MoreMenu, OnMore, label_room as more_label_room, more_layer, row_owner,
};
use crate::name::{Fit, NameLines};
use crate::notice::{
    self, explained, handed_refusal, own_name_tip, unclaimed, unfonted, unplaced, unread,
    unreadable,
};
use crate::numbers::{Primary, SHOWN_AFTER as NUMBERS_AFTER, rows_in_view};
use crate::palette::{self, Palette};
use crate::placement::{self, frame, framing};
use crate::preferences::{data_folder_line, refusal_lines};
use crate::progress::{
    Pending as Waited, Progress, SHOWN_AFTER, SLOW, chosen, dismissed, progress,
};
use crate::reading::{Reach, Unread, unread as unread_reason};
use crate::settings_view::{
    self, ADD_BROWSER, Added, Draw, Facts, Group, Named, PathField, Rule, Said, Sample,
    SettingsForm, settings_view,
};
use crate::text::{clipped, label, shown as cleaned};
use crate::tile::{Face, Handlers, Look, Name, TileSize, name_lines, name_room, tile};
use crate::tile_menu::{MenuEvent, OnMenu, TileMenu, menu_layer, widest_row};
use crate::tip::{Tip, TipFloor, TipOwner, Width, tip_layer};
use crate::top_row::{
    Filters, More, Select, Toggle, filter_segments, more_label, search_field, segment_width,
    top_row,
};
use crate::window_buttons::{Chrome, Presses, drag_area, window_buttons};
use crate::{act, answering, measure, sections, theme, toast};

pub type SystemSession = Session<SystemDirectories, SystemBrowsers, SystemStarter>;

const KEY_CONTEXT: &str = "Picker";
const QUICK_ROW_TITLE: &str = "Pinned and recent";
const BACK: &str = "back";
const SAMPLE_NAME: &str = "Work";
const SAMPLE_SWATCH: usize = 5;
const NAME_HINT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Grid,
    Settings,
    Folders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Grid,
    FirstRun,
    Settings,
    Folders,
}

pub struct Picker {
    session: SystemSession,
    page: Page,
    focused_page: Option<Drawn>,
    focus: FocusHandle,
    always: FocusHandle,
    remedy_focus: FocusHandle,
    claim: Option<String>,
    ringed: Option<EntityId>,
    revealed: Option<FocusHandle>,
    view_scroll: ScrollHandle,
    chooser: Option<Chooser>,
    images: Images,
    events: Events,
    link: Option<Pending>,
    bare: Option<Instant>,
    holder: Rc<Option<Holder>>,
    requests: Arc<Requests>,
    search: Entity<InputState>,
    query: String,
    filter: Filter,
    scroll: VirtualListScrollHandle,
    grid: Rc<Grid>,
    drawn: Option<Criteria>,
    folders: FolderForm,
    settings: SettingsForm,
    renaming: Option<naming::Renaming>,
    local_name: Entity<InputState>,
    name_field: Rc<Cell<Option<Bounds<Pixels>>>>,
    name_room: Bounds<Pixels>,
    setbacks: Setbacks,
    seen: Frame,
    maximised: bool,
    pending: Option<SettingsEdit>,
    settling: Option<Task<()>>,
    activations: Activations,
    selected: Option<ProfileId>,
    defaulted: Option<ProfileId>,
    columns: usize,
    numbered: Vec<ProfileId>,
    primary: Primary,
    numbers_wait: Option<Task<()>>,
    reveal: bool,
    menu: Option<TileMenu>,
    tip: Option<Tip>,
    tip_wait: Option<(TipOwner, Task<()>)>,
    selected_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    more: Option<MoreMenu>,
    more_bounds: Rc<Cell<Bounds<Pixels>>>,
    folded: Vec<Entry>,
    names: Names,
    dismissed: Vec<(PathBuf, String)>,
    window: AnyWindowHandle,
    asked: HashMap<Ticket, Instant>,
    hidden: Vec<Ticket>,
    holding: Vec<(Link, Instant)>,
    held: Option<HeldIn>,
    following: bool,
    _subscriptions: [Subscription; 16],
}

#[derive(Default)]
struct Names {
    family: SharedString,
    cell: Option<TileSize>,
    lines: HashMap<(String, bool), NameLines>,
}

impl Names {
    fn lines(
        &mut self,
        text: &str,
        (cell, marked): (TileSize, bool),
        window: &Window,
        family: &SharedString,
    ) -> NameLines {
        if self.family != *family || self.cell != Some(cell) {
            self.lines.clear();
            self.family = family.clone();
            self.cell = Some(cell);
        }
        self.lines
            .entry((text.to_owned(), marked))
            .or_insert_with(|| name_lines(text, name_room(cell, marked), window, family))
            .clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Criteria {
    query: String,
    filter: Filter,
}

pub struct Setbacks {
    pub unclaimed: Option<ClaimError>,
    pub font: Option<FontError>,
}

fn typeface(setbacks: &Setbacks) -> Option<&'static str> {
    setbacks.font.is_none().then_some(FAMILY)
}

const DRAG: &str = "window-drag";
const FILTER_SLIDE: &str = "filter-slide";
const SLIDE: Duration = Duration::from_millis(220);

struct Chosen {
    id: ProfileId,
    name: String,
    browser: String,
}

impl Picker {
    pub fn new(
        session: SystemSession,
        setbacks: Setbacks,
        opened: Opened,
        (holder, requests): (Rc<Option<Holder>>, Arc<Requests>),
        (reading, asked_at): (Vec<Task<Answered>>, HashMap<Ticket, Instant>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, Self::may_close).unwrap_or(true)
        });
        let mut events = Events {
            refused: opened.refused,
            change: opened.unrecorded,
            ..Events::default()
        };
        let held = opened
            .asking
            .as_ref()
            .filter(|asking| asking.held)
            .map(|_| {
                if opened.for_link {
                    HeldIn::ItsOwnWindow
                } else {
                    HeldIn::AWindowInUse
                }
            });
        let link = opened
            .asking
            .map(|asking| asked(&mut events, asking, session.profiles()));
        let bare = opened.bare.then(Instant::now);
        theme::apply(session.settings().theme, typeface(&setbacks), window, cx);
        let appearance = cx.observe_window_appearance(window, |picker, window, cx| {
            let chosen = picker.session.settings().theme;
            if chosen == Theme::System {
                theme::apply(chosen, typeface(&picker.setbacks), window, cx);
            }
        });
        let search = cx.new(|cx| search_field(window, cx));
        let searching = cx.subscribe_in(&search, window, |picker, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                picker.query = state.read(cx).value().to_string();
                picker.selected = None;
                picker.menu = None;
                picker.hide_tip(cx);
                cx.notify();
            }
        });
        let composing = cx.observe(&search, |_, _, cx| cx.notify());
        let routing = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let ours = event
                .context_stack
                .iter()
                .any(|context| context.contains(KEY_CONTEXT));
            routing
                .update(cx, |picker, cx| picker.hold(picker.primary.key(), cx))
                .ok();
            if ours {
                routing
                    .update(cx, |picker, cx| picker.key(&event.keystroke, window, cx))
                    .ok();
            } else if event.keystroke.key == "escape"
                && !event.keystroke.modifiers.modified()
                && window.focused(cx).is_some()
            {
                if toast::dismiss_focused(window, cx) {
                    cx.stop_propagation();
                } else {
                    routing
                        .update(cx, |picker, cx| picker.key(&event.keystroke, window, cx))
                        .ok();
                }
            }
        });
        let folders = FolderForm::new(window, cx);
        let adding = cx.subscribe_in(&folders.name, window, |picker, state, event, window, cx| {
            picker.field_focus(state, event, window, cx);
            if let InputEvent::PressEnter { .. } = event {
                picker.add_folder(window, cx);
            }
        });
        let renaming = cx.subscribe_in(
            &folders.new_name,
            window,
            |picker, state, event, window, cx| {
                picker.field_focus(state, event, window, cx);
                if let InputEvent::PressEnter { .. } = event {
                    picker.save_rename(cx);
                }
            },
        );
        let local_name = cx.new(|cx| bounded(InputState::new(window, cx), Bound::LocalName));
        let naming = cx.subscribe_in(&local_name, window, |picker, _, event, window, cx| {
            picker.naming_event(event, window, cx);
        });
        let settings = SettingsForm::new(window, cx);
        let programs = cx.subscribe_in(&settings.program, window, Self::form_event);
        let folders_of_data = cx.subscribe_in(&settings.data_folder, window, Self::form_event);
        let icons = cx.subscribe_in(&settings.icon, window, Self::form_event);
        let moved =
            cx.observe_window_bounds(window, |picker, window, cx| {
                if picker.renaming.as_ref().is_some_and(|renaming| {
                    renaming.window != (frame(window), window.is_maximized())
                }) {
                    picker.stop_naming(window, cx);
                }
                picker.moved(window, cx);
            });
        let hidden = cx.observe_window_visibility(window, |picker, shown, window, cx| {
            if !shown.is_visible() {
                picker.stop_naming(window, cx);
            }
        });
        let activated = cx.observe_window_activation(window, |picker, window, cx| {
            if !window.is_window_active() {
                picker.hold(Primary::Up, cx);
            }
            if picker.activations.refreshes(window.is_window_active()) {
                picker.read(cx);
                picker.read_store_again(window, cx);
            }
        });
        let closed = cx.on_release(|picker, _| {
            picker.record_pending();
        });
        let quitting = cx.on_app_quit(|picker, _| {
            picker.quit();
            async {}
        });
        let lost = cx.on_focus_lost(window, |picker, window, cx| picker.refocus(window, cx));
        let handle = window.window_handle();
        for task in reading {
            Self::await_answer(handle, task, cx);
        }
        for since in asked_at.values() {
            Self::watch(*since, cx);
        }
        let columns = columns_for(
            placement::content(window).size.width,
            tiles(session.settings().spacing),
        );
        Self {
            session,
            page: Page::Grid,
            focused_page: None,
            focus: cx.focus_handle(),
            always: cx.focus_handle().tab_stop(true),
            remedy_focus: cx.focus_handle(),
            claim: None,
            ringed: None,
            revealed: None,
            view_scroll: ScrollHandle::new(),
            chooser: None,
            images: Images::default(),
            events,
            link,
            bare,
            holder,
            requests,
            search,
            query: String::new(),
            filter: Filter::Every,
            scroll: VirtualListScrollHandle::new(),
            grid: Rc::default(),
            drawn: None,
            folders,
            settings,
            renaming: None,
            local_name,
            name_field: Rc::default(),
            name_room: Bounds::default(),
            setbacks,
            seen: frame(window),
            maximised: window.is_maximized(),
            pending: None,
            settling: None,
            activations: Activations::opened(window.is_window_active()),
            selected: None,
            defaulted: None,
            columns,
            numbered: Vec::new(),
            primary: Primary::Up,
            numbers_wait: None,
            reveal: false,
            menu: None,
            tip: None,
            tip_wait: None,
            selected_bounds: Rc::new(Cell::new(None)),
            more: None,
            more_bounds: Rc::default(),
            folded: Vec::new(),
            names: Names::default(),
            dismissed: Vec::new(),
            window: handle,
            asked: asked_at,
            hidden: Vec::new(),
            holding: Vec::new(),
            held,
            following: true,
            _subscriptions: [
                appearance,
                searching,
                composing,
                keys,
                adding,
                renaming,
                naming,
                programs,
                folders_of_data,
                icons,
                moved,
                hidden,
                activated,
                closed,
                quitting,
                lost,
            ],
        }
    }

    pub fn answer(&mut self, request: Request, cx: &mut Context<Self>) -> Answer {
        let answer = match request {
            Request::Show => Answer::Forward,
            Request::Open(link) => {
                self.read(cx);
                if self.session.awaits(&link) {
                    self.holding.push((link, Instant::now()));
                    return Answer::Held;
                }
                self.deliver(link, cx)
            }
            Request::Refused(refusal) => {
                self.events.refused = Some(handed_refusal(refusal));
                Answer::Forward
            }
            Request::Changed => {
                self.store_changed(cx);
                return Answer::Quiet;
            }
        };
        if answer == Answer::Forward {
            self.bare = None;
        }
        cx.notify();
        answer
    }

    fn deliver(&mut self, link: Link, cx: &mut Context<Self>) -> Answer {
        let answer = match self.session.deliver(link, SystemTime::now()) {
            Delivered::Started(launched) => {
                if let Some(error) = launched.unrecorded {
                    self.events.change = Some(notice::unrecorded(&error));
                }
                if self
                    .bare
                    .take()
                    .is_some_and(|opened| opened.elapsed() < BARE_START_GRACE)
                {
                    Answer::Close
                } else {
                    Answer::Quiet
                }
            }
            Delivered::Asking(asking) => {
                self.held = asking.held.then_some(HeldIn::AWindowInUse);
                self.link = Some(asked(&mut self.events, asking, self.session.profiles()));
                self.selected = None;
                self.menu = None;
                self.page_back(cx);
                Answer::Forward
            }
        };
        if answer == Answer::Forward {
            self.bare = None;
        }
        cx.notify();
        answer
    }

    pub fn take(&mut self, answered: Answered, cx: &mut Context<Self>) -> Vec<Answer> {
        let folders: Vec<PathBuf> = answered
            .data_dirs()
            .into_iter()
            .map(Path::to_path_buf)
            .collect();
        if self.session.take(answered) == Shown::Changed {
            self.shown_changed(&folders);
            self.following = true;
        }
        self.ask(cx);
        self.forget_answered();
        cx.notify();
        let mut answers: Vec<Answer> = self.settle_held(cx).into_iter().collect();
        let session = &self.session;
        let ready: Vec<Link> = self
            .holding
            .extract_if(.., |(link, _)| !session.awaits(link))
            .map(|(link, _)| link)
            .collect();
        answers.extend(ready.into_iter().map(|link| self.deliver(link, cx)));
        answers
    }

    pub fn overdue(&mut self, cx: &mut Context<Self>) -> Vec<Answer> {
        let due: Vec<Link> = self
            .holding
            .extract_if(.., |(_, since)| since.elapsed() >= SHOWN_AFTER)
            .map(|(link, _)| link)
            .collect();
        due.into_iter().map(|link| self.deliver(link, cx)).collect()
    }

    pub fn settle_held(&mut self, cx: &mut Context<Self>) -> Option<Answer> {
        let held = self.held?;
        let pending = self.link.as_ref()?;
        if self.session.awaits(&pending.link) {
            return None;
        }
        self.held = None;
        let link = pending.link.clone();
        cx.notify();
        match self.session.deliver(link, SystemTime::now()) {
            Delivered::Started(launched) => {
                self.link = None;
                if let Some(error) = launched.unrecorded {
                    self.events.change = Some(notice::unrecorded(&error));
                }
                Some(match held {
                    HeldIn::ItsOwnWindow => Answer::Close,
                    HeldIn::AWindowInUse => Answer::Quiet,
                })
            }
            Delivered::Asking(asking) => {
                self.held = asking.held.then_some(held);
                self.link = Some(asked(&mut self.events, asking, self.session.profiles()));
                None
            }
        }
    }

    pub fn touched(&mut self) {
        self.bare = None;
        if self.held == Some(HeldIn::ItsOwnWindow) {
            self.held = Some(HeldIn::AWindowInUse);
        }
    }

    pub fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let holder = Rc::clone(&self.holder);
        let holder = holder.as_ref().as_ref();
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        let mut stays = false;
        while let Some(request) = self.requests.take() {
            stays |= self.answer(request, cx) == Answer::Forward;
        }
        for (link, _) in mem::take(&mut self.holding) {
            stays |= self.deliver(link, cx) == Answer::Forward;
        }
        if stays {
            if let Some(holder) = holder {
                holder.answer_again();
            }
            false
        } else {
            release(holder);
            true
        }
    }

    fn quit(&mut self) {
        let holder = Rc::clone(&self.holder);
        let holder = holder.as_ref().as_ref();
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        let waiting = iter::from_fn(|| self.requests.take()).filter_map(|request| match request {
            Request::Open(link) => Some(link),
            Request::Show | Request::Refused(_) | Request::Changed => None,
        });
        let links: Vec<Link> = mem::take(&mut self.holding)
            .into_iter()
            .map(|(link, _)| link)
            .chain(waiting)
            .collect();
        for link in links {
            match self.session.start_unasked(&link, SystemTime::now()) {
                Some(Ok(_)) => {}
                Some(Err(error)) => eprintln!(
                    "{} arrived as the launcher quit and did not open. {}",
                    link.as_str(),
                    explained(&error)
                ),
                None => eprintln!(
                    "{} arrived as the launcher quit and did not open, because no profile is \
                     found.",
                    link.as_str()
                ),
            }
        }
        release(holder);
    }

    fn dismiss(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        match slot {
            Slot::Link => self.link = None,
            Slot::Slow => {
                let (tickets, waited) = self.waited();
                let hidden: Vec<Ticket> = dismissed(&waited)
                    .into_iter()
                    .filter_map(|index| tickets.get(index).copied())
                    .collect();
                self.hidden.extend(hidden);
            }
            Slot::Skipped(index) => {
                if let Some(unread) = self.skipped().into_iter().nth(index)
                    && let Reach::One(profile) = unread.reach
                {
                    self.dismissed.push((unread.data_dir, profile.written));
                }
            }
            _ => self.events.dismiss(slot),
        }
        self.hide_tip(cx);
        self.search.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn field_focus(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let field = state.entity_id();
        match event {
            InputEvent::Focus => {
                self.ringed = window.last_input_was_keyboard().then_some(field);
                cx.notify();
            }
            InputEvent::Blur if self.ringed == Some(field) => {
                self.ringed = None;
                cx.notify();
            }
            _ => {}
        }
    }

    fn form_event(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field_focus(state, event, window, cx);
        match event {
            InputEvent::PressEnter { .. } => self.add_browser(window, cx),
            InputEvent::Change => {
                if self.settings.adding {
                    self.settings.refusal = None;
                }
                cx.notify();
            }
            _ => {}
        }
    }

    fn toggle_always(&mut self, cx: &mut Context<Self>) {
        if let Some(pending) = self.link.as_mut() {
            pending.always = !pending.always;
            cx.notify();
        }
    }

    fn browsers_changed(&mut self, cx: &Context<Self>) {
        self.images.clear();
        self.ask(cx);
    }

    fn read(&mut self, cx: &Context<Self>) {
        self.session.reread();
        self.ask(cx);
    }

    fn store_changed(&self, cx: &Context<Self>) {
        let window = self.window;
        cx.spawn(async move |picker, cx| {
            window
                .update(cx, |_, window, cx| {
                    picker
                        .update(cx, |picker, cx| picker.read_store_again(window, cx))
                        .ok();
                })
                .ok();
        })
        .detach();
    }

    fn read_store_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.session.settings().theme;
        let folders: Vec<FolderId> = self
            .session
            .layout()
            .folders
            .iter()
            .map(|folder| folder.id)
            .collect();
        let added: Vec<BrowserId> = self
            .session
            .settings()
            .added
            .iter()
            .map(|added| added.id)
            .collect();
        let shown = self.session.read_store_again();
        self.ask(cx);
        if shown == Shown::Unchanged {
            return;
        }
        let chosen = self.session.settings().theme;
        if chosen != theme {
            theme::apply(chosen, typeface(&self.setbacks), window, cx);
        }
        self.keep_what_remains(&folders, &added);
        window.refresh();
        cx.notify();
    }

    fn keep_what_remains(&mut self, folders_before: &[FolderId], added_before: &[BrowserId]) {
        let layout = self.session.layout();
        let gone = |folder: FolderId| layout.folder(folder).is_none();
        let in_its_place = |folder: FolderId, control: fn(FolderId) -> String| {
            let position = folders_before
                .iter()
                .position(|before| *before == folder)
                .unwrap_or_default();
            after_removal(position, layout.folders.len())
                .and_then(|next| layout.folders.get(next))
                .map_or_else(|| NEW_FOLDER_ICON.to_owned(), |next| control(next.id))
        };
        if let Some(folder) = self.folders.renaming.filter(|folder| gone(*folder)) {
            self.folders.renaming = None;
            self.folders.rename_refusal = None;
            self.claim = Some(in_its_place(folder, rename_button));
        }
        if let Some(Chooser {
            target: IconFor::Folder(folder),
            ..
        }) = self.chooser
            && gone(folder)
        {
            self.chooser = None;
            self.claim = Some(in_its_place(folder, folder_icon_button));
        }
        let added = &self.session.settings().added;
        if let Some(browser) = self
            .settings
            .icon_menu
            .filter(|browser| !added.iter().any(|kept| kept.id == *browser))
        {
            self.settings.icon_menu = None;
            let position = added_before
                .iter()
                .position(|before| *before == browser)
                .unwrap_or_default();
            self.claim = Some(
                after_removal(position, added.len())
                    .and_then(|next| added.get(next))
                    .map_or_else(
                        || ADD_BROWSER.to_owned(),
                        |next| settings_view::browser_icon_button(next.id),
                    ),
            );
        }
        if let Some(menu) = &self.menu {
            let rebuilt = self.menu_for(menu.profile.clone(), menu.at, menu.leftward);
            if rebuilt.lines != menu.lines {
                self.menu = Some(rebuilt);
            }
        }
    }

    fn ask(&mut self, cx: &Context<Self>) {
        let reads = self.session.reads();
        if reads.is_empty() {
            return;
        }
        let now = Instant::now();
        self.asked
            .extend(reads.iter().map(|read| (read.ticket(), now)));
        for read in reads {
            Self::await_answer(self.window, answering(read, cx.background_executor()), cx);
        }
        self.forget_answered();
        Self::watch(now, cx);
    }

    fn await_answer(window: AnyWindowHandle, task: Task<Answered>, cx: &Context<Self>) {
        cx.spawn(async move |picker, cx| {
            let answered = task.await;
            let answers = picker
                .update(cx, |picker, cx| picker.take(answered, cx))
                .unwrap_or_default();
            for answer in answers {
                act(window, &picker, answer, cx);
            }
        })
        .detach();
    }

    fn watch(since: Instant, cx: &Context<Self>) {
        cx.spawn(async move |picker, cx| {
            for moment in [SHOWN_AFTER, SLOW] {
                let wait = (since + moment).saturating_duration_since(Instant::now());
                cx.background_executor().timer(wait).await;
                if picker.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn hold(&mut self, held: Primary, cx: &mut Context<Self>) {
        let was = mem::replace(&mut self.primary, held);
        if held != Primary::Waiting {
            self.numbers_wait = None;
        } else if was != Primary::Waiting {
            self.numbers_wait = Some(cx.spawn(async move |picker, cx| {
                cx.background_executor().timer(NUMBERS_AFTER).await;
                picker
                    .update(cx, |picker, cx| {
                        picker.primary = picker.primary.waited();
                        cx.notify();
                    })
                    .ok();
            }));
        }
        if was.shown() != held.shown() {
            cx.notify();
        }
    }

    fn forget_answered(&mut self) {
        let waiting: Vec<Ticket> = self
            .session
            .still_reading()
            .iter()
            .map(|waiting| waiting.ticket)
            .chain(self.session.finding().map(|finding| finding.ticket))
            .collect();
        self.asked.retain(|ticket, _| waiting.contains(ticket));
        self.hidden.retain(|ticket| waiting.contains(ticket));
    }

    fn shown_changed(&mut self, folders: &[PathBuf]) {
        for folder in folders {
            self.images.forget(folder);
        }
        let reported: Vec<(PathBuf, String)> = self
            .session
            .failures()
            .into_iter()
            .map(unread_reason)
            .filter_map(|unread| match unread.reach {
                Reach::One(profile) => Some((unread.data_dir, profile.written)),
                Reach::Every | Reach::Some => None,
            })
            .collect();
        self.dismissed.retain(|key| reported.contains(key));
    }

    fn waited(&self) -> (Vec<Ticket>, Vec<Waited<'_>>) {
        let now = Instant::now();
        let waited = |ticket: Ticket| {
            self.asked.get(&ticket).map_or(Duration::ZERO, |asked| {
                now.saturating_duration_since(*asked)
            })
        };
        let finding = self.session.finding().map(|finding| {
            (
                finding.ticket,
                Waited {
                    browser: None,
                    waited: waited(finding.ticket),
                    answered_before: finding.found_before,
                    hidden: self.hidden.contains(&finding.ticket),
                },
            )
        });
        finding
            .into_iter()
            .chain(self.session.still_reading().into_iter().map(|waiting| {
                (
                    waiting.ticket,
                    Waited {
                        browser: Some(waiting.browser),
                        waited: waited(waiting.ticket),
                        answered_before: waiting.answered_before,
                        hidden: self.hidden.contains(&waiting.ticket),
                    },
                )
            }))
            .unzip()
    }

    fn progress(&self) -> Option<Progress> {
        let (_, waited) = self.waited();
        progress(&waited, self.session.nothing_answered())
    }

    fn first_reading(&self) -> bool {
        self.session
            .finding()
            .is_some_and(|finding| !finding.found_before)
            || self
                .session
                .still_reading()
                .iter()
                .any(|waiting| !waiting.answered_before)
    }

    fn alone(&self) -> bool {
        self.session.profiles().is_empty() && !self.first_reading()
    }

    fn moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        if mem::replace(&mut self.maximised, window.is_maximized()) != self.maximised {
            cx.notify();
        }
        let now = frame(window);
        match settle(mem::replace(&mut self.seen, now), now, framing(window)) {
            Settle::Keep => {}
            Settle::Drop => {
                self.pending = None;
                self.settling = None;
            }
            Settle::Wait(edit) => {
                self.pending = Some(edit);
                let settled = cx.background_executor().timer(SETTLING);
                self.settling = Some(cx.spawn(async move |picker, cx| {
                    settled.await;
                    picker
                        .update(cx, |picker, cx| {
                            if let Some(message) = picker.record_pending() {
                                picker.events.change = Some(message);
                                cx.notify();
                            }
                        })
                        .ok();
                }));
            }
        }
    }

    fn record_pending(&mut self) -> Option<Message> {
        let edit = self.pending.take()?;
        if self.session.store_failure().is_some() {
            return None;
        }
        self.session
            .edit_settings(&edit)
            .err()
            .map(|error| unplaced(&error))
    }

    fn select_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        self.menu = None;
        self.more = None;
        self.hide_tip(cx);
        cx.notify();
    }

    fn toggle_more(&mut self, keyboard: bool, cx: &mut Context<Self>) {
        self.menu = None;
        self.hide_tip(cx);
        self.more = if self.more.is_some() {
            None
        } else {
            let chosen = self
                .folded
                .iter()
                .position(|entry| entry.filter == self.filter);
            let menu = MoreMenu {
                cursor: chosen.unwrap_or_default(),
                scroll: ScrollHandle::new(),
                lit: Rc::default(),
            };
            if keyboard || chosen.is_some() {
                menu.scroll.scroll_to_item(menu.cursor);
            }
            Some(menu)
        };
        cx.notify();
    }

    fn remedy(&mut self, remedy: Remedy, window: &mut Window, cx: &mut Context<Self>) {
        match remedy {
            Remedy::AddBrowser => self.start_adding(window, cx),
            Remedy::ShowEvery => self.filter = Filter::Every,
        }
        if remedy != Remedy::AddBrowser {
            self.search.update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldIn {
    ItsOwnWindow,
    AWindowInUse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Quiet,
    Held,
    Forward,
    Close,
}

fn asked(
    events: &mut Events,
    Asking { link, unruled, .. }: Asking,
    profiles: &[Profile],
) -> Pending {
    if let Some(why) = unruled {
        events.start = Some(notice::unruled(&link, &why, profiles));
    }
    Pending {
        link,
        always: false,
    }
}

fn shown<'a>(session: &'a SystemSession, query: &str, filter: &mut Filter, row: usize) -> View<'a> {
    *filter = surviving(*filter, session.layout());
    view(session.profiles(), session.layout(), query, *filter, row)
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
            name: profile.shown_name().to_owned(),
            browser: profile.browser.clone(),
        }
    }
}

struct Placed<'a> {
    profile: &'a Profile,
    emphasis: &'a [Range<usize>],
    column: usize,
}

struct Grid {
    lines: Vec<Line>,
    tight: bool,
    matching: bool,
    pinned_row: Option<Pixels>,
    cell: TileSize,
    numbered: Vec<ProfileId>,
    numbers_shown: bool,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            tight: false,
            matching: false,
            pinned_row: None,
            cell: TileSize {
                width: TILE_WIDTH,
                tiles: tiles(Spacing::Compact),
            },
            numbered: Vec::new(),
            numbers_shown: false,
        }
    }
}

enum Line {
    Label { text: String, filtered: bool },
    Tiles(Vec<Spot>),
    Separator,
}

struct Spot {
    index: Option<usize>,
    emphasis: Vec<Range<usize>>,
}

impl Line {
    fn height(&self, tight: bool, tiles: Tiles) -> Pixels {
        match self {
            Self::Label { filtered, .. } => label_line(tight, *filtered),
            Self::Tiles(_) => tiles.height,
            Self::Separator => between(tight) * 2.,
        }
    }
}

fn lines(
    shown: &View<'_>,
    columns: usize,
    session: &SystemSession,
    first_reading: bool,
) -> Vec<Line> {
    let spot = |profile: &Profile, emphasis: &[Range<usize>]| Spot {
        index: session.position(&profile.id),
        emphasis: emphasis.to_vec(),
    };
    match shown {
        View::Zones { quick, rest } => {
            let mut lines = Vec::new();
            if !quick.is_empty() {
                lines.push(Line::Label {
                    text: QUICK_ROW_TITLE.to_owned(),
                    filtered: false,
                });
                lines.push(Line::Tiles(
                    quick.iter().map(|profile| spot(profile, &[])).collect(),
                ));
                if !rest.is_empty() {
                    lines.push(Line::Separator);
                }
            }
            lines
                .extend(rest.chunks(columns).map(|row| {
                    Line::Tiles(row.iter().map(|profile| spot(profile, &[])).collect())
                }));
            lines
        }
        View::Matches(found) => {
            let mut lines: Vec<Line> = (!first_reading || !found.is_empty())
                .then(|| Line::Label {
                    text: matches_label(found.len()),
                    filtered: false,
                })
                .into_iter()
                .collect();
            lines.extend(found.chunks(columns).map(|row| {
                Line::Tiles(
                    row.iter()
                        .map(|found| spot(found.profile, &found.emphasis))
                        .collect(),
                )
            }));
            lines
        }
    }
}

fn matches_label(count: usize) -> String {
    match count {
        0 => "No profile matches".to_owned(),
        1 => "1 profile matches".to_owned(),
        count => format!("{count} profiles match"),
    }
}

struct Drawing<'a> {
    images: &'a mut Images,
    names: &'a mut Names,
    cell: TileSize,
    numbered: &'a [ProfileId],
    numbers_shown: bool,
    mark: WorkMark,
    layout: &'a Layout,
    selected: Option<&'a ProfileId>,
    shared: &'a Rc<Cell<Option<Bounds<Pixels>>>>,
    family: &'a SharedString,
    palette: &'a Palette,
    matching: bool,
    renaming: Option<(&'a ProfileId, &'a Entity<InputState>)>,
    width: Pixels,
    name_field: &'a Rc<Cell<Option<Bounds<Pixels>>>>,
    name_room: Bounds<Pixels>,
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = palette::current(cx);
        let tip: OnTip = {
            let picker = cx.weak_entity();
            Rc::new(move |hovered, tip, _, cx| {
                picker
                    .update(cx, |picker, cx| {
                        if hovered {
                            picker.hide_tip(cx);
                        }
                        picker.hover_tip(hovered, tip, cx);
                    })
                    .ok();
            })
        };
        let alone = self.page == Page::Grid && self.alone();
        cx.set_global(TipFloor(if self.page == Page::Grid {
            TIP_MARGIN
        } else {
            BAR + TIP_MARGIN
        }));
        let drawn = self.drawn_page();
        if self.focused_page.replace(drawn) != Some(drawn) {
            let picker = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                picker
                    .update(cx, |picker, cx| picker.refocus(window, cx))
                    .ok();
            });
        }
        let claim = self.claim.take();
        let draw = Draw {
            palette: &palette,
            tip: &tip,
            claim: claim.as_deref(),
            ringed: self.ringed,
        };
        let controls = controls();
        let covered = self.menu.is_some()
            || self.more.is_some()
            || self.chooser.is_some()
            || self.settings.icon_menu.is_some();
        let chrome = Chrome {
            controls,
            drag: drag_area(DRAG, (controls, covered), window, cx),
            buttons: window_buttons(
                (controls, covered),
                Self::presses(cx),
                &palette,
                &tip,
                window,
            ),
        };
        let body: Vec<AnyElement> = match self.page {
            Page::Grid if alone => self.first_run_page(
                &palette,
                &tip,
                (draw.claims(ADD_BY_HAND), chrome),
                window,
                cx,
            ),
            Page::Grid => {
                let away = pinned_away(-self.scroll.offset().y, self.grid.pinned_row);
                let slid = transition(
                    FILTER_SLIDE,
                    if away { 1. } else { 0. },
                    Transition::new(SLIDE),
                    window,
                    cx,
                );
                if self.reveal {
                    let picker = cx.weak_entity();
                    window.on_next_frame(move |_, cx| {
                        picker.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
                self.grid(&palette, &tip, (chrome, slid), window, cx)
            }
            Page::Settings => vec![self.settings_page(&draw, chrome, window, cx)],
            Page::Folders => self.folders_page(&draw, chrome, window, cx),
        };
        if self.page != Page::Grid {
            let picker = cx.weak_entity();
            window.on_next_frame(move |window, cx| {
                picker
                    .update(cx, |picker, cx| picker.reveal(window, cx))
                    .ok();
            });
        }
        let shown_tip = self
            .tip
            .as_ref()
            .map(|tip| tip_layer(tip, &palette, window, cx));
        v_flex()
            .key_context(KEY_CONTEXT)
            .when(self.page != Page::Grid || alone, |this| {
                this.track_focus(&self.focus)
            })
            .capture_any_mouse_down(cx.listener(|picker, _: &MouseDownEvent, _, _| {
                picker.touched();
            }))
            .on_modifiers_changed(cx.listener(|picker, event: &ModifiersChangedEvent, _, cx| {
                let held = picker.primary.modifiers(numbering(event.modifiers, cx));
                picker.hold(held, cx);
            }))
            .size_full()
            .bg(palette.window)
            .text_color(palette.text)
            .children(body)
            .children(shown_tip)
            .when(self.renaming.is_some(), |this| {
                this.child(Self::naming_presses(cx))
            })
    }
}

pub fn clicked(
    cx: &Context<Picker>,
    run: impl Fn(&mut Picker, &mut Window, &mut Context<Picker>) + 'static,
) -> OnClick {
    Rc::new(cx.listener(move |picker, event: &ClickEvent, window, cx| {
        picker.hide_tip(cx);
        run(picker, window, cx);
        if !matches!(event, ClickEvent::Keyboard(_)) {
            window.on_next_frame(|window, _| window.on_next_frame(rehover));
        }
    }))
}

// NOTE: an element drawn under a still pointer takes its hover only from a move; a click sends one.
fn rehover(window: &mut Window, cx: &mut App) {
    let moved = MouseMoveEvent {
        position: window.mouse_position(),
        pressed_button: None,
        modifiers: window.modifiers(),
    };
    window.dispatch_event(PlatformInput::MouseMove(moved), cx);
}

impl Picker {
    fn place(&self, window: &Window, cx: &App) -> Place {
        match self.page {
            Page::Grid if self.alone() => Place::Alone,
            Page::Grid if self.renaming.is_some() => Place::Editing,
            Page::Grid if self.search.focus_handle(cx).is_focused(window) => Place::Search,
            Page::Grid => Place::Grid,
            Page::Settings | Page::Folders if self.chooser.is_some() => Place::Choosing,
            Page::Settings | Page::Folders
                if self.folders.renaming.is_some()
                    || self.settings.adding
                    || self.settings.icon_menu.is_some() =>
            {
                Place::Editing
            }
            Page::Settings | Page::Folders => Place::View,
        }
    }

    fn drawn_page(&self) -> Drawn {
        match self.page {
            Page::Grid if self.alone() => Drawn::FirstRun,
            Page::Grid => Drawn::Grid,
            Page::Settings => Drawn::Settings,
            Page::Folders => Drawn::Folders,
        }
    }

    fn refocus(&self, window: &mut Window, cx: &mut App) {
        if self.drawn_page() == Drawn::Grid {
            if !self.search.focus_handle(cx).is_focused(window) {
                self.search.update(cx, |state, cx| state.focus(window, cx));
            }
        } else if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    fn presses(cx: &Context<Self>) -> Presses {
        Presses {
            minimise: clicked(cx, |_, window, _| window.minimize_window()),
            zoom: clicked(cx, |_, window, _| window.zoom_window()),
            close: clicked(cx, |picker, window, cx| {
                if picker.may_close(cx) {
                    window.remove_window();
                }
            }),
            close_key: cap(QUIT, cx),
        }
    }

    fn back_button(palette: &Palette, claim: bool, cx: &Context<Self>) -> TextButton {
        TextButton {
            id: BACK.into(),
            label: "Profiles".into(),
            icon: Some(IconName::ChevronLeft),
            cap: Some("Esc".to_owned()),
            tone: Tone::Quiet,
            scrolls: false,
            claim,
            palette: *palette,
            click: clicked(cx, Self::show_grid),
        }
    }

    fn first_run_page(
        &mut self,
        palette: &Palette,
        tip: &OnTip,
        (claim, chrome): (bool, Chrome),
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let family = cx.theme().font_family.clone();
        let unread: Vec<Unread> = self
            .session
            .failures()
            .into_iter()
            .map(unread_reason)
            .collect();
        let names: Vec<&str> = unread
            .iter()
            .map(|unread| unread.browser.as_str())
            .collect();
        let empty = alone(self.session.browsers(), self.session.profiles(), &names);
        let listing = empty
            .as_ref()
            .is_some_and(|empty| empty.glyph == Glyph::Alert);
        let cards = self.cards(palette, &family, tip, !listing, window, cx);
        let mut shown: Vec<AnyElement> = vec![chrome.drag.size_full().into_any_element()];
        let below_buttons = if chrome.controls == Controls::System || chrome.buttons.is_some() {
            BAR + SPACE_XL
        } else {
            SPACE_XL
        };
        if !cards.is_empty() {
            shown.push(
                v_flex()
                    .flex_shrink_0()
                    .px(GUTTER)
                    .pt(below_buttons)
                    .gap(SPACE_M)
                    .children(cards.into_iter().map(|card| v_flex().occlude().child(card)))
                    .into_any_element(),
            );
        }
        if let Some(empty) = empty {
            let heading = |text: &str| {
                f32::from(measure::width(
                    text,
                    HEADING,
                    FontWeight::NORMAL,
                    &family,
                    window,
                ))
            };
            let most = f32::from(SENTENCE_MOST);
            let sentence_width = (heading(&empty.sentence) > most)
                .then(|| px(balanced(&empty.sentence, most, heading).ceil()) + SPACE_M);
            let count = unread.len();
            let rows = if listing {
                unread
                    .into_iter()
                    .enumerate()
                    .map(|(index, unread)| {
                        let icon = self
                            .session
                            .browsers()
                            .iter()
                            .find(|browser| browser.name == unread.browser)
                            .and_then(|browser| browser.icon.as_ref())
                            .and_then(|icon| {
                                self.images.browser_icon(
                                    &unread.data_dir,
                                    icon,
                                    REASON_ICON,
                                    window,
                                    cx,
                                )
                            });
                        ReasonRow {
                            id: format!("reason-{index}").into(),
                            first: index == 0,
                            last: index + 1 == count,
                            browser: cleaned(&unread.browser),
                            icon,
                            reason: unread.reason,
                            help: unread.help,
                            palette: *palette,
                            tip: Rc::clone(tip),
                        }
                        .into_any_element()
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let gear = empty.gear;
            shown.push(
                first_run(
                    FirstRun {
                        alone: empty,
                        sentence_width,
                        rows,
                        click: clicked(cx, Self::start_adding),
                        claim,
                    },
                    palette,
                )
                .into_any_element(),
            );
            if gear {
                shown.push(
                    div()
                        .occlude()
                        .absolute()
                        .right(SPACE_XL)
                        .bottom(SPACE_M)
                        .child(Self::footer_button(
                            SETTINGS_BUTTON,
                            Some(cap(SETTINGS, cx)),
                            palette,
                            tip,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
        }
        shown.extend(chrome.buttons.map(|buttons| {
            buttons
                .absolute()
                .top_0()
                .right_0()
                .h(BAR)
                .into_any_element()
        }));
        shown
    }

    fn settings_page(
        &mut self,
        draw: &Draw<'_>,
        chrome: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = draw.palette;
        let mono = cx.theme().mono_font_family.clone();
        let family = cx.theme().font_family.clone();
        let session = &self.session;
        let images = &mut self.images;
        let path_room = VIEW_COLUMN - SPACE_S - ICON_BUTTON - SPACE_XL * 2. - ICON_BUTTON - SPACE_S;
        let measure_mono =
            |text: &str| measure::width(text, SMALL, FontWeight::NORMAL, &mono, window);
        let added = session
            .settings()
            .added
            .iter()
            .map(|browser| {
                let program = browser.executable.display().to_string();
                Added {
                    id: browser.id,
                    name: browser.name.clone(),
                    program_shown: fitted_path(
                        &cleaned(&program),
                        is_separator,
                        path_room,
                        measure_mono,
                    ),
                    program,
                    data_folder: browser.data_dir.display().to_string(),
                    icon: session
                        .profiles()
                        .iter()
                        .find(|profile| profile.id.data_dir == browser.data_dir)
                        .and_then(|profile| images.icon(profile, ICON, window, cx)),
                }
            })
            .collect();
        let measure_text =
            |text: &str| measure::width(text, TEXT, FontWeight::NORMAL, &family, window);
        let rules = session
            .layout()
            .rules
            .iter()
            .map(|rule| {
                let unicode = rule.host.unicode();
                let full = if unicode == rule.host.as_str() {
                    unicode.clone()
                } else {
                    format!("{unicode}\n{}", rule.host.as_str())
                };
                Rule {
                    host: rule.host.clone(),
                    shown: fitted_keeping_end(&cleaned(&unicode), DOMAIN, measure_text),
                    full,
                    profile: session
                        .profiles()
                        .iter()
                        .find(|profile| profile.id == rule.profile)
                        .map(|profile| {
                            (
                                profile.shown_name().to_owned(),
                                face_of(profile, images, MINI_AVATAR, (palette, window, cx)),
                            )
                        }),
                }
            })
            .collect();
        let names = session
            .layout()
            .names
            .iter()
            .filter_map(|named| {
                let profile = session
                    .profiles()
                    .iter()
                    .find(|profile| profile.id == named.profile)?;
                let local = cleaned(&named.name);
                Some(Named {
                    profile: profile.id.clone(),
                    local_cut: measure_text(&local) > LOCAL_NAME,
                    local,
                    own: cleaned(&profile.name),
                    browser: cleaned(&profile.browser),
                    face: face_of(profile, images, MINI_AVATAR, (palette, window, cx)),
                    badge: images.icon(profile, MINI_BADGE, window, cx),
                })
            })
            .collect();
        let sample = Sample {
            face: Face::Initials {
                letters: initials(SAMPLE_NAME),
                colours: palette.swatches[SAMPLE_SWATCH],
            },
            badge: images.chromium_logo(tiles(Spacing::Compact).badge, window, cx),
        };
        let icon_path = self.settings.icon.read(cx).value().to_string();
        let preview = (!icon_path.trim().is_empty())
            .then(|| images.file(Path::new(icon_path.trim()), FIELD_ICON, window, cx))
            .flatten();
        let form_room = VIEW_COLUMN - SPACE_XL * 3. - FORM_LABEL - ICON_BUTTON - SPACE_S;
        let measure_small =
            |text: &str| measure::width(text, SMALL, FontWeight::NORMAL, &family, window);
        let adding = self.settings.adding;
        let refusal = self.settings.refusal.as_ref().map(|(group, refusal)| {
            let form = *group == Group::Browsers && adding;
            let room = if form {
                form_room
            } else {
                VIEW_COLUMN - SPACE_XL * 2.
            };
            if let Some(lines) = refusal_lines(refusal, is_separator, room, measure_small) {
                let path = refusal
                    .path
                    .clone()
                    .map_or_else(String::new, |path| refusal.line[path].to_owned());
                let said = Said::Path {
                    lines,
                    path,
                    full: cleaned(&refusal.line),
                };
                return (*group, said);
            }
            if !form {
                return (*group, Said::Plain(refusal.line.clone()));
            }
            let line = cleaned(&refusal.line);
            let shown = if measure_small(&line) <= form_room * 2. {
                line.clone()
            } else {
                fitted_longest_word(&line, form_room, measure_small)
            };
            (*group, Said::Line { shown, full: line })
        });
        let field_room = form_room - HAIRLINE * 2. - SPACE_L * 2.;
        let fields = [PathField::Program, PathField::DataFolder, PathField::Icon].map(|path| {
            let state = self.settings.field(path).read(cx);
            let value = cleaned(&state.value());
            let room = if path == PathField::Icon {
                field_room + SPACE_L - SPACE_XS - FIELD_ICON - SPACE_M * 2. - CLEAR
            } else {
                field_room
            };
            let shown = fitted_path(&value, is_separator, room, measure_mono);
            (!state.focus_handle(cx).is_focused(window) && shown != value).then_some(shown)
        });
        let launcher_dir = session.launcher_dir();
        let data_room = VIEW_COLUMN - SPACE_XL * 2. - SPACE_S - ICON_BUTTON;
        let facts = Facts {
            theme: session.settings().theme,
            close: session.settings().close_after_launch,
            mark: session.settings().work_mark,
            spacing: session.settings().spacing,
            sample,
            added,
            rules,
            names,
            menu_cap: cap(MENU, cx),
            data_folder: launcher_dir.map(|dir| {
                let whole = cleaned(&dir.display().to_string());
                (
                    fitted_path(&whole, is_separator, data_room, measure_mono),
                    whole,
                )
            }),
            fields,
            unknown_folder: data_folder_line(launcher_dir),
            form: &self.settings,
            preview,
            refusal,
            mono,
        };
        let column = settings_view(&facts, draw, window, cx);
        sections::view(
            settings_view::TITLE,
            Self::back_button(palette, draw.claims(BACK), cx),
            column,
            &self.view_scroll,
            palette,
            chrome,
        )
        .into_any_element()
    }

    fn folders_page(
        &self,
        draw: &Draw<'_>,
        chrome: Chrome,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let palette = draw.palette;
        let family = cx.theme().font_family.clone();
        let layout = self.session.layout();
        let shelves: Vec<Shelf> = layout
            .folders
            .iter()
            .map(|folder| {
                let name = cleaned(&folder.name);
                let count = filed_count(layout, folder.id);
                let room = VIEW_COLUMN
                    - SPACE_S * 2.
                    - ICON_BUTTON * 3.
                    - SPACE_XS
                    - SPACE_XL * 3.
                    - measure::width(
                        &profile_count(count),
                        SMALL,
                        FontWeight::NORMAL,
                        &family,
                        window,
                    );
                Shelf {
                    id: folder.id,
                    cut: measure::width(&name, TEXT, FontWeight::NORMAL, &family, window) > room,
                    name,
                    icon: folder.icon,
                    count,
                }
            })
            .collect();
        let chooser = self.chooser.as_ref().map(|chooser| {
            let (title, current) = match chooser.target {
                IconFor::Folder(id) => shelves.iter().find(|shelf| shelf.id == id).map_or_else(
                    || (String::new(), FolderIcon::default()),
                    |shelf| (format!("Icon for {}", shelf.name), shelf.icon),
                ),
                IconFor::New => ("Icon for the new folder".to_owned(), self.folders.new_icon),
            };
            let list = self.folders.list.get();
            let row = self
                .folders
                .rows
                .borrow()
                .iter()
                .find(|(target, _)| *target == chooser.target)
                .map_or(list, |(_, bounds)| *bounds);
            let room = placement::content(window);
            let top = chooser_top(Room {
                row_top: row.top(),
                row_bottom: row.bottom(),
                list_bottom: list.bottom(),
                height: chooser_height(),
                window: room.bottom(),
            });
            let placed = ChooserPlace {
                at: point(list.left() + SPACE_2XS, top),
                title,
                current,
            };
            chooser_layer(chooser, &placed, room, palette, cx)
        });
        let column = folders_view::folders_view(
            &shelves,
            &self.folders,
            self.chooser.as_ref(),
            &cap(MENU, cx),
            draw,
            window,
            cx,
        );
        let mut shown = vec![
            sections::view(
                folders_view::TITLE,
                Self::back_button(palette, draw.claims(BACK), cx),
                column,
                &self.view_scroll,
                palette,
                chrome,
            )
            .into_any_element(),
        ];
        shown.extend(chooser);
        shown
    }

    fn grid(
        &mut self,
        palette: &Palette,
        tip: &OnTip,
        (chrome, slid): (Chrome, f32),
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let palette = *palette;
        let tiles = tiles(self.session.settings().spacing);
        let width = placement::content(window).size.width;
        let columns = columns_for(width, tiles);
        self.columns = columns;
        let cell = TileSize {
            width: cell_for(width, columns),
            tiles,
        };
        let select: Select = Rc::new(cx.listener(|picker, filter: &Filter, _, cx| {
            picker.select_filter(*filter, cx);
        }));
        let on_menu: OnMenu = Rc::new(cx.listener(|picker, event: &MenuEvent, window, cx| {
            picker.menu_event(event, window, cx);
        }));
        let family = cx.theme().font_family.clone();
        let cards = self.cards(&palette, &family, tip, true, window, cx);
        let tight = !cards.is_empty();
        let buttons = vec![
            Self::footer_button(FOLDERS_BUTTON, None, &palette, tip, cx),
            Self::footer_button(SETTINGS_BUTTON, Some(cap(SETTINGS, cx)), &palette, tip, cx),
        ];
        let remedy_focus = self.remedy_focus.clone();
        let picker = cx.weak_entity();
        let on_more: OnMore = Rc::new(move |filter, _, cx| {
            picker
                .update(cx, |picker, cx| {
                    picker.more = None;
                    if let Some(filter) = filter {
                        picker.select_filter(filter, cx);
                    }
                    cx.notify();
                })
                .ok();
        });
        let picker = cx.weak_entity();
        let toggle_more: Toggle = Rc::new(move |window, cx| {
            let keyboard = window.last_input_was_keyboard();
            picker
                .update(cx, |picker, cx| picker.toggle_more(keyboard, cx))
                .ok();
        });
        let first_reading = self.first_reading();
        let Self {
            session,
            images,
            more,
            more_bounds,
            folded,
            link,
            search,
            query,
            filter,
            scroll,
            grid,
            drawn,
            selected,
            defaulted,
            following,
            reveal,
            menu,
            selected_bounds,
            numbered: numbered_ids,
            primary,
            renaming,
            name_room,
            ..
        } = self;
        let layout = session.layout();
        let shown = shown(session, query, filter, columns);
        scroll_to_top_on_change(
            drawn,
            scroll.base_handle(),
            Criteria {
                query: query.clone(),
                filter: *filter,
            },
        );
        let pending = link.as_ref().map(|pending| &pending.link);
        let from = chosen(selected.as_ref(), defaulted.as_ref(), mem::take(following));
        *selected = kept(from, &shown, layout, pending).map(|profile| profile.id.clone());
        *defaulted = default_selection(&shown, layout, pending).map(|profile| profile.id.clone());
        let current = selected.as_ref().and_then(|id| {
            shown
                .profiles()
                .into_iter()
                .find(|profile| profile.id == *id)
        });
        if menu
            .as_ref()
            .is_some_and(|menu| current.is_none_or(|profile| profile.id != menu.profile))
        {
            *menu = None;
        }
        if renaming
            .as_ref()
            .is_some_and(|renaming| current.is_none_or(|profile| profile.id != renaming.profile))
        {
            *renaming = None;
        }
        let empty = if first_reading {
            None
        } else {
            empty_state(&shown, query, *filter, layout)
        };
        let mut built = lines(&shown, columns, session, first_reading);
        let every = entries(layout);
        let measure = |text: &str| measure::width(text, SMALL, FontWeight::MEDIUM, &family, window);
        let labels: Vec<String> = every
            .iter()
            .map(|entry| fitted_halves(&entry.label, FILTER_LABEL, measure))
            .collect();
        let widths: Vec<Pixels> = labels
            .iter()
            .map(|label| segment_width(measure(label)))
            .collect();
        let line = placement::content(window).size.width - GUTTER * 2.;
        let pinned_row = matches!(&shown, View::Zones { quick, .. } if !quick.is_empty())
            .then_some(tiles.height);
        let head_text = match built.first() {
            Some(Line::Label { text, .. }) if empty.is_none() => Some(text.clone()),
            _ => None,
        };
        let fixed = empty.is_none()
            && line_place(head_text.is_some(), !every.is_empty()) == LinePlace::Fixed;
        if fixed && head_text.is_some() {
            built.remove(0);
        }
        let labelled = head_text.as_deref().filter(|text| !text.is_empty());
        let whole = filter_room(line, None);
        let room = labelled.map_or(whole, |text| {
            filter_room_at(slid, filter_room(line, Some(measure(text))), whole)
        });
        let more_width = |hidden| segment_width(measure(&more_label(hidden)));
        let shown_entries = kept_segments(&widths, SPACE_2XS, room, more_width).min(every.len());
        let hidden = every.len() - shown_entries;
        let filter_width = widths[..shown_entries]
            .iter()
            .chain((hidden > 0).then(|| more_width(hidden)).as_ref())
            .fold(SPACE_2XS, |total, width| total + *width + SPACE_2XS);
        *folded = every[shown_entries..].to_vec();
        if folded.is_empty() {
            *more = None;
        }
        let more_segment = (!folded.is_empty()).then(|| More {
            count: folded.len(),
            chosen: folded.iter().any(|entry| entry.filter == *filter),
            open: more.is_some(),
            toggle: Rc::clone(&toggle_more),
            bounds: Rc::clone(more_bounds),
        });
        let filters = (!every.is_empty()).then(|| Filters {
            entries: every[..shown_entries].to_vec(),
            labels: labels[..shown_entries].to_vec(),
            tip: Rc::clone(tip),
            selected: *filter,
            select: Rc::clone(&select),
            more: more_segment,
        });
        let head = fixed.then(|| {
            let left = (slid > 0.).then(|| filter_left(slid, line, filter_width));
            zone_label(
                line_label(head_text.as_deref(), slid),
                tight,
                filters.as_ref().map(|filters| (filters, left)),
                &palette,
            )
        });
        let (mut first_row, mut revealed) = (None, None);
        for (index, line) in built.iter().enumerate() {
            if let Line::Tiles(spots) = line {
                first_row.get_or_insert(index);
                if spots.iter().any(|spot| {
                    spot.index
                        .and_then(|index| session.profiles().get(index))
                        .is_some_and(|profile| Some(&profile.id) == selected.as_ref())
                }) {
                    revealed = Some(index);
                }
            }
        }
        let under = if fixed { Under::Line } else { Under::Bar };
        let list_top = if fixed { Pixels::ZERO } else { line_top(tight) };
        if let Some(index) = revealed.filter(|_| mem::take(reveal)) {
            let row = built[..index]
                .iter()
                .fold(list_top, |top, line| top + line.height(tight, tiles));
            let offset = scroll.offset();
            match revealed_at(row, -offset.y, edge_depth(under, tight)) {
                _ if Some(index) == first_row => scroll.set_offset(Point::default()),
                Some(scrolled) => scroll.set_offset(point(offset.x, -scrolled)),
                None => scroll.scroll_to_item(index, ScrollStrategy::Top),
            }
        }
        let in_view = rows_in_view(
            built
                .iter()
                .map(|line| (line.height(tight, tiles), matches!(line, Line::Tiles(_)))),
            list_top,
            -scroll.offset().y,
            scroll.base_handle().bounds().size.height,
        );
        *numbered_ids = if empty.is_some() {
            Vec::new()
        } else {
            numbered(&shown, columns, in_view)
                .iter()
                .map(|profile| profile.id.clone())
                .collect()
        };
        let numbers_shown =
            primary.shown() && menu.is_none() && more.is_none() && !numbered_ids.is_empty();
        let sizes: Rc<Vec<Size<Pixels>>> = Rc::new(
            built
                .iter()
                .map(|line| size(Pixels::ZERO, line.height(tight, tiles)))
                .collect(),
        );
        *grid = Rc::new(Grid {
            lines: built,
            tight,
            matching: matches!(shown, View::Matches(_)),
            pinned_row,
            cell,
            numbered: numbered_ids.clone(),
            numbers_shown,
        });
        selected_bounds.set(None);
        let remedy_keyed =
            remedy_focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        let remedy = empty.as_ref().and_then(|empty| empty.remedy).map(|remedy| {
            div()
                .relative()
                .track_focus(&remedy_focus)
                .child(
                    Button::new("remedy")
                        .outline()
                        .focus_ring(false)
                        .label(remedy.label())
                        .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                            picker.remedy(remedy, window, cx);
                        })),
                )
                .when(remedy_keyed, |this| {
                    this.child(ring(RADIUS, Pixels::ZERO, &palette))
                })
        });
        let detail = current.map(|profile| Detail {
            icon: images.icon(profile, ICON, window, cx),
            browser: profile.browser.clone(),
            profile: profile.name.clone(),
            profile_tip: own_name_tip(
                &cleaned(&profile.name),
                measure::width(
                    &cleaned(&profile.name),
                    SMALL,
                    FontWeight::NORMAL,
                    &family,
                    window,
                ) > FOOTER_PROFILE,
            ),
            account: profile.account.clone(),
            managed: in_footer(profile.is_managed, session.settings().work_mark),
        });
        let hints = if numbers_shown {
            Hints::Numbers {
                lead: primary_cap("", cx),
                last: numbered_ids.len(),
            }
        } else {
            Hints::Keys(
                [
                    Some((Hint::Enter, OPEN)),
                    Some((Hint::ShiftEnter, PRIVATE)),
                    pending.map(|_| (Hint::Shortcut(keys::ALWAYS), ALWAYS)),
                    Some((Hint::Shortcut(MENU), MORE)),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )
        };
        let menu = menu.as_ref().map(|menu| {
            let measure =
                |text: &str| measure::width(text, TEXT, FontWeight::NORMAL, &family, window);
            let sub_width = submenu_width(widest_row(menu, measure));
            menu_layer(
                menu,
                sub_width,
                placement::content(window),
                &palette,
                &on_menu,
                cx,
            )
        });
        let muted = palette.secondary;
        let measure_row =
            |text: &str| measure::width(text, TEXT, FontWeight::NORMAL, &family, window);
        let folded_labels: Vec<String> = folded
            .iter()
            .map(|entry| {
                let room = more_label_room(entry.filter == *filter);
                fitted_halves(&entry.label, room, measure_row)
            })
            .collect();
        let keyed_row = more.as_ref().and_then(|menu| {
            let entry = folded.get(menu.cursor)?;
            let lit = menu.lit.get();
            (window.last_input_was_keyboard()
                && lit != Bounds::default()
                && folded_labels.get(menu.cursor) != Some(&entry.label))
            .then(|| {
                tip_layer(
                    &Tip::above(row_owner(menu.cursor), entry.label.clone(), lit),
                    &palette,
                    window,
                    cx,
                )
            })
        });
        let more_menu = more.as_ref().map(|menu| {
            more_layer(
                menu,
                Folded {
                    entries: folded,
                    labels: &folded_labels,
                    selected: *filter,
                },
                more_bounds.get(),
                placement::content(window),
                &palette,
                &on_more,
                tip,
            )
        });
        let top = top_row(
            search,
            search.read(cx).value().is_empty(),
            (leading(chrome.controls, Pixels::ZERO), chrome.buttons),
            &palette,
        );
        let mut shown_children: Vec<AnyElement> =
            vec![chrome.drag.right_0().h(BAR).into_any_element()];
        shown_children.push(top.into_any_element());
        if tight {
            shown_children.push(
                v_flex()
                    .flex_shrink_0()
                    .px(GUTTER)
                    .pt(SPACE_XL)
                    .gap(SPACE_M)
                    .children(cards)
                    .into_any_element(),
            );
        }
        let top = line_top(tight);
        let headed = head.is_some();
        let edge = empty
            .is_none()
            .then(|| under_the_line(under, tight, -scroll.offset().y, &palette))
            .flatten();
        let mut room = scroll.base_handle().bounds();
        if edge.is_some() {
            let depth = edge_depth(under, tight);
            room.origin.y += depth;
            room.size.height -= depth;
        }
        *name_room = room;
        let list = match empty {
            Some(empty) => div()
                .id("profiles")
                .relative()
                .size_full()
                .track_scroll(scroll.base_handle())
                .overflow_y_scroll()
                .px(GUTTER)
                .pt(top)
                .pb(SPACE_2XL)
                .children(filters.as_ref().map(|filters| {
                    div()
                        .absolute()
                        .top(top)
                        .left(GUTTER)
                        .right(GUTTER)
                        .child(on_the_line(filters, None, &palette))
                }))
                .child(
                    v_flex()
                        .pt_16()
                        .items_center()
                        .gap_3()
                        .child(div().text_color(muted).child(empty.sentence))
                        .children(remedy),
                )
                .into_any_element(),
            None => v_virtual_list(cx.entity(), "profiles", sizes, Self::grid_lines)
                .track_scroll(scroll)
                .px(GUTTER)
                .pt(if headed { Pixels::ZERO } else { top })
                .pb(SPACE_2XL)
                .into_any_element(),
        };
        shown_children.extend(head.map(|head| {
            div()
                .flex_shrink_0()
                .px(GUTTER)
                .pt(top)
                .child(head)
                .into_any_element()
        }));
        shown_children.push(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(list)
                .children(edge)
                .vertical_scrollbar(&*scroll)
                .into_any_element(),
        );
        shown_children.push(footer(detail, hints, buttons, &palette, tip, cx).into_any_element());
        shown_children.extend(menu);
        shown_children.extend(more_menu);
        shown_children.extend(keyed_row);
        shown_children
    }
}

impl Picker {
    fn grid_lines(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let palette = palette::current(cx);
        let family = cx.theme().font_family.clone();
        let lines = Rc::clone(&self.grid);
        let Self {
            session,
            images,
            names,
            selected,
            selected_bounds,
            renaming,
            local_name,
            name_field,
            name_room,
            ..
        } = self;
        let profiles = session.profiles();
        let mut drawing = Drawing {
            images,
            names,
            cell: lines.cell,
            numbered: &lines.numbered,
            numbers_shown: lines.numbers_shown,
            mark: session.settings().work_mark,
            layout: session.layout(),
            selected: selected.as_ref(),
            shared: selected_bounds,
            family: &family,
            palette: &palette,
            matching: lines.matching,
            renaming: renaming
                .as_ref()
                .map(|renaming| (&renaming.profile, &*local_name)),
            width: placement::content(window).size.width,
            name_field,
            name_room: *name_room,
        };
        let tight = lines.tight;
        lines
            .lines
            .get(range)
            .unwrap_or_default()
            .iter()
            .map(|line| match line {
                Line::Label { text, .. } => {
                    zone_label(text.clone(), tight, None, &palette).into_any_element()
                }
                Line::Separator => div()
                    .h(line.height(tight, lines.cell.tiles))
                    .pt(between(tight))
                    .child(div().mx(SPACE_M).h(HAIRLINE).bg(palette.line))
                    .into_any_element(),
                Line::Tiles(spots) => {
                    let mut field = None;
                    let tiles: Vec<AnyElement> = spots
                        .iter()
                        .enumerate()
                        .filter_map(|(column, spot)| {
                            let placed = Placed {
                                profile: profiles.get(spot.index?)?,
                                emphasis: &spot.emphasis,
                                column,
                            };
                            let (tile, named) = tile_element(&placed, &mut drawing, window, cx);
                            field = field.take().or(named);
                            Some(tile)
                        })
                        .collect();
                    h_flex()
                        .relative()
                        .items_start()
                        .children(tiles)
                        .children(field)
                        .into_any_element()
                }
            })
            .collect()
    }
}

fn face_of(
    profile: &Profile,
    images: &mut Images,
    drawn: Pixels,
    (palette, window, cx): (&Palette, &Window, &App),
) -> Face {
    match avatar(profile) {
        Avatar::Picture {
            file,
            initials,
            colours,
        } => images.picture(profile, file, drawn, window).map_or_else(
            || Face::Initials {
                letters: initials,
                colours: colours.swatch(palette),
            },
            Face::Picture,
        ),
        Avatar::Drawing { drawing, colours } => images
            .drawing(drawing, colours.paint(palette), drawn, window, cx)
            .map_or_else(|| initials_of(profile, palette), Face::Picture),
        Avatar::Initials { letters, colours } => Face::Initials {
            letters,
            colours: colours.swatch(palette),
        },
    }
}

fn initials_of(profile: &Profile, palette: &Palette) -> Face {
    Face::Initials {
        letters: initials(profile.shown_name()),
        colours: palette.swatches[swatch(&profile.id)],
    }
}

fn tile_element(
    placed: &Placed<'_>,
    drawing: &mut Drawing<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> (AnyElement, Option<AnyElement>) {
    let Placed {
        profile,
        emphasis,
        column,
    } = *placed;
    let palette = drawing.palette;
    let naming = drawing
        .renaming
        .filter(|(renamed, _)| **renamed == profile.id)
        .map(|(_, state)| state);
    let cell = drawing.cell;
    let selected = drawing.selected == Some(&profile.id);
    let number = drawing
        .numbered
        .iter()
        .position(|id| *id == profile.id)
        .map(|index| index + 1);
    let labelled = label(profile.shown_name(), &profile.id.selector);
    let face = match face_of(
        profile,
        drawing.images,
        cell.tiles.disc,
        (palette, window, cx),
    ) {
        Face::Initials { colours, .. } if labelled.stand_in => Face::Initials {
            letters: String::new(),
            colours,
        },
        face => face,
    };
    let mark = on_tile(profile.is_managed, drawing.mark);
    let marked = mark == crate::mark::Mark::BeforeName;
    let NameLines { text, kept, fit } = if naming.is_some() {
        NameLines {
            text: String::new(),
            kept: 0,
            fit: Fit::Whole,
        }
    } else {
        drawing
            .names
            .lines(&labelled.text, (cell, marked), window, drawing.family)
    };
    let emphasis = emphasis
        .iter()
        .filter(|_| labelled.text == profile.shown_name())
        .filter(|range| range.start < kept)
        .map(|range| range.start..range.end.min(kept))
        .collect();
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let owner = TipOwner::Tile(profile.id.clone());
    let (id, menu_id) = (profile.id.clone(), profile.id.clone());
    let full_name = SharedString::from(labelled.text.clone());
    let hovered_bounds = Rc::clone(&bounds);
    let shared = Rc::clone(drawing.shared);
    let key = number.map(|number| primary_cap(&number.to_string(), cx));
    let look = Look {
        cell,
        label: format!("{} in {}", labelled.text, cleaned(&profile.browser)),
        face,
        badge: drawing.images.icon(profile, cell.tiles.badge, window, cx),
        digit: number.filter(|_| drawing.numbers_shown),
        selected,
        pinned: drawing.layout.is_pinned(&profile.id),
        mark,
        name: Name {
            text,
            emphasis,
            matching: drawing.matching,
            stand_in: labelled.stand_in,
            fit,
        },
    };
    let handlers = Handlers {
        open: cx.listener(move |picker, _: &ClickEvent, window, cx| {
            picker.open_profile(&id, false, window, cx);
        }),
        menu: cx.listener(move |picker, event: &MouseDownEvent, _, cx| {
            picker.open_menu(menu_id.clone(), event.position, cx);
        }),
        hover: cx.listener(move |picker, hovered: &bool, _, cx| {
            if fit != Fit::Whole || key.is_some() {
                let mut tip = Tip::above(owner.clone(), full_name.clone(), hovered_bounds.get());
                tip.key.clone_from(&key);
                if fit != Fit::Whole {
                    tip.lift = NAME_TILE_LIFT;
                }
                picker.hover_tip(*hovered, tip, cx);
            }
        }),
        bounds: move |tile: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            bounds.set(tile);
            if selected {
                shared.set(Some(tile));
            }
        },
    };
    let field = naming.map(|state| name_field(state, profile, column, drawing, window, cx));
    let tile = tile(
        SharedString::from(format!(
            "tile-{}-{}",
            profile.id.data_dir.display(),
            profile.id.selector.display()
        )),
        look,
        palette,
        handlers,
    )
    .into_any_element();
    (tile, field)
}

fn name_field(
    state: &Entity<InputState>,
    profile: &Profile,
    column: usize,
    drawing: &Drawing<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> AnyElement {
    let (cell, palette) = (drawing.cell, drawing.palette);
    let own = cleaned(&profile.name);
    let shown = Rc::clone(drawing.name_field);
    let room = drawing.name_room;
    let picker = cx.weak_entity();
    let tile_left = cell.width * f32::from(u16::try_from(column).unwrap_or(u16::MAX));
    div()
        .absolute()
        .left(tile_left + name_field_left(column, cell.width, drawing.width))
        .top(cell.tiles.name_top() - NAME_FIELD_LIFT)
        .w(NAME_FIELD)
        .flex()
        .occlude()
        .on_prepaint(
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                shown.set(Some(bounds));
                if !wholly_inside(bounds, room) {
                    window.defer(cx, move |window, cx| {
                        picker
                            .update(cx, |picker, cx| picker.stop_naming(window, cx))
                            .ok();
                    });
                }
            },
        )
        .child(
            field(
                Field {
                    state,
                    paste: Some(Bound::LocalName),
                    label: format!("Name of your own for {own}").into(),
                    placeholder: format!("{} (the browser’s name)", clipped(&own, NAME_HINT))
                        .into(),
                    mono: None,
                    ringed: true,
                    lead: None,
                    trail: counter(state, Bound::LocalName, palette, cx),
                    cut: None,
                },
                palette,
                window,
                cx,
            )
            .bg(palette.raised),
        )
        .into_any_element()
}

impl Picker {
    fn skipped(&self) -> Vec<Unread> {
        self.session
            .failures()
            .into_iter()
            .map(unread_reason)
            .filter(|unread| match &unread.reach {
                Reach::One(profile) => !self
                    .dismissed
                    .contains(&(unread.data_dir.clone(), profile.written.clone())),
                Reach::Every | Reach::Some => false,
            })
            .collect()
    }

    fn cards(
        &self,
        palette: &Palette,
        family: &SharedString,
        tip: &OnTip,
        reading: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let failures: Vec<Unread> = if reading {
            self.session
                .failures()
                .into_iter()
                .map(unread_reason)
                .collect()
        } else {
            Vec::new()
        };
        let skipped = if reading { self.skipped() } else { Vec::new() };
        let (progress, slow) = match self.progress() {
            Some(Progress { text, slow }) => {
                let told = Message {
                    lead: "",
                    quote: None,
                    text,
                    cause: None,
                };
                if slow {
                    (None, Some(told))
                } else {
                    (Some(told), None)
                }
            }
            None => (None, None),
        };
        let held = Held {
            unreadable: self
                .session
                .store_failure()
                .map(|failure| unreadable(failure, self.session.store_stopped())),
            reading: progress,
            slow,
            unread: failures
                .iter()
                .filter(|unread| !matches!(unread.reach, Reach::One(_)))
                .map(unread)
                .collect(),
            skipped: skipped.iter().map(unread).collect(),
            unclaimed: self.setbacks.unclaimed.as_ref().map(unclaimed),
            font: self.setbacks.font.as_ref().map(unfonted),
        };
        stacked(held, &self.events, self.link.as_ref())
            .into_iter()
            .enumerate()
            .map(|(index, Card { slot, body })| {
                let (content, cause, lines) = match body {
                    Body::Text(message) => {
                        let message = fitted_message(message, slot.dismissible(), family, window);
                        let lines = text_lines(&message, slot.dismissible(), family, window);
                        let cause = card_tip(&message, lines);
                        (Content::Text(message), cause, lines)
                    }
                    Body::Link(pending) => (
                        Content::Link {
                            address: fitted_address(&pending.link, family, window),
                            always: pending.always,
                        },
                        None,
                        Lines::One,
                    ),
                };
                let bounds = Rc::new(Cell::new(Bounds::default()));
                let hovered_bounds = Rc::clone(&bounds);
                let handlers = CardHandlers {
                    check: Check {
                        focus: self.always.clone(),
                        keyed: keyed(&self.always, window),
                    },
                    toggle: Box::new(cx.listener(|picker, _: &ClickEvent, _, cx| {
                        picker.toggle_always(cx);
                    })),
                    hover: Box::new(cx.listener(move |picker, hovered: &bool, _, cx| {
                        if let Some(cause) = &cause {
                            let mut tip = Tip::above(
                                TipOwner::Card(index),
                                cause.clone(),
                                hovered_bounds.get(),
                            );
                            tip.width = if matches!(slot, Slot::Skipped(_)) {
                                Width::Most(TIP_SKIPPED)
                            } else {
                                Width::Fixed(TIP_WIDE)
                            };
                            picker.hover_tip(*hovered, tip, cx);
                        }
                    })),
                    bounds: Box::new(move |card: Bounds<Pixels>, _: &mut Window, _: &mut App| {
                        bounds.set(card);
                    }),
                    dismiss: slot.dismissible().then(|| {
                        IconButton {
                            id: slot.id(),
                            icon: IconName::X,
                            label: DISMISS.into(),
                            key: None,
                            look: ButtonLook::Plain {
                                fill: palette.hover_popover,
                            },
                            danger: false,
                            claim: false,
                            palette: *palette,
                            click: clicked(cx, move |picker, window, cx| {
                                picker.dismiss(slot, window, cx);
                            }),
                            tip: Rc::clone(tip),
                            with: None,
                        }
                        .into_any_element()
                    }),
                };
                card(
                    CardLook {
                        index,
                        slot,
                        content,
                        lines,
                    },
                    palette,
                    handlers,
                )
            })
            .collect()
    }

    fn footer_button(
        place: FooterPlace,
        key: Option<String>,
        palette: &Palette,
        tip: &OnTip,
        cx: &Context<Self>,
    ) -> AnyElement {
        let FooterPlace {
            id,
            icon,
            label,
            open,
        } = place;
        IconButton {
            id: id.into(),
            icon,
            label: label.into(),
            key,
            look: ButtonLook::Plain {
                fill: palette.hover,
            },
            danger: false,
            claim: false,
            palette: *palette,
            click: clicked(cx, open),
            tip: Rc::clone(tip),
            with: None,
        }
        .into_any_element()
    }
}

#[derive(Clone, Copy)]
struct FooterPlace {
    id: &'static str,
    icon: IconName,
    label: &'static str,
    open: fn(&mut Picker, &mut Window, &mut Context<Picker>),
}

const FOLDERS_BUTTON: FooterPlace = FooterPlace {
    id: "folders",
    icon: IconName::Folder,
    label: folders_view::TITLE,
    open: Picker::open_folders,
};

const SETTINGS_BUTTON: FooterPlace = FooterPlace {
    id: "settings",
    icon: IconName::Settings,
    label: settings_view::TITLE,
    open: Picker::open_settings,
};

const fn between(tight: bool) -> Pixels {
    if tight { SPACE_M } else { SPACE_2XL }
}

fn zone_label(
    text: String,
    tight: bool,
    filter: Option<(&Filters, Option<Pixels>)>,
    palette: &Palette,
) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .h(label_line(tight, filter.is_some()))
        .pl(SPACE_M)
        .text_size(SMALL)
        .line_height(LINE)
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.secondary)
        .child(text)
        .children(filter.map(|(filter, left)| on_the_line(filter, left, palette)))
}

fn under_the_line(under: Under, tight: bool, scrolled: Pixels, palette: &Palette) -> Option<Div> {
    let shown = edge_shown(scrolled);
    (shown > 0.).then(|| {
        v_flex()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .opacity(shown)
            .child(div().h(edge_band(under, tight)).bg(palette.window))
            .child(div().h(EDGE_FADE).bg(linear_gradient(
                180.,
                linear_color_stop(palette.window, 0.),
                linear_color_stop(palette.window.opacity(0.), 1.),
            )))
    })
}

fn on_the_line(filter: &Filters, left: Option<Pixels>, palette: &Palette) -> Div {
    div()
        .absolute()
        .top(-filter_lift())
        .map(|this| match left {
            Some(left) => this.left(left),
            None => this.right_0(),
        })
        .child(filter_segments(filter, palette))
}

pub fn release(holder: Option<&Holder>) {
    if let Some(Err(error)) = holder.map(Holder::release) {
        eprintln!("The note telling a second start where to reach this one stays behind: {error}");
    }
}
