use std::error::Error;
use std::path::PathBuf;

use browser_launcher_core::launch::{FolderOpener as _, Host};
use browser_launcher_core::layout::{Edit, FolderIcon, FolderId};
use browser_launcher_core::session::Step;
use browser_launcher_core::settings::{BrowserId, SettingsEdit, Theme};
use browser_launcher_platform::opener;
use gpui_kit::{Context, PathPromptOptions, Point, Window};

use super::{Page, Picker};
use crate::folders::{filed_count, folder_refusal, icon_index, stepped_icon, undo_line};
use crate::folders_view::{Chooser, IconFor, Offer};
use crate::notice::{chooser_line, edit_line, unopened_line};
use crate::preferences::{browser_refusal, browser_to_add};
use crate::settings_view::{Group, PathField};
use crate::theme;

type Answer<E> = Result<gpui_kit::Result<Option<Vec<PathBuf>>>, E>;

impl Picker {
    fn leave_views(&mut self, cx: &mut Context<Self>) {
        self.chooser = None;
        self.folders.renaming = None;
        self.folders.refusal = None;
        self.folders.rename_refusal = None;
        self.folders.undo = None;
        self.settings.adding = false;
        self.settings.refusal = None;
        self.menu = None;
        self.hide_tip(cx);
    }

    fn clear_browser_fields(&self, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.settings.program, &self.settings.data_folder] {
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

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Settings, window, cx);
    }

    pub(super) fn open_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Folders, window, cx);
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
        cx.notify();
    }

    pub(super) fn page_back(&mut self, cx: &mut Context<Self>) {
        self.leave_views(cx);
        self.page = Page::Grid;
    }

    pub(super) fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chooser.take().is_some() {
            cx.notify();
        } else if self.folders.renaming.is_some() {
            self.stop_renaming(window, cx);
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
                self.folders.undo = None;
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
            state.set_value(name, window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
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
            Ok(()) => {
                self.folders.undo = None;
                self.stop_renaming(window, cx);
            }
            Err(error) => self.folders.rename_refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn stop_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folders.renaming = None;
        self.folders.rename_refusal = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn delete_folder(&mut self, folder: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let layout = self.session.layout();
        let Some(name) = layout.folder(folder).map(|folder| folder.name.clone()) else {
            return;
        };
        let count = filed_count(layout, folder);
        match self.session.delete_folder(folder) {
            Ok(deleted) => {
                self.folders.refusal = None;
                self.folders.undo = Some(Offer {
                    line: undo_line(&name, count),
                    folder: deleted,
                });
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
                self.focus.focus(window, cx);
            }
            Err(error) => self.folders.refusal = Some(folder_refusal(&error)),
        }
        cx.notify();
    }

    pub fn undo_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.folders.undo.take() else {
            return;
        };
        self.folders.refusal = self
            .session
            .edit_layout(&Edit::RestoreFolder(offer.folder))
            .err()
            .map(|error| folder_refusal(&error));
        self.focus.focus(window, cx);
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
                    Ok(()) => {
                        self.folders.undo = None;
                        self.folders.refusal = None;
                    }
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

    pub fn choose_theme(&mut self, chosen: Theme, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit_settings(&SettingsEdit::ChooseTheme(chosen), Group::General, cx) {
            theme::apply(chosen, super::typeface(&self.setbacks), window, cx);
        }
    }

    pub fn start_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(Page::Settings, window, cx);
        self.settings.adding = true;
        self.settings.refusal = None;
        self.settings
            .program
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub fn cancel_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.adding = false;
        self.settings.refusal = None;
        self.clear_browser_fields(window, cx);
        self.focus.focus(window, cx);
        cx.notify();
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
                self.forget_images();
                self.cancel_adding(window, cx);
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
        if self.edit_settings(&SettingsEdit::RemoveBrowser(browser), Group::Browsers, cx) {
            self.forget_images();
            self.focus.focus(window, cx);
        }
    }

    pub fn remove_rule(&mut self, host: Host, window: &mut Window, cx: &mut Context<Self>) {
        let refused = self.session.edit_layout(&Edit::RemoveRule(host)).err();
        self.settings.refusal = refused
            .as_ref()
            .map(|error| (Group::Sites, edit_line(error)));
        if refused.is_none() {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    pub fn open_data_folder(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.session.launcher_dir() else {
            return;
        };
        self.settings.refusal = opener()
            .open_folder(folder)
            .err()
            .map(|error| (Group::Data, unopened_line(&error)));
        cx.notify();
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
