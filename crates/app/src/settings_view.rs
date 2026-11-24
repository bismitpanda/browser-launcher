use std::rc::Rc;
use std::sync::Arc;

use browser_launcher_core::launch::Host;
use browser_launcher_core::settings::{BrowserId, Theme};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ElementExt as _, FocusableExt as _, Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EntityId, FocusHandle,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderImage, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, img,
};

use crate::controls::{
    Field, IconButton, Look, OnClick, OnTip, TextButton, Tone, field, ring, shown_when,
};
use crate::metrics::{
    DOMAIN, FIELD_LABEL, FOCUS_RING, ICON, ICON_SEGMENTS, LINE, MINI_AVATAR, RADIUS, ROW_ICON,
    SMALL, SPACE_2XS, SPACE_M, SPACE_S, SPACE_XL, SWITCH_RADIUS,
};
use crate::palette::Palette;
use crate::picker::{Picker, clicked};
use crate::sections::{boxed, group, quiet_line, refusal_line, row};
use crate::theme::{THEMES, label};
use crate::tile::Face;

pub const TITLE: &str = "Settings";
const PROGRAM: &str = "Program";
const DATA_FOLDER: &str = "Data folder";
const CLOSE: &str = "Close after opening a profile";
pub const ADD_BROWSER: &str = "add-browser";
pub const OPEN_DATA_FOLDER: &str = "open-data-folder";

#[must_use]
pub fn browser_trash(browser: BrowserId) -> String {
    format!("remove-browser-{}", browser.0)
}

#[must_use]
pub fn rule_trash(index: usize) -> String {
    format!("remove-rule-{index}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Browsers,
    Sites,
    Data,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathField {
    Program,
    DataFolder,
}

pub struct SettingsForm {
    pub program: Entity<InputState>,
    pub data_folder: Entity<InputState>,
    pub switch: FocusHandle,
    pub adding: bool,
    pub refusal: Option<(Group, String)>,
}

impl SettingsForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            program: cx.new(|cx| InputState::new(window, cx)),
            data_folder: cx.new(|cx| InputState::new(window, cx)),
            switch: cx.focus_handle(),
            adding: false,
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

pub struct Added {
    pub id: BrowserId,
    pub name: String,
    pub program: String,
    pub icon: Option<Arc<RenderImage>>,
}

pub struct Rule {
    pub host: Host,
    pub profile: Option<(String, Face)>,
}

pub struct Facts<'a> {
    pub theme: Theme,
    pub close: bool,
    pub added: Vec<Added>,
    pub rules: Vec<Rule>,
    pub data_folder: Option<String>,
    pub unknown_folder: String,
    pub form: &'a SettingsForm,
    pub mono: SharedString,
}

pub struct Draw<'a> {
    pub palette: &'a Palette,
    pub tip: &'a OnTip,
    pub claim: Option<&'a str>,
    pub ringed: Option<EntityId>,
}

impl Draw<'_> {
    #[must_use]
    pub fn claims(&self, id: &str) -> bool {
        self.claim == Some(id)
    }

    #[must_use]
    pub fn rings(&self, field: &Entity<InputState>) -> bool {
        self.ringed == Some(field.entity_id())
    }
}

pub fn settings_view(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> Vec<AnyElement> {
    vec![
        general(facts, draw, window, cx),
        browsers(facts, draw, window, cx),
        sites(facts, draw, cx),
        data(facts, draw, cx),
    ]
}

fn with_refusal(body: Div, refusal: Option<String>, palette: &Palette) -> Div {
    v_flex()
        .gap(SPACE_M)
        .child(body)
        .when_some(refusal, |this, line| {
            this.child(div().px(SPACE_XL).child(refusal_line(line, palette)))
        })
}

fn icon_button(
    id: impl Into<SharedString>,
    icon: IconName,
    label: impl Into<SharedString>,
    danger: bool,
    draw: &Draw<'_>,
    click: OnClick,
) -> IconButton {
    let id = id.into();
    IconButton {
        claim: draw.claims(&id),
        id,
        icon,
        label: label.into(),
        key: None,
        look: Look::Plain {
            fill: draw.palette.hover_popover,
        },
        danger,
        palette: *draw.palette,
        click,
        tip: Rc::clone(draw.tip),
    }
}

fn general(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let close = cx.listener(|picker, close: &bool, _, cx| {
        cx.stop_propagation();
        picker.set_close_after_launch(*close, cx);
    });
    let flipped = !facts.close;
    let flip = cx.listener(move |picker, _: &ClickEvent, _, cx| {
        picker.set_close_after_launch(flipped, cx);
    });
    let switch = &facts.form.switch;
    let switch_keyed = switch.contains_focused(window, cx) && window.last_input_was_keyboard();
    let segments = THEMES.map(|theme| {
        let (id, icon) = match theme {
            Theme::System => ("theme-system", IconName::Monitor),
            Theme::Light => ("theme-light", IconName::Sun),
            Theme::Dark => ("theme-dark", IconName::Moon),
        };
        IconButton {
            look: Look::Segment {
                chosen: theme == facts.theme,
            },
            ..icon_button(
                id,
                icon,
                label(theme),
                false,
                draw,
                clicked(cx, move |picker, window, cx| {
                    picker.choose_theme(theme, window, cx);
                }),
            )
        }
    });
    let rows = vec![
        row(false)
            .id("close-after-launch-row")
            .on_click(flip)
            .child(div().flex_1().child(CLOSE))
            .child(
                div()
                    .relative()
                    .mr(SPACE_S)
                    .track_focus(switch)
                    .child(
                        Switch::new("close-after-launch")
                            .checked(facts.close)
                            .accessibility_label(CLOSE)
                            .focus_ring(false)
                            .on_click(close),
                    )
                    .on_prepaint(shown_when(switch_keyed))
                    .when(switch_keyed, |this| {
                        this.child(ring(SWITCH_RADIUS, FOCUS_RING, palette))
                    }),
            )
            .into_any_element(),
        row(false)
            .child(div().flex_1().child("Appearance"))
            .child(
                h_flex()
                    .id("appearance")
                    .role(Role::RadioGroup)
                    .aria_label("Appearance")
                    .h(ICON_SEGMENTS)
                    .p(SPACE_2XS)
                    .gap(SPACE_2XS)
                    .rounded(RADIUS)
                    .bg(palette.track)
                    .children(segments),
            )
            .into_any_element(),
    ];
    group(
        "General",
        None,
        with_refusal(
            boxed(rows, palette),
            facts.form.refusal_for(Group::General),
            palette,
        ),
        palette,
    )
}

fn browser_icon(icon: Option<Arc<RenderImage>>, palette: &Palette) -> AnyElement {
    icon.map_or_else(
        || {
            Icon::new(IconName::Globe)
                .size(ROW_ICON)
                .text_color(palette.secondary)
                .into_any_element()
        },
        |image| img(image).size(ROW_ICON).flex_shrink_0().into_any_element(),
    )
}

fn browsers(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let mut rows: Vec<AnyElement> = facts
        .added
        .iter()
        .map(|added| {
            let id = added.id;
            row(false)
                .child(browser_icon(added.icon.clone(), palette))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(added.name.clone()))
                        .child(
                            div()
                                .truncate()
                                .font_family(facts.mono.clone())
                                .text_size(SMALL)
                                .text_color(palette.secondary)
                                .child(added.program.clone()),
                        ),
                )
                .child(icon_button(
                    browser_trash(id),
                    IconName::Trash,
                    format!("Remove {}", added.name),
                    true,
                    draw,
                    clicked(cx, move |picker, _, cx| picker.remove_browser(id, cx)),
                ))
                .into_any_element()
        })
        .collect();
    if facts.form.adding {
        rows.extend(adding(facts, draw, window, cx));
    } else if rows.is_empty() {
        rows.push(quiet_line("No browser is added by hand.", palette));
    }
    let refusal = (!facts.form.adding)
        .then(|| facts.form.refusal_for(Group::Browsers))
        .flatten();
    let plus = icon_button(
        ADD_BROWSER,
        IconName::Plus,
        "Add a browser",
        false,
        draw,
        clicked(cx, Picker::start_adding),
    );
    group(
        "Browsers added by hand",
        Some(
            IconButton {
                look: Look::Plain {
                    fill: palette.hover,
                },
                ..plus
            }
            .into_any_element(),
        ),
        with_refusal(boxed(rows, palette), refusal, palette),
        palette,
    )
}

fn adding(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> Vec<AnyElement> {
    let palette = draw.palette;
    let path_row = |path: PathField| {
        let (name, placeholder, chooser, id) = match path {
            PathField::Program => (
                PROGRAM,
                "Full path to the browser’s program",
                "Choose the program",
                "choose-program",
            ),
            PathField::DataFolder => (
                DATA_FOLDER,
                "Folder the browser keeps its profiles in",
                "Choose the data folder",
                "choose-data-folder",
            ),
        };
        row(false)
            .child(
                div()
                    .w(FIELD_LABEL)
                    .flex_shrink_0()
                    .text_color(palette.secondary)
                    .child(name),
            )
            .child(field(
                Field {
                    state: facts.form.field(path),
                    label: name,
                    placeholder,
                    mono: Some(facts.mono.clone()),
                    ringed: draw.rings(facts.form.field(path)),
                },
                palette,
                window,
                cx,
            ))
            .child(icon_button(
                id,
                IconName::FolderOpen,
                chooser,
                false,
                draw,
                clicked(cx, move |_, window, cx| {
                    Picker::choose_path(path, window, cx);
                }),
            ))
            .into_any_element()
    };
    let refusal = facts.form.refusal_for(Group::Browsers);
    vec![
        path_row(PathField::Program),
        path_row(PathField::DataFolder),
        row(false)
            .child(div().flex_1().min_w_0().when_some(refusal, |this, line| {
                this.child(refusal_line(line, palette))
            }))
            .child(TextButton {
                id: "cancel-adding".into(),
                label: "Cancel".into(),
                icon: None,
                cap: None,
                tone: Tone::Edge,
                scrolls: true,
                claim: false,
                palette: *palette,
                click: clicked(cx, Picker::cancel_adding),
            })
            .child(TextButton {
                id: "add-the-browser".into(),
                label: "Add".into(),
                icon: None,
                cap: None,
                tone: Tone::PrimarySmall,
                scrolls: true,
                claim: false,
                palette: *palette,
                click: clicked(cx, Picker::add_browser),
            })
            .into_any_element(),
    ]
}

pub fn mini_face(face: Face) -> AnyElement {
    match face {
        Face::Picture(image) => img(image)
            .size(MINI_AVATAR)
            .flex_shrink_0()
            .rounded_full()
            .into_any_element(),
        Face::Initials { letters, colours } => div()
            .size(MINI_AVATAR)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(colours.fill)
            .text_color(colours.ink)
            .text_size(SMALL)
            .font_weight(FontWeight::MEDIUM)
            .child(letters)
            .into_any_element(),
    }
}

fn gone(palette: &Palette) -> AnyElement {
    div()
        .size(MINI_AVATAR)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(palette.track)
        .child(
            Icon::new(IconName::User)
                .size(SMALL)
                .text_color(palette.secondary),
        )
        .into_any_element()
}

fn sites(facts: &Facts<'_>, draw: &Draw<'_>, cx: &Context<Picker>) -> AnyElement {
    let palette = draw.palette;
    let mut rows: Vec<AnyElement> = facts
        .rules
        .iter()
        .enumerate()
        .map(|(index, rule)| {
            let host = rule.host.clone();
            let shown = rule.host.as_str().to_owned();
            let (face, name, colour) = match &rule.profile {
                Some((name, face)) => (mini_face(face.clone()), name.clone(), palette.text),
                None => (
                    gone(palette),
                    "A profile no longer found".to_owned(),
                    palette.secondary,
                ),
            };
            row(false)
                .child(
                    div()
                        .w(DOMAIN)
                        .flex_shrink_0()
                        .truncate()
                        .child(shown.clone()),
                )
                .child(
                    Icon::new(IconName::ArrowRight)
                        .size(ICON)
                        .text_color(palette.secondary),
                )
                .child(face)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(colour)
                        .child(name),
                )
                .child(icon_button(
                    rule_trash(index),
                    IconName::Trash,
                    format!("Stop always opening {shown} here"),
                    true,
                    draw,
                    clicked(cx, move |picker, _, cx| {
                        picker.remove_rule(host.clone(), cx);
                    }),
                ))
                .into_any_element()
        })
        .collect();
    if rows.is_empty() {
        rows.push(quiet_line("No site always opens in a profile.", palette));
    }
    group(
        "Sites that always open in a profile",
        None,
        with_refusal(
            boxed(rows, palette),
            facts.form.refusal_for(Group::Sites),
            palette,
        ),
        palette,
    )
}

fn data(facts: &Facts<'_>, draw: &Draw<'_>, cx: &Context<Picker>) -> AnyElement {
    let palette = draw.palette;
    let line = facts.data_folder.as_ref().map_or_else(
        || quiet_line(facts.unknown_folder.clone(), palette),
        |path| {
            row(false)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(facts.mono.clone())
                        .text_size(SMALL)
                        .line_height(LINE)
                        .child(path.clone()),
                )
                .child(icon_button(
                    OPEN_DATA_FOLDER,
                    IconName::FolderOpen,
                    "Open the data folder",
                    false,
                    draw,
                    clicked(cx, |picker, _, cx| picker.open_data_folder(cx)),
                ))
                .into_any_element()
        },
    );
    group(
        "Where the data is kept",
        None,
        with_refusal(
            boxed(vec![line], palette),
            facts.form.refusal_for(Group::Data),
            palette,
        ),
        palette,
    )
}
