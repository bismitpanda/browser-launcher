use std::error::Error;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use browser_launcher_core::launch::{FolderOpener, Host};
use browser_launcher_core::layout::{
    DeletedFolder, DroppedName, Edit, FolderIcon, FolderId, LONGEST_FOLDER_NAME, RemovedRule,
};
use browser_launcher_core::limits::first_characters;
use browser_launcher_core::session::{Adding, Checked, SessionError, Step};
use browser_launcher_core::settings::{
    BrowserId, RemovedBrowser, SettingsEdit, SettingsError, SortBy, Spacing, Theme, WorkMark,
};
use browser_launcher_core::store::EditError;
use browser_launcher_platform::opener;
use gpui_kit::{Context, PathPromptOptions, Point, SvgRenderer, Task, Window, point};

use super::{BACK, Page, Picker};
use crate::controls::Shown;
use crate::first_run::ADD_BY_HAND;
use crate::focus::{Span, after_removal, revealing};
use crate::folders::{filed_count, folder_refusal, icon_index, stepped_icon};
use crate::folders_view::{Chooser, IconFor, NEW_FOLDER_ICON, delete_button, rename_button};
use crate::images::decodes;
use crate::notice::{
    Undone, added_browser, chooser_line, dead_rule, deleted_folder, not_undone, removed_browser,
    removed_rule, unopened_line,
};
use crate::preferences::{browser_refusal, browser_to_add, edit_refusal};
use crate::settings_view::{
    ADD_BROWSER, CHOOSE_ICON, Group, OPEN_DATA_FOLDER, PathField, browser_trash, name_trash,
    rule_trash,
};
use crate::text::clipped;
use crate::toast::{self, TRY_AGAIN, Toast, Tone, UNDO};
use crate::{palette, theme};

#[derive(Debug, Clone)]
pub enum Restore {
    Folder(DeletedFolder),
    Rule(RemovedRule),
    Browser(RemovedBrowser),
    Added(BrowserId, String),
    Name(DroppedName),
}

fn undrawable(icon: Option<&Path>, svg: &SvgRenderer) -> Option<SessionError> {
    let path = icon?;
    (!decodes(path, svg)).then(|| {
        SessionError::Edit(EditError::Settings(SettingsError::NotAnImage {
            path: path.to_path_buf(),
        }))
    })
}

fn undoing(restore: &Restore) -> String {
    match restore {
        Restore::Folder(deleted) => {
            format!("bring back the folder “{}”", clipped(deleted.name(), 40))
        }
        Restore::Rule(removed) => format!(
            "bring back the rule for {}",
            clipped(&removed.rule().host.unicode(), 40)
        ),
        Restore::Browser(removed) => format!("bring back {}", clipped(&removed.browser().name, 40)),
        Restore::Added(_, name) => format!("remove {} again", clipped(name, 40)),
        Restore::Name(dropped) => {
            format!(
                "bring back the name “{}”",
                clipped(&dropped.local().name, 40)
            )
        }
    }
}

type Answer<E> = Result<gpui_kit::Result<Option<Vec<PathBuf>>>, E>;

impl Picker {
    fn leave_views(&mut self, cx: &mut Context<Self>) {
        self.renaming = None;
        self.chooser = None;
        self.folders.renaming = None;
        self.folders.refusal = None;
        self.folders.rename_refusal = None;
        self.settings.adding = false;
        self.settings.checking = None;
        self.settings.icon_menu = None;
        self.settings.refusal = None;
        self.menu = None;
        self.hide_tip(cx);
    }

    fn clear_browser_fields(&self, window: &mut Window, cx: &mut Context<Self>) {
        for field in [
            &self.settings.program,
            &self.settings.data_folder,
            &self.settings.icon,
        ] {
            field.update(cx, |state, cx| state.set_value("", window, cx));
        }
    }

    fn enter(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page != page {
            self.leave_views(cx);
            self.clear_browser_fields(window, cx);
            self.view_scroll.set_offset(Point::default());
            self.page = page;
        }
        cx.notify();
    }

    pub(super) fn reveal(&mut self, window: &Window, cx: &mut Context<Self>) {
        let shown = cx.try_global::<Shown>().and_then(|shown| shown.0);
        cx.set_global(Shown(None));
        let focused = window.focused(cx);
        if focused == self.revealed {
            return;
        }
        self.revealed = focused;
        let Some(control) = shown else {
            return;
        };
        let viewport = self.view_scroll.bounds();
        let offset = self.view_scroll.offset();
        let span = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>| Span {
            top: bounds.top(),
            bottom: bounds.bottom(),
        };
        if let Some(y) = revealing(
            span(control),
            span(viewport),
            offset.y,
            -self.view_scroll.max_offset().y,
        ) {
            self.view_scroll.set_offset(point(offset.x, y));
            cx.notify();
        }
    }

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Settings, window, cx);
        self.claim_by_keyboard(BACK, window);
    }

    pub(super) fn open_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Folders, window, cx);
        self.claim_by_keyboard(BACK, window);
    }

    fn claim_by_keyboard(&mut self, control: &str, window: &Window) {
        if window.last_input_was_keyboard() {
            self.claim = Some(control.to_owned());
        }
    }

    pub(super) fn open_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Folders, window, cx);
        self.folders
            .name
            .update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn show_grid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_views(cx);
        self.clear_browser_fields(window, cx);
        self.page = Page::Grid;
        if self.session.browsers().is_empty() {
            self.claim_by_keyboard(ADD_BY_HAND, window);
        }
        cx.notify();
    }

    pub(super) fn page_back(&mut self, cx: &mut Context<Self>) {
        self.leave_views(cx);
        self.page = Page::Grid;
    }

    pub(super) fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.is_some() {
            self.stop_naming(window, cx);
        } else if self.settings.icon_menu.take().is_some() || self.chooser.take().is_some() {
            cx.notify();
        } else if self.folders.renaming.is_some() {
            self.stop_renaming(cx);
        } else if self.settings.adding {
            self.cancel_adding(window, cx);
        }
    }

    pub fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.folders.name.read(cx).value().to_string();
        match self.session.edit_layout(&Edit::CreateFolder {
            name,
            icon: self.folders.new_icon,
        }) {
            Ok(()) => {
                self.folders.refusal = None;
                self.folders.new_icon = FolderIcon::default();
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
        self.chooser = None;
        self.folders.renaming = Some(folder);
        self.folders.rename_refusal = None;
        self.folders.new_name.update(cx, |state, cx| {
            state.set_value(first_characters(&name, LONGEST_FOLDER_NAME), window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        cx.notify();
    }

    pub fn save_rename(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.folders.renaming else {
            return;
        };
        let name = self.folders.new_name.read(cx).value().to_string();
        match self
            .session
            .edit_layout(&Edit::RenameFolder { folder, name })
        {
            Ok(()) => self.stop_renaming(cx),
            Err(error) => self.folders.rename_refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn stop_renaming(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.folders.renaming.take() {
            self.claim = Some(rename_button(folder));
        }
        self.folders.rename_refusal = None;
        cx.notify();
    }

    pub fn delete_folder(&mut self, folder: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let layout = self.session.layout();
        let Some(name) = layout.folder(folder).map(|folder| folder.name.clone()) else {
            return;
        };
        let count = filed_count(layout, folder);
        let position = layout
            .folders
            .iter()
            .position(|shelf| shelf.id == folder)
            .unwrap_or_default();
        match self.session.delete_folder(folder) {
            Ok(deleted) => {
                self.folders.refusal = None;
                if self.folders.renaming == Some(folder) {
                    self.folders.renaming = None;
                    self.folders.rename_refusal = None;
                }
                if self
                    .chooser
                    .is_some_and(|chooser| chooser.target == IconFor::Folder(folder))
                {
                    self.chooser = None;
                }
                let folders = &self.session.layout().folders;
                self.claim = Some(
                    after_removal(position, folders.len())
                        .and_then(|next| folders.get(next))
                        .map_or_else(|| NEW_FOLDER_ICON.to_owned(), |next| delete_button(next.id)),
                );
                Self::offer(
                    Tone::Deleted,
                    deleted_folder(&name, count),
                    Some(Restore::Folder(deleted)),
                    window,
                    cx,
                );
            }
            Err(error) => self.folders.refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub(super) fn offer(
        tone: Tone,
        message: String,
        restore: Option<Restore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let label = if tone == Tone::Failed {
            TRY_AGAIN
        } else {
            UNDO
        };
        let picker = cx.weak_entity();
        let action = restore.map(|restore| {
            let run: toast::Run = Rc::new(move |window, cx| {
                let restore = restore.clone();
                picker
                    .update(cx, |picker, cx| picker.restore(restore, window, cx))
                    .ok();
            });
            (label, run)
        });
        toast::show(
            Toast {
                tone,
                message,
                action,
            },
            &palette::current(cx),
            window,
            cx,
        );
    }

    pub fn restore(&mut self, restore: Restore, window: &mut Window, cx: &mut Context<Self>) {
        let folders_before: Vec<FolderId> = self
            .session
            .layout()
            .folders
            .iter()
            .map(|folder| folder.id)
            .collect();
        let done: Result<(), SessionError> = match &restore {
            Restore::Folder(deleted) => self
                .session
                .edit_layout(&Edit::RestoreFolder(deleted.clone())),
            Restore::Rule(removed) => self
                .session
                .edit_layout(&Edit::RestoreRule(removed.clone())),
            Restore::Browser(removed) => self
                .session
                .edit_settings(&SettingsEdit::RestoreBrowser(removed.clone())),
            Restore::Added(browser, _) => self.session.remove_browser(*browser).map(drop),
            Restore::Name(dropped) => self
                .session
                .edit_layout(&Edit::RestoreName(dropped.clone())),
        };
        match done {
            Ok(()) => {
                self.browsers_changed(cx);
                self.claim = match &restore {
                    Restore::Folder(_) => Some(
                        self.session
                            .layout()
                            .folders
                            .iter()
                            .find(|folder| !folders_before.contains(&folder.id))
                            .map_or_else(
                                || NEW_FOLDER_ICON.to_owned(),
                                |restored| delete_button(restored.id),
                            ),
                    ),
                    Restore::Rule(removed) => self
                        .session
                        .layout()
                        .rules
                        .iter()
                        .position(|rule| rule == removed.rule())
                        .map(rule_trash),
                    Restore::Browser(removed) => self
                        .session
                        .settings()
                        .added
                        .iter()
                        .find(|added| added.data_dir == removed.browser().data_dir)
                        .map(|added| browser_trash(added.id)),
                    Restore::Added(..) => Some(ADD_BROWSER.to_owned()),
                    Restore::Name(dropped) => self
                        .session
                        .layout()
                        .names
                        .iter()
                        .position(|named| named.profile == dropped.local().profile)
                        .map(name_trash),
                };
            }
            Err(error) => {
                let Undone { text, retry } = not_undone(&error, &undoing(&restore));
                Self::offer(Tone::Failed, text, retry.then_some(restore), window, cx);
            }
        }
        cx.notify();
    }

    pub fn toggle_chooser(&mut self, target: IconFor, cx: &mut Context<Self>) {
        if self.chooser.is_some_and(|chooser| chooser.target == target) {
            self.chooser = None;
        } else {
            let current = match target {
                IconFor::Folder(folder) => self
                    .session
                    .layout()
                    .folder(folder)
                    .map_or_default(|folder| folder.icon),
                IconFor::New => self.folders.new_icon,
            };
            self.chooser = Some(Chooser {
                target,
                cursor: icon_index(current),
            });
        }
        self.hide_tip(cx);
        cx.notify();
    }

    pub fn close_chooser(&mut self, cx: &mut Context<Self>) {
        self.chooser = None;
        cx.notify();
    }

    pub(super) fn step_icon(&mut self, step: Step, cx: &mut Context<Self>) {
        if let Some(chooser) = self.chooser.as_mut() {
            chooser.cursor = stepped_icon(chooser.cursor, step);
            cx.notify();
        }
    }

    pub(super) fn choose_at_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(icon) = self
            .chooser
            .and_then(|chooser| FolderIcon::ALL.get(chooser.cursor).copied())
        {
            self.choose_icon(icon, cx);
        }
    }

    pub fn choose_icon(&mut self, icon: FolderIcon, cx: &mut Context<Self>) {
        let Some(chooser) = self.chooser.take() else {
            return;
        };
        match chooser.target {
            IconFor::Folder(folder) => {
                match self
                    .session
                    .edit_layout(&Edit::SetFolderIcon { folder, icon })
                {
                    Ok(()) => self.folders.refusal = None,
                    Err(error) => self.folders.refusal = Some(folder_refusal(&error)),
                }
            }
            IconFor::New => self.folders.new_icon = icon,
        }
        cx.notify();
    }

    pub fn set_close_after_launch(&mut self, close: bool, cx: &mut Context<Self>) {
        self.edit_settings(
            &SettingsEdit::SetCloseAfterLaunch(close),
            Group::General,
            cx,
        );
    }

    pub fn choose_spacing(&mut self, spacing: Spacing, cx: &mut Context<Self>) {
        self.edit_settings(&SettingsEdit::ChooseSpacing(spacing), Group::Grid, cx);
    }

    pub fn choose_sort_by(&mut self, order: SortBy, cx: &mut Context<Self>) {
        self.edit_settings(&SettingsEdit::ChooseSortBy(order), Group::Grid, cx);
    }

    pub fn choose_work_mark(&mut self, mark: WorkMark, cx: &mut Context<Self>) {
        self.edit_settings(&SettingsEdit::ChooseWorkMark(mark), Group::Marks, cx);
    }

    pub fn choose_theme(&mut self, chosen: Theme, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit_settings(&SettingsEdit::ChooseTheme(chosen), Group::General, cx) {
            theme::apply(chosen, super::typeface(&self.setbacks), window, cx);
        }
    }

    pub fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Settings, window, cx);
        self.settings.adding = true;
        self.settings.refusal = None;
        self.settings.icon_menu = None;
        self.settings
            .program
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub fn cancel_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.adding = false;
        self.settings.checking = None;
        self.settings.refusal = None;
        self.clear_browser_fields(window, cx);
        self.claim = Some(ADD_BROWSER.to_owned());
        cx.notify();
    }

    pub fn add_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.checking.is_some() {
            return;
        }
        let program = self.settings.program.read(cx).value().to_string();
        let data_folder = self.settings.data_folder.read(cx).value().to_string();
        let icon = self.settings.icon.read(cx).value().to_string();
        let adding = match browser_to_add(&program, &data_folder, &icon) {
            Ok(adding) => adding,
            Err(line) => {
                self.settings.refusal = Some((Group::Browsers, line.into()));
                cx.notify();
                return;
            }
        };
        let check =
            self.session
                .check_added(&adding.executable, &adding.data_dir, adding.icon.as_deref());
        let svg = cx.svg_renderer();
        let checking = cx.background_executor().spawn(async move {
            undrawable(adding.icon.as_deref(), &svg).map_or_else(|| Ok(check.run()), Err)
        });
        self.await_check(checking, window, cx);
    }

    fn await_check(
        &mut self,
        checking: Task<Result<Checked, SessionError>>,
        window: &Window,
        cx: &Context<Self>,
    ) {
        self.settings.checking = Some(cx.spawn_in(window, async move |picker, cx| {
            let checked = checking.await;
            picker
                .update_in(cx, |picker, window, cx| picker.checked(checked, window, cx))
                .ok();
        }));
    }

    fn checked(
        &mut self,
        checked: Result<Checked, SessionError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(checking) = self.settings.checking.take() {
            checking.detach();
        }
        match checked.and_then(|checked| self.session.add_checked(checked)) {
            Ok(Adding::Added) => {
                self.browsers_changed(cx);
                self.cancel_adding(window, cx);
                if let Some(added) = self.session.settings().added.last() {
                    let (id, name) = (added.id, added.name.clone());
                    Self::offer(
                        Tone::Added,
                        added_browser(&name),
                        Some(Restore::Added(id, name.clone())),
                        window,
                        cx,
                    );
                }
            }
            Ok(Adding::Again(check)) => {
                let checking = cx
                    .background_executor()
                    .spawn(async move { Ok(check.run()) });
                self.await_check(checking, window, cx);
            }
            Err(error) => {
                self.settings.refusal = Some((Group::Browsers, browser_refusal(&error)));
            }
        }
        cx.notify();
    }

    pub fn remove_browser(
        &mut self,
        browser: BrowserId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = self
            .session
            .settings()
            .added
            .iter()
            .position(|added| added.id == browser)
            .unwrap_or_default();
        match self.session.remove_browser(browser) {
            Ok(removed) => {
                self.settings.refusal = None;
                self.settings.icon_menu = None;
                self.browsers_changed(cx);
                let added = &self.session.settings().added;
                self.claim = Some(
                    after_removal(position, added.len())
                        .and_then(|next| added.get(next))
                        .map_or_else(|| ADD_BROWSER.to_owned(), |next| browser_trash(next.id)),
                );
                let message = removed_browser(&removed.browser().name);
                Self::offer(
                    Tone::Deleted,
                    message,
                    Some(Restore::Browser(removed)),
                    window,
                    cx,
                );
            }
            Err(error) => {
                self.settings.refusal = Some((Group::Browsers, edit_refusal(&error)));
            }
        }
        cx.notify();
    }

    pub fn remove_rule(&mut self, host: &Host, window: &mut Window, cx: &mut Context<Self>) {
        let rules = &self.session.layout().rules;
        let position = rules
            .iter()
            .position(|rule| rule.host == *host)
            .unwrap_or_default();
        let profile = rules
            .iter()
            .find(|rule| rule.host == *host)
            .and_then(|rule| {
                self.session
                    .profiles()
                    .iter()
                    .find(|profile| profile.id == rule.profile)
            })
            .map(|profile| profile.shown_name().to_owned());
        match self.session.remove_rule(host) {
            Ok(removed) => {
                self.settings.refusal = None;
                self.claim = after_removal(position, self.session.layout().rules.len())
                    .map(rule_trash)
                    .or_else(|| {
                        self.session
                            .launcher_dir()
                            .map(|_| OPEN_DATA_FOLDER.to_owned())
                    });
                match profile {
                    Some(profile) => {
                        let message = removed_rule(&host.unicode(), &profile);
                        let undo = Some(Restore::Rule(removed));
                        Self::offer(Tone::Deleted, message, undo, window, cx);
                    }
                    None => {
                        Self::offer(Tone::Deleted, dead_rule(&host.unicode()), None, window, cx);
                    }
                }
            }
            Err(error) => self.settings.refusal = Some((Group::Sites, edit_refusal(&error))),
        }
        cx.notify();
    }

    pub fn set_browser_icon(
        &mut self,
        browser: BrowserId,
        icon: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.settings.icon_menu = None;
        let refused = match undrawable(icon.as_deref(), &cx.svg_renderer()) {
            Some(refused) => Some(refused),
            None => self
                .session
                .edit_settings(&SettingsEdit::SetBrowserIcon { browser, icon })
                .err(),
        };
        self.settings.refusal = refused
            .as_ref()
            .map(|error| (Group::Browsers, browser_refusal(error)));
        self.browsers_changed(cx);
        cx.notify();
    }

    pub fn close_icon_menu(&mut self, cx: &mut Context<Self>) {
        self.settings.icon_menu = None;
        cx.notify();
    }

    pub fn clear_icon_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .icon
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub fn toggle_icon_menu(&mut self, browser: BrowserId, keyboard: bool, cx: &mut Context<Self>) {
        self.settings.icon_menu = if self.settings.icon_menu == Some(browser) {
            None
        } else {
            if keyboard {
                self.claim = Some(CHOOSE_ICON.to_owned());
            }
            Some(browser)
        };
        self.hide_tip(cx);
        cx.notify();
    }

    pub fn choose_browser_icon(browser: BrowserId, window: &Window, cx: &Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |picker, cx| {
            let answer = answer.await;
            picker
                .update(cx, |picker, cx| match answer {
                    Ok(Ok(chosen)) => {
                        if let Some(path) = chosen.into_iter().flatten().next() {
                            picker.set_browser_icon(browser, Some(path), cx);
                        }
                    }
                    Ok(Err(error)) => {
                        picker.settings.refusal =
                            Some((Group::Browsers, chooser_line(error.as_ref()).into()));
                        cx.notify();
                    }
                    Err(error) => {
                        picker.settings.refusal =
                            Some((Group::Browsers, chooser_line(&error).into()));
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }

    pub fn open_data_folder(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.session.launcher_dir() else {
            return;
        };
        self.settings.refusal = opener()
            .open_folder(folder)
            .err()
            .map(|error| (Group::Data, unopened_line(&error).into()));
        cx.notify();
    }

    pub fn choose_path(field: PathField, window: &Window, cx: &Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: field != PathField::DataFolder,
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
                self.settings.refusal =
                    Some((Group::Browsers, chooser_line(error.as_ref()).into()));
            }
            Err(error) => {
                self.settings.refusal = Some((Group::Browsers, chooser_line(&error).into()));
            }
        }
        cx.notify();
    }

    fn edit_settings(&mut self, edit: &SettingsEdit, group: Group, cx: &mut Context<Self>) -> bool {
        let refused = self.session.edit_settings(edit).err();
        self.settings.refusal = refused.as_ref().map(|error| (group, edit_refusal(error)));
        cx.notify();
        refused.is_none()
    }
}
