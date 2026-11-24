use std::path::Path;

use browser_launcher_core::identity::PRODUCT;
use browser_launcher_core::settings::{AddedBrowser, Settings};
use browser_launcher_core::store::StoreError;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Div, Entity, FontWeight, Hsla, IntoElement,
    ParentElement as _, Pixels, Styled as _, Window, div, px,
};

use crate::notice::unchangeable_line;
use crate::picker::{Picker, text_line};
use crate::preferences::data_folder_line;
use crate::theme::{THEMES, label};

pub const TITLE: &str = "Settings";
const PROGRAM: &str = "Program";
const DATA_FOLDER: &str = "Data folder";
const CHOOSE: &str = "Choose…";
const NAME_WIDTH: Pixels = px(96.);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Behaviour,
    Appearance,
    Browsers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathField {
    Program,
    DataFolder,
}

pub struct SettingsForm {
    pub program: Entity<InputState>,
    pub data_folder: Entity<InputState>,
    pub refusal: Option<(Group, String)>,
}

pub struct Facts<'a> {
    pub settings: &'a Settings,
    pub launcher_dir: Option<&'a Path>,
    pub store_failure: Option<&'a StoreError>,
}

impl SettingsForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            program: cx.new(|cx| {
                InputState::new(window, cx).placeholder("Full path to the browser's program")
            }),
            data_folder: cx.new(|cx| {
                InputState::new(window, cx).placeholder("Folder the browser keeps its profiles in")
            }),
            refusal: None,
        }
    }

    pub const fn field(&self, field: PathField) -> &Entity<InputState> {
        match field {
            PathField::Program => &self.program,
            PathField::DataFolder => &self.data_folder,
        }
    }

    fn refusal_for(&self, group: Group) -> Option<String> {
        self.refusal
            .as_ref()
            .filter(|(refused, _)| *refused == group)
            .map(|(_, line)| line.clone())
    }
}

pub fn settings_dialog(
    dialog: Dialog,
    facts: &Facts<'_>,
    form: &SettingsForm,
    picker: &Entity<Picker>,
    window: &Window,
    cx: &App,
) -> Dialog {
    let danger = cx.theme().danger;
    let muted = cx.theme().muted_foreground;
    let close = window.listener_for(picker, |picker: &mut Picker, close: &bool, _, cx| {
        picker.set_close_after_launch(*close, cx);
    });
    let theme = window.listener_for(picker, |picker: &mut Picker, index: &usize, window, cx| {
        if let Some(theme) = THEMES.get(*index) {
            picker.choose_theme(*theme, window, cx);
        }
    });
    let chosen = THEMES
        .iter()
        .position(|theme| *theme == facts.settings.theme);
    dialog.w(px(600.)).title(TITLE).child(
        v_flex()
            .gap_5()
            .pb_1()
            .child(section(
                "Behaviour",
                v_flex().child(
                    Switch::new("close-after-launch")
                        .label("Close the window after starting a browser")
                        .checked(facts.settings.close_after_launch)
                        .on_change(close),
                ),
                form.refusal_for(Group::Behaviour),
                danger,
            ))
            .child(section(
                "Appearance",
                v_flex().child(
                    RadioGroup::horizontal("theme")
                        .children(THEMES.map(label))
                        .selected_index(chosen)
                        .on_change(theme),
                ),
                form.refusal_for(Group::Appearance),
                danger,
            ))
            .child(section(
                "Browsers",
                browsers(&facts.settings.added, form, picker, window, muted),
                form.refusal_for(Group::Browsers),
                danger,
            ))
            .child(section(
                "Files",
                v_flex()
                    .gap_1()
                    .child(fact(
                        DATA_FOLDER,
                        data_folder_line(facts.launcher_dir),
                        muted,
                    ))
                    .when_some(facts.store_failure, |this, failure| {
                        this.child(text_line(unchangeable_line(failure), danger))
                    }),
                None,
                danger,
            ))
            .child(section(
                "About",
                v_flex()
                    .gap_1()
                    .text_sm()
                    .child(format!("{PRODUCT} {}", env!("CARGO_PKG_VERSION")))
                    .child(format!(
                        "Free software under the {} licence.",
                        env!("CARGO_PKG_LICENSE")
                    ))
                    .child(
                        "A browser's files are only ever read: the launcher never changes them.",
                    ),
                None,
                danger,
            )),
    )
}

fn section(title: &'static str, body: Div, refusal: Option<String>, danger: Hsla) -> Div {
    v_flex()
        .gap_2()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(body)
        .when_some(refusal, |this, line| this.child(text_line(line, danger)))
}

fn fact(name: &'static str, value: String, muted: Hsla) -> Div {
    h_flex()
        .gap_2()
        .text_sm()
        .child(
            div()
                .w(NAME_WIDTH)
                .flex_shrink_0()
                .text_color(muted)
                .child(name),
        )
        .child(div().flex_1().min_w_0().child(value))
}

fn browsers(
    added: &[AddedBrowser],
    form: &SettingsForm,
    picker: &Entity<Picker>,
    window: &Window,
    muted: Hsla,
) -> Div {
    let rows: Vec<AnyElement> = added
        .iter()
        .map(|browser| {
            let id = browser.id;
            let remove =
                window.listener_for(picker, move |picker: &mut Picker, _: &ClickEvent, _, cx| {
                    picker.remove_browser(id, cx);
                });
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child(browser.name.clone()),
                        )
                        .child(fact(
                            PROGRAM,
                            browser.executable.display().to_string(),
                            muted,
                        ))
                        .child(fact(
                            DATA_FOLDER,
                            browser.data_dir.display().to_string(),
                            muted,
                        )),
                )
                .child(
                    Button::new(("remove-browser", id.0))
                        .ghost()
                        .small()
                        .label("Remove")
                        .accessibility_label(format!("Remove {}", browser.name))
                        .on_click(remove),
                )
                .into_any_element()
        })
        .collect();
    let add = window.listener_for(picker, |picker: &mut Picker, _: &ClickEvent, window, cx| {
        picker.add_browser(window, cx);
    });
    v_flex()
        .gap_3()
        .when(rows.is_empty(), |this| {
            this.child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child("No browser is added by hand. Add one the launcher did not find."),
            )
        })
        .children(rows)
        .child(path_row(PathField::Program, form, picker, window))
        .child(path_row(PathField::DataFolder, form, picker, window))
        .child(
            h_flex().justify_end().child(
                Button::new("add-browser")
                    .primary()
                    .label("Add browser")
                    .on_click(add),
            ),
        )
}

fn path_row(
    field: PathField,
    form: &SettingsForm,
    picker: &Entity<Picker>,
    window: &Window,
) -> Div {
    let (id, name, chooser) = match field {
        PathField::Program => ("choose-program", PROGRAM, "Choose the browser's program"),
        PathField::DataFolder => ("choose-data-folder", DATA_FOLDER, "Choose the data folder"),
    };
    let choose = window.listener_for(picker, move |_: &mut Picker, _: &ClickEvent, window, cx| {
        Picker::choose_path(field, window, cx);
    });
    h_flex()
        .gap_2()
        .child(div().w(NAME_WIDTH).flex_shrink_0().text_sm().child(name))
        .child(Input::new(form.field(field)).flex_1().aria_label(name))
        .child(
            Button::new(id)
                .outline()
                .label(CHOOSE)
                .accessibility_label(chooser)
                .on_click(choose),
        )
}
