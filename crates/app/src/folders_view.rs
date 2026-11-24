use browser_launcher_core::layout::{Folder, FolderId, Layout};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Div, Entity, Hsla, IntoElement,
    ParentElement as _, Styled as _, Window, div,
};

use crate::folders::delete_label;
use crate::picker::{Picker, text_line};

pub const TITLE: &str = "Folders";
const NEW_FOLDER: &str = "New folder";
const NO_FOLDER: &str = "There is no folder yet.";

pub struct FolderForm {
    pub name: Entity<InputState>,
    pub new_name: Entity<InputState>,
    pub renaming: Option<FolderId>,
    pub refusal: Option<String>,
    pub rename_refusal: Option<String>,
}

impl FolderForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(window, cx).placeholder(NEW_FOLDER)),
            new_name: cx.new(|cx| InputState::new(window, cx)),
            renaming: None,
            refusal: None,
            rename_refusal: None,
        }
    }
}

pub fn folders_dialog(
    dialog: Dialog,
    layout: &Layout,
    form: &FolderForm,
    picker: &Entity<Picker>,
    window: &Window,
    cx: &App,
) -> Dialog {
    let danger = cx.theme().danger;
    let muted = cx.theme().muted_foreground;
    let rows: Vec<AnyElement> = layout
        .folders
        .iter()
        .map(|folder| {
            if form.renaming == Some(folder.id) {
                renaming_row(form, danger, picker, window).into_any_element()
            } else {
                folder_row(folder, layout, picker, window).into_any_element()
            }
        })
        .collect();
    let add = window.listener_for(picker, |picker: &mut Picker, _: &ClickEvent, window, cx| {
        picker.add_folder(window, cx);
    });
    dialog.w(gpui_kit::px(480.)).title(TITLE).child(
        v_flex()
            .gap_3()
            .pb_1()
            .when(rows.is_empty(), |this| {
                this.child(div().text_sm().text_color(muted).child(NO_FOLDER))
            })
            .child(v_flex().gap_1().children(rows))
            .child(
                h_flex()
                    .gap_2()
                    .child(Input::new(&form.name).flex_1().aria_label(NEW_FOLDER))
                    .child(
                        Button::new("add-folder")
                            .primary()
                            .label("Add")
                            .on_click(add),
                    ),
            )
            .when_some(form.refusal.clone(), |this, line| {
                this.child(text_line(line, danger))
            }),
    )
}

fn folder_row(folder: &Folder, layout: &Layout, picker: &Entity<Picker>, window: &Window) -> Div {
    let id = folder.id;
    let delete_label = delete_label(layout, id);
    let rename = window.listener_for(
        picker,
        move |picker: &mut Picker, _: &ClickEvent, window, cx| {
            picker.start_renaming(id, window, cx);
        },
    );
    let delete = window.listener_for(
        picker,
        move |picker: &mut Picker, _: &ClickEvent, window, cx| {
            picker.delete_folder(id, window, cx);
        },
    );
    h_flex()
        .gap_2()
        .child(div().flex_1().truncate().child(folder.name.clone()))
        .child(
            Button::new(("rename", id.0))
                .ghost()
                .small()
                .label("Rename")
                .accessibility_label(format!("Rename {}", folder.name))
                .on_click(rename),
        )
        .child(
            Button::new(("delete", id.0))
                .ghost()
                .small()
                .accessibility_label(format!("{delete_label}: {}", folder.name))
                .label(delete_label)
                .on_click(delete),
        )
}

fn renaming_row(form: &FolderForm, danger: Hsla, picker: &Entity<Picker>, window: &Window) -> Div {
    let save = window.listener_for(picker, |picker: &mut Picker, _: &ClickEvent, window, cx| {
        picker.save_rename(window, cx);
    });
    let cancel = window.listener_for(picker, |picker: &mut Picker, _: &ClickEvent, window, cx| {
        picker.stop_renaming(window, cx);
    });
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .child(
                    Input::new(&form.new_name)
                        .flex_1()
                        .aria_label("Folder name"),
                )
                .child(
                    Button::new("save-name")
                        .primary()
                        .small()
                        .label("Save")
                        .on_click(save),
                )
                .child(
                    Button::new("cancel-name")
                        .ghost()
                        .small()
                        .label("Cancel")
                        .on_click(cancel),
                ),
        )
        .when_some(form.rename_refusal.clone(), |this, line| {
            this.child(text_line(line, danger))
        })
}
