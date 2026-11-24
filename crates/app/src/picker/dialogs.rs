use std::cell::Cell;
use std::error::Error;
use std::path::PathBuf;

use browser_launcher_core::layout::{Edit, FolderIcon, FolderId};
use browser_launcher_core::settings::{BrowserId, SettingsEdit, Theme};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::{Context, PathPromptOptions, Window};

use super::Picker;
use crate::folders::folder_refusal;
use crate::folders_view::folders_dialog;
use crate::notice::{chooser_line, edit_line};
use crate::preferences::{browser_refusal, browser_to_add};
use crate::settings_view::{Facts, Group, PathField, settings_dialog};
use crate::theme;

type Answer<E> = Result<gpui_kit::Result<Option<Vec<PathBuf>>>, E>;

impl Picker {
    pub(super) fn open_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            theme::apply(chosen, super::typeface(&self.setbacks), window, cx);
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
                self.forget_images();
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
            self.forget_images();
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

// NOTE: Enter in a single-line field also confirms the dialog around it, which would close it.
fn staying_open(dialog: Dialog) -> Dialog {
    dialog.on_ok(|_, _, _| false)
}
