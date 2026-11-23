use std::cell::Cell;
use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;
use std::{iter, mem};

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::instance::{ClaimError, Holder, Request, Requests};
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::layout::{Edit, FolderIcon, FolderId, Layout};
use browser_launcher_core::session::{Filter, Session, Shown, View, default_selection, view};
use browser_launcher_core::settings::{BrowserId, SettingsEdit, Theme};
use browser_launcher_core::window::{Activations, Frame, SETTLING, Settle, settle};
use browser_launcher_platform::{SystemBrowsers, SystemDirectories, SystemStarter};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, Hsla, Image, ImageFormat,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Point, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, div,
};

use crate::action::{CardAction, Choice, menu};
use crate::card::{Choose, Portrait, Standing, card};
use crate::empty::{Remedy, empty_state};
use crate::face::{Face, face};
use crate::filter_row::{entries, surviving};
use crate::folders::folder_refusal;
use crate::folders_view::{FolderForm, folders_dialog};
use crate::link::{
    Arrival, Closing, banner_line, closes_after_start, closing, handed_refusal_line,
};
use crate::notice::{
    chooser_line, edit_line, explained, start_line, store_line, unclaimed_line, unrecorded_line,
};
use crate::placement::{frame, framing};
use crate::preferences::{browser_refusal, browser_to_add};
use crate::settings_view::{Facts, Group, PathField, SettingsForm, settings_dialog};
use crate::theme;
use crate::toolbar::{Actions, filter_row, search_field, top_row};

pub type SystemSession = Session<SystemDirectories, SystemBrowsers, SystemStarter>;

type Answer<E> = Result<gpui_kit::Result<Option<Vec<PathBuf>>>, E>;

const QUICK_ROW_TITLE: &str = "Pinned and recent";

const DISMISS_LINK: &str = "Dismiss the link";

pub struct Picker {
    session: SystemSession,
    images: HashMap<ProfileId, Arc<Image>>,
    message: Option<String>,
    link: Option<Link>,
    holder: Rc<Option<Holder>>,
    requests: Arc<Requests>,
    search: Entity<InputState>,
    query: String,
    filter: Filter,
    scroll: ScrollHandle,
    drawn: Option<Criteria>,
    folders: FolderForm,
    settings: SettingsForm,
    unclaimed: Option<ClaimError>,
    seen: Frame,
    pending: Option<SettingsEdit>,
    settling: Option<Task<()>>,
    activations: Activations,
    _subscriptions: [Subscription; 7],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Criteria {
    query: String,
    filter: Filter,
}

struct Chosen {
    id: ProfileId,
    name: String,
    browser: String,
}

impl Picker {
    pub fn new(
        session: SystemSession,
        unclaimed: Option<ClaimError>,
        arrival: Arrival,
        holder: Rc<Option<Holder>>,
        requests: Arc<Requests>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, Self::may_close).unwrap_or(true)
        });
        let (link, message) = match arrival {
            Arrival::Nothing => (None, None),
            Arrival::Pending(link) => (Some(link), None),
            Arrival::Refused(line) => (None, Some(line)),
        };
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
                    InputEvent::PressEnter { .. } => picker.start_selected(window, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            );
        let folders = FolderForm::new(window, cx);
        let adding = cx.subscribe_in(&folders.name, window, |picker, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                picker.add_folder(window, cx);
            }
        });
        let renaming =
            cx.subscribe_in(&folders.new_name, window, |picker, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    picker.save_rename(window, cx);
                }
            });
        let moved = cx.observe_window_bounds(window, |picker, window, cx| picker.moved(window, cx));
        let activated = cx.observe_window_activation(window, |picker, window, cx| {
            if picker.activations.refreshes(window.is_window_active()) {
                picker.refresh(cx);
            }
        });
        let closed = cx.on_release(|picker, _| {
            picker.record_pending();
        });
        Self {
            session,
            images: HashMap::new(),
            message,
            link,
            holder,
            requests,
            search,
            query: String::new(),
            filter: Filter::Every,
            scroll: ScrollHandle::new(),
            drawn: None,
            folders,
            settings: SettingsForm::new(window, cx),
            unclaimed,
            seen: frame(window),
            pending: None,
            settling: None,
            activations: Activations::opened(window.is_window_active()),
            _subscriptions: [
                appearance, searching, adding, renaming, moved, activated, closed,
            ],
        }
    }

    fn choose(
        &mut self,
        chosen: &Chosen,
        action: CardAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action.choice(&chosen.id, self.link.as_ref()) {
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
        match self
            .session
            .launch(&chosen.id, request, SystemTime::now(), false)
        {
            Ok(launched) => {
                self.message = launched.unrecorded.as_ref().map(unrecorded_line);
                self.link = None;
                if closes_after_start(request, self.session.settings().close_after_launch)
                    && self.may_close(cx)
                {
                    window.remove_window();
                }
            }
            Err(error) => {
                self.message = Some(start_line(&chosen.name, &chosen.browser, &error));
            }
        }
        cx.notify();
    }

    fn start_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = shown(&self.session, &self.query, &mut self.filter);
        if let Some(chosen) =
            default_selection(&shown, self.session.layout(), self.link.as_ref()).map(Chosen::from)
        {
            self.choose(&chosen, CardAction::Open, window, cx);
        }
    }

    pub fn answer(&mut self, request: Request, cx: &mut Context<Self>) {
        match request {
            Request::Show => {}
            Request::Open(link) => self.link = Some(link),
            Request::Refused(refusal) => {
                self.message = Some(handed_refusal_line(refusal).to_owned());
            }
        }
        cx.notify();
    }

    fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let holder = Rc::clone(&self.holder);
        let holder = holder.as_ref().as_ref();
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        match closing(iter::from_fn(|| self.requests.take()).collect()) {
            Closing::Close => {
                release(holder);
                true
            }
            Closing::Stay(waiting) => {
                for request in waiting {
                    self.answer(request, cx);
                }
                if let Some(holder) = holder {
                    holder.answer_again();
                }
                false
            }
        }
    }

    fn dismiss_link(&mut self, cx: &mut Context<Self>) {
        self.link = None;
        cx.notify();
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

    fn moved(&mut self, window: &Window, cx: &Context<Self>) {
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
                            if let Some(line) = picker.record_pending() {
                                picker.message = Some(line);
                                cx.notify();
                            }
                        })
                        .ok();
                }));
            }
        }
    }

    fn record_pending(&mut self) -> Option<String> {
        let edit = self.pending.take()?;
        if self.session.store_failure().is_some() {
            return None;
        }
        self.session
            .edit_settings(&edit)
            .err()
            .map(|error| edit_line(&error))
    }

    fn select(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    fn remedy(&mut self, remedy: Remedy, window: &mut Window, cx: &mut Context<Self>) {
        match remedy {
            Remedy::OpenSettings => self.open_settings(window, cx),
            Remedy::ClearSearch => {
                self.search
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.query.clear();
            }
            Remedy::ShowEvery => self.filter = Filter::Every,
        }
        cx.notify();
    }

    fn open_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folders.renaming = None;
        self.folders.refusal = None;
        self.folders.rename_refusal = None;
        let picker = cx.weak_entity();
        let unfocused = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            let Some(picker) = picker.upgrade() else {
                return dialog;
            };
            if unfocused.replace(false) {
                let name = picker.read(cx).folders.name.clone();
                name.update(cx, |state, cx| state.focus(window, cx));
            }
            let cancelling = picker.downgrade();
            let dialog = staying_open(dialog).on_cancel(move |_, window, cx| {
                cancelling
                    .update(cx, |picker, cx| picker.cancel_or_close(window, cx))
                    .unwrap_or(true)
            });
            let Self {
                session, folders, ..
            } = picker.read(cx);
            folders_dialog(dialog, session.layout(), folders, &picker, window, cx)
        });
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.refusal = None;
        let picker = cx.weak_entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            let Some(picker) = picker.upgrade() else {
                return dialog;
            };
            let Self {
                session, settings, ..
            } = picker.read(cx);
            let facts = Facts {
                settings: session.settings(),
                launcher_dir: session.launcher_dir(),
                store_failure: session.store_failure().map(AsRef::as_ref),
            };
            settings_dialog(staying_open(dialog), &facts, settings, &picker, window, cx)
        });
    }

    pub fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.folders.name.read(cx).value().to_string();
        match self.session.edit_layout(&Edit::CreateFolder {
            name,
            icon: FolderIcon::default(),
        }) {
            Ok(()) => {
                self.folders.refusal = None;
                self.folders
                    .name
                    .update(cx, |state, cx| state.set_value("", window, cx));
            }
            Err(error) => self.folders.refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn start_renaming(
        &mut self,
        folder: FolderId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .session
            .layout()
            .folder(folder)
            .map(|folder| folder.name.clone())
        else {
            return;
        };
        self.folders.renaming = Some(folder);
        self.folders.rename_refusal = None;
        self.folders.new_name.update(cx, |state, cx| {
            state.set_value(name, window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub fn save_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.folders.renaming else {
            return;
        };
        let name = self.folders.new_name.read(cx).value().to_string();
        match self
            .session
            .edit_layout(&Edit::RenameFolder { folder, name })
        {
            Ok(()) => self.stop_renaming(window, cx),
            Err(error) => self.folders.rename_refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn stop_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folders.renaming = None;
        self.folders.rename_refusal = None;
        self.folders
            .name
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn cancel_or_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.folders.renaming.is_none() {
            return true;
        }
        self.stop_renaming(window, cx);
        false
    }

    pub fn delete_folder(&mut self, folder: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        match self.session.edit_layout(&Edit::DeleteFolder(folder)) {
            Ok(()) => {
                self.folders.refusal = None;
                if self.folders.renaming == Some(folder) {
                    self.stop_renaming(window, cx);
                }
            }
            Err(error) => self.folders.refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn set_close_after_launch(&mut self, close: bool, cx: &mut Context<Self>) {
        self.edit_settings(
            &SettingsEdit::SetCloseAfterLaunch(close),
            Group::Behaviour,
            cx,
        );
    }

    pub fn choose_theme(&mut self, chosen: Theme, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit_settings(&SettingsEdit::ChooseTheme(chosen), Group::Appearance, cx) {
            theme::apply(chosen, window, cx);
        }
    }

    pub fn add_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let program = self.settings.program.read(cx).value().to_string();
        let data_folder = self.settings.data_folder.read(cx).value().to_string();
        let edit = match browser_to_add(&program, &data_folder) {
            Ok(edit) => edit,
            Err(line) => {
                self.settings.refusal = Some((Group::Browsers, line.to_owned()));
                cx.notify();
                return;
            }
        };
        match self.session.edit_settings(&edit) {
            Ok(()) => {
                self.settings.refusal = None;
                self.images.clear();
                for field in [&self.settings.program, &self.settings.data_folder] {
                    field.update(cx, |state, cx| state.set_value("", window, cx));
                }
            }
            Err(error) => {
                self.settings.refusal = Some((Group::Browsers, browser_refusal(&error)));
            }
        }
        cx.notify();
    }

    pub fn remove_browser(&mut self, browser: BrowserId, cx: &mut Context<Self>) {
        if self.edit_settings(&SettingsEdit::RemoveBrowser(browser), Group::Browsers, cx) {
            self.images.clear();
        }
    }

    pub fn choose_path(field: PathField, window: &Window, cx: &Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: field == PathField::Program,
            directories: field == PathField::DataFolder,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |picker, cx| {
            let answer = answer.await;
            picker
                .update_in(cx, |picker, window, cx| {
                    picker.take_path(field, answer, window, cx);
                })
                .ok();
        })
        .detach();
    }

    fn take_path<E: Error + 'static>(
        &mut self,
        field: PathField,
        answer: Answer<E>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(Ok(chosen)) => {
                if let Some(path) = chosen.into_iter().flatten().next() {
                    self.settings.field(field).update(cx, |state, cx| {
                        state.set_value(path.to_string_lossy().into_owned(), window, cx);
                    });
                }
            }
            Ok(Err(error)) => {
                self.settings.refusal = Some((Group::Browsers, chooser_line(error.as_ref())));
            }
            Err(error) => self.settings.refusal = Some((Group::Browsers, chooser_line(&error))),
        }
        cx.notify();
    }

    fn edit_settings(&mut self, edit: &SettingsEdit, group: Group, cx: &mut Context<Self>) -> bool {
        let refused = self.session.edit_settings(edit).err();
        self.settings.refusal = refused.as_ref().map(|error| (group, edit_line(error)));
        cx.notify();
        refused.is_none()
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
        let actions = Actions {
            refresh: cx.listener(|picker, _: &ClickEvent, _, cx| picker.refresh(cx)),
            folders: cx.listener(|picker, _: &ClickEvent, window, cx| {
                picker.open_folders(window, cx);
            }),
            settings: cx.listener(|picker, _: &ClickEvent, window, cx| {
                picker.open_settings(window, cx);
            }),
        };
        let select = cx.listener(|picker, filter: &Filter, _, cx| picker.select(*filter, cx));
        let dismiss = cx.listener(|picker, _: &ClickEvent, _, cx| picker.dismiss_link(cx));
        let Self {
            session,
            images,
            message,
            link,
            search,
            query,
            filter,
            scroll,
            drawn,
            unclaimed,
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
            },
        );
        let (quick, rest) = match &shown {
            View::Zones { quick, rest } => (quick.clone(), rest.clone()),
            View::Matches(_) => (Vec::new(), shown.profiles()),
        };
        let pinned = cards("pinned", &quick, layout, images, cx);
        let grid = cards("grid", &rest, layout, images, cx);
        let empty = empty_state(
            session.browsers(),
            session.profiles(),
            &shown,
            query,
            *filter,
            layout,
        );
        let remedy = empty.as_ref().and_then(|empty| empty.remedy).map(|remedy| {
            Button::new("remedy")
                .outline()
                .label(remedy.label())
                .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                    picker.remedy(remedy, window, cx);
                }))
        });
        let folders = entries(layout);
        let theme = cx.theme();
        let danger = theme.danger;
        let muted = theme.muted_foreground;
        let failures = session
            .store_failure()
            .map(|failure| store_line(failure))
            .into_iter()
            .chain(session.failures().iter().map(|failure| explained(failure)))
            .chain(unclaimed.as_ref().map(unclaimed_line))
            .map(|line| text_line(line, danger));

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
                    .child(top_row(search, actions))
                    .when(!folders.is_empty(), |this| {
                        this.child(filter_row(&folders, *filter, select))
                    })
                    .when_some(link.as_ref().map(banner_line), |this, line| {
                        this.child(link_banner(line, dismiss, cx))
                    })
                    .when_some(message.clone(), |this, line| {
                        this.child(text_line(line, danger))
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
                                                    div()
                                                        .text_sm()
                                                        .text_color(muted)
                                                        .child(QUICK_ROW_TITLE),
                                                )
                                                .child(row(pinned)),
                                        )
                                    })
                                    .when(!grid.is_empty(), |this| this.child(row(grid)))
                                    .when_some(empty, |this, empty| {
                                        this.child(
                                            v_flex()
                                                .pt_16()
                                                .items_center()
                                                .gap_3()
                                                .child(
                                                    div().text_color(muted).child(empty.sentence),
                                                )
                                                .children(remedy),
                                        )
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
    layout: &Layout,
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
            let folder = layout.folder_of(&profile.id);
            let pinned = layout.is_pinned(&profile.id);
            let standing = Standing {
                pinned,
                folder: folder.map(|folder| folder.name.clone()),
                menu: menu(pinned, folder.map(|folder| folder.id), &layout.folders),
            };
            card(
                (section, index).into(),
                profile,
                portrait(profile, images),
                standing,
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

// NOTE: Enter in a single-line field also confirms the dialog around it, which would close it.
fn staying_open(dialog: Dialog) -> Dialog {
    dialog.on_ok(|_, _, _| false)
}

pub fn release(holder: Option<&Holder>) {
    if let Some(Err(error)) = holder.map(Holder::release) {
        eprintln!("The note telling a second start where to reach this one stays behind: {error}");
    }
}

pub fn text_line(line: String, colour: Hsla) -> Div {
    div().text_sm().text_color(colour).child(line)
}

fn link_banner(
    line: String,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    h_flex()
        .gap_2()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .child(Icon::new(IconName::Globe))
        .child(div().flex_1().min_w_0().truncate().text_sm().child(line))
        .child(
            Button::new("dismiss-link")
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .tooltip(DISMISS_LINK)
                .accessibility_label(DISMISS_LINK)
                .on_click(dismiss),
        )
}

fn row(cards: Vec<AnyElement>) -> Div {
    h_flex().flex_wrap().items_start().gap_3().children(cards)
}
