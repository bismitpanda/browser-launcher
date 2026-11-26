use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use browser_launcher_core::launch::Host;
use browser_launcher_core::settings::{BrowserId, Theme, WorkMark};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ElementExt, FocusableExt, Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, ClickEvent, Context, Div, Entity, EntityId, FocusHandle,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels,
    RenderImage, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Task, Toggled,
    Window, anchored, deferred, div, img, point,
};

use crate::bounded::{Bound, bounded};
use crate::controls::{
    Field, IconButton, Look, OnClick, OnTip, TextButton, Tone, field, keyed, ring, shown_when,
    tab_stop,
};
use crate::mark::Mark;
use crate::metrics::{
    BOX_RADIUS, CLEAR, DOMAIN, FIELD_ICON, FOCUS_RING, FORM_LABEL, FORM_ROW, HAIRLINE, ICON,
    ICON_BUTTON, ICON_MENU_WIDTH, ICON_SEGMENTS, LINE, MENU_ROW, MINI_AVATAR, POPOVER_RADIUS,
    RADIO, RADIO_DOT, RADIUS, SAMPLE_HEIGHT, SAMPLE_WIDTH, SMALL, SPACE_2XL, SPACE_2XS, SPACE_L,
    SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, SWITCH_RADIUS, TEXT, TILE_HEIGHT, TILE_RADIUS,
    TILE_WIDTH,
};
use crate::palette::Palette;
use crate::picker::{Picker, clicked};
use crate::sections::{boxed, group, quiet_line, refusal_line, row};
use crate::text::shown;
use crate::theme::{THEMES, label};
use crate::tile::{Face, Ground, Likeness, Name, likeness};
use crate::tip::{Tip, TipOwner};

pub const TITLE: &str = "Settings";
const PROGRAM: &str = "Program";
const DATA_FOLDER: &str = "Data folder";
const ICON_LABEL: &str = "Icon";
const CLOSE: &str = "Close after opening a profile";
const MARKS: &str = "Mark on profiles an organisation manages";
const SAMPLE: &str = "Work";
const SAMPLE_INSET: Pixels = SPACE_2XS;
pub const ADD_BROWSER: &str = "add-browser";
pub const OPEN_DATA_FOLDER: &str = "open-data-folder";
const ICON_MENU_LAYER: usize = 2;
pub const CHOOSE_ICON: &str = "choose-browser-icon";
const MARK_CHOICES: [(WorkMark, &str, &str); 3] = [
    (WorkMark::Badge, "mark-badge", "Badge"),
    (WorkMark::BeforeName, "mark-before-name", "Before the name"),
    (WorkMark::Unmarked, "mark-none", "No mark"),
];

#[must_use]
pub fn browser_trash(browser: BrowserId) -> String {
    format!("remove-browser-{}", browser.0)
}

#[must_use]
pub fn browser_icon_button(browser: BrowserId) -> String {
    format!("browser-icon-{}", browser.0)
}

#[must_use]
pub fn rule_trash(index: usize) -> String {
    format!("remove-rule-{index}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Marks,
    Browsers,
    Sites,
    Data,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathField {
    Program,
    DataFolder,
    Icon,
}

pub struct SettingsForm {
    pub program: Entity<InputState>,
    pub data_folder: Entity<InputState>,
    pub icon: Entity<InputState>,
    pub switch: FocusHandle,
    pub adding: bool,
    pub checking: Option<Task<()>>,
    pub refusal: Option<(Group, String)>,
    pub icon_menu: Option<BrowserId>,
    pub icon_menu_at: Rc<Cell<Bounds<Pixels>>>,
}

fn path_input(window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| bounded(InputState::new(window, cx), Bound::Path))
}

impl SettingsForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            program: path_input(window, cx),
            data_folder: path_input(window, cx),
            icon: path_input(window, cx),
            switch: cx.focus_handle(),
            adding: false,
            checking: None,
            refusal: None,
            icon_menu: None,
            icon_menu_at: Rc::default(),
        }
    }

    pub const fn field(&self, field: PathField) -> &Entity<InputState> {
        match field {
            PathField::Program => &self.program,
            PathField::DataFolder => &self.data_folder,
            PathField::Icon => &self.icon,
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
    pub program_shown: String,
    pub data_folder: String,
    pub icon: Option<Arc<RenderImage>>,
}

pub struct Rule {
    pub host: Host,
    pub shown: String,
    pub full: String,
    pub profile: Option<(String, Face)>,
}

pub struct Sample {
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
}

pub struct Facts<'a> {
    pub theme: Theme,
    pub close: bool,
    pub mark: WorkMark,
    pub sample: Sample,
    pub added: Vec<Added>,
    pub rules: Vec<Rule>,
    pub data_folder: Option<String>,
    pub unknown_folder: String,
    pub form: &'a SettingsForm,
    pub preview: Option<Arc<RenderImage>>,
    pub refusal: Option<(String, String)>,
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
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> Vec<AnyElement> {
    vec![
        general(facts, draw, window, cx),
        marks(facts, draw, window, cx),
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

fn tipped(
    element: Stateful<Div>,
    owner: &str,
    text: String,
    mono: Option<SharedString>,
    tip: &OnTip,
) -> Stateful<Div> {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = Rc::clone(&bounds);
    let tip = Rc::clone(tip);
    let owner = TipOwner::Button(SharedString::from(owner.to_owned()));
    element
        .on_prepaint(move |over, _, _| measured.set(over))
        .on_hover(move |hovered, window, cx| {
            let mut shown = Tip::above(owner.clone(), text.clone(), bounds.get());
            shown.mono.clone_from(&mono);
            tip(*hovered, shown, window, cx);
        })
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

fn marks(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let handles = MARK_CHOICES.map(|(_, id, _)| tab_stop(&SharedString::from(id), window, cx));
    let stepping = handles.clone();
    let cards = MARK_CHOICES
        .iter()
        .zip(handles)
        .map(|(&(mark, id, caption), focus)| {
            let chosen = mark == facts.mark;
            let keyed = keyed(&focus, window);
            let shown_mark = match mark {
                WorkMark::Badge => Mark::Badge,
                WorkMark::BeforeName => Mark::BeforeName,
                WorkMark::Unmarked => Mark::Nothing,
            };
            let ground = if chosen {
                palette.selected
            } else {
                palette.raised
            };
            let hover = palette.hover_popover;
            div()
                .id(id)
                .track_focus(&focus)
                .role(Role::RadioButton)
                .aria_label(caption)
                .aria_toggled(if chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .relative()
                .w(SAMPLE_WIDTH)
                .h(SAMPLE_HEIGHT)
                .flex_1()
                .rounded(TILE_RADIUS)
                .bg(ground)
                .when(!chosen, |this| this.hover(move |style| style.bg(hover)))
                .when(keyed, |this| {
                    this.child(ring(TILE_RADIUS, FOCUS_RING, palette))
                })
                .on_prepaint(shown_when(keyed))
                .on_click(cx.listener(move |picker, _: &ClickEvent, _, cx| {
                    picker.choose_work_mark(mark, cx);
                }))
                .child(
                    div()
                        .absolute()
                        .top(SAMPLE_INSET)
                        .left_0()
                        .right_0()
                        .h(TILE_HEIGHT)
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .relative()
                                .w(TILE_WIDTH)
                                .h(TILE_HEIGHT)
                                .child(likeness(
                                    Likeness {
                                        face: facts.sample.face.clone(),
                                        badge: facts.sample.badge.clone(),
                                        ground: Ground {
                                            ground,
                                            selected: true,
                                        },
                                        mark: shown_mark,
                                        name: Name {
                                            text: SAMPLE.to_owned(),
                                            emphasis: Vec::new(),
                                            matching: false,
                                            stand_in: false,
                                            cut: false,
                                        },
                                    },
                                    palette,
                                )),
                        ),
                )
                .child(
                    h_flex()
                        .absolute()
                        .bottom(SPACE_XL)
                        .left_0()
                        .right_0()
                        .justify_center()
                        .gap(SPACE_M)
                        .text_size(SMALL)
                        .line_height(LINE)
                        .when(chosen, |this| this.font_weight(FontWeight::MEDIUM))
                        .child(radio(chosen, palette))
                        .child(caption),
                )
                .into_any_element()
        })
        .collect::<Vec<_>>();
    let body = h_flex()
        .id("marks")
        .role(Role::RadioGroup)
        .aria_label(MARKS)
        .gap(SPACE_M)
        .p(SPACE_M)
        .rounded(BOX_RADIUS)
        .bg(palette.raised)
        .shadow(vec![palette.outline()])
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let step: isize = match event.keystroke.key.as_str() {
                "left" | "up" => -1,
                "right" | "down" => 1,
                _ => return,
            };
            if let Some(at) = stepping.iter().position(|focus| focus.is_focused(window)) {
                let next = at.saturating_add_signed(step).min(stepping.len() - 1);
                stepping[next].focus(window, cx);
                cx.stop_propagation();
            }
        })
        .children(cards);
    group(
        "Profiles an organisation manages",
        None,
        with_refusal(
            v_flex().child(body),
            facts.form.refusal_for(Group::Marks),
            palette,
        ),
        palette,
    )
}

fn radio(chosen: bool, palette: &Palette) -> Div {
    div()
        .size(RADIO)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px_line())
        .border_color(if chosen {
            palette.accent
        } else {
            palette.secondary
        })
        .when(chosen, |this| {
            this.child(div().size(RADIO_DOT).rounded_full().bg(palette.accent))
        })
}

const fn px_line() -> Pixels {
    gpui_kit::px(1.5)
}

fn browser_icon(icon: Option<Arc<RenderImage>>, size: Pixels, palette: &Palette) -> AnyElement {
    icon.map_or_else(
        || {
            Icon::new(IconName::Globe)
                .size(size)
                .text_color(palette.secondary)
                .into_any_element()
        },
        |image| img(image).size(size).flex_shrink_0().into_any_element(),
    )
}

fn icon_box(
    added: &Added,
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let browser = added.id;
    let id = SharedString::from(browser_icon_button(browser));
    let focus = tab_stop(&id, window, cx);
    if draw.claims(&id) {
        let claimed = focus.clone();
        window.defer(cx, move |window, cx| claimed.focus(window, cx));
    }
    let keyed = keyed(&focus, window);
    let label = format!("Icon for {}", shown(&added.name));
    let at = (facts.form.icon_menu == Some(browser)).then(|| Rc::clone(&facts.form.icon_menu_at));
    let fill = palette.hover_popover;
    tipped(
        div()
            .id(id.clone())
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(label.clone())
            .relative()
            .size(ICON_BUTTON)
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(RADIUS)
            .border_1()
            .border_color(palette.edge)
            .bg(palette.raised)
            .hover(move |style| style.bg(fill))
            .when(keyed, |this| this.child(ring(RADIUS, HAIRLINE, palette)))
            .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                picker.toggle_icon_menu(browser, window.last_input_was_keyboard(), cx);
            }))
            .child(browser_icon(added.icon.clone(), ICON, palette)),
        &id,
        label,
        None,
        draw.tip,
    )
    .on_prepaint(move |bounds, _, _| {
        if let Some(at) = at {
            at.set(bounds);
        }
    })
    .into_any_element()
}

fn browsers(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let mut rows: Vec<AnyElement> = Vec::new();
    for added in &facts.added {
        let id = added.id;
        let opened = facts.form.icon_menu == Some(id);
        let icon = icon_box(added, facts, draw, window, cx);
        let details = format!(
            "{PROGRAM}\n{}\n{DATA_FOLDER}\n{}",
            added.program, added.data_folder
        );
        let text = tipped(
            v_flex()
                .id(SharedString::from(format!("browser-paths-{}", id.0)))
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(shown(&added.name)))
                .child(
                    div()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .font_family(facts.mono.clone())
                        .text_size(SMALL)
                        .text_color(palette.secondary)
                        .child(added.program_shown.clone()),
                ),
            &format!("browser-paths-{}", id.0),
            details,
            Some(facts.mono.clone()),
            draw.tip,
        );
        rows.push(
            row(true)
                .child(icon)
                .child(text)
                .child(icon_button(
                    browser_trash(id),
                    IconName::Trash,
                    format!("Remove {}", shown(&added.name)),
                    true,
                    draw,
                    clicked(cx, move |picker, window, cx| {
                        picker.remove_browser(id, window, cx);
                    }),
                ))
                .when(opened, |this| {
                    this.child(icon_menu(id, facts, draw, window, cx))
                })
                .into_any_element(),
        );
    }
    let adding = facts.form.adding;
    if rows.is_empty() && !adding {
        rows.push(quiet_line("No browser is added by hand.", palette));
    }
    let refusal = (!adding)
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
    let body = v_flex()
        .gap(SPACE_2XL)
        .when(adding, |this| {
            this.child(
                v_flex()
                    .pt(SPACE_S)
                    .pb(SPACE_XS)
                    .rounded(BOX_RADIUS)
                    .bg(palette.raised)
                    .shadow(vec![palette.outline()])
                    .children(form(facts, draw, window, cx)),
            )
        })
        .when(!rows.is_empty(), |this| this.child(boxed(rows, palette)));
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
        with_refusal(body, refusal, palette),
        palette,
    )
}

fn icon_menu(
    browser: BrowserId,
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let at = facts.form.icon_menu_at.get();
    let viewport = window.viewport_size();
    let choices = [
        (CHOOSE_ICON, IconName::FolderOpen, "Choose an icon…", true),
        (
            "default-browser-icon",
            IconName::Globe,
            "Use the default icon",
            false,
        ),
    ];
    let rows = choices.map(|(id, icon, label, choose)| {
        let id = SharedString::from(id);
        let focus = tab_stop(&id, window, cx);
        if draw.claims(&id) {
            let claimed = focus.clone();
            window.defer(cx, move |window, cx| claimed.focus(window, cx));
        }
        let keyed = keyed(&focus, window);
        let lit = palette.hover_popover;
        h_flex()
            .id(id)
            .track_focus(&focus)
            .role(Role::MenuItem)
            .aria_label(label)
            .relative()
            .h(MENU_ROW)
            .pl(SPACE_L)
            .pr(SPACE_M)
            .gap(SPACE_L)
            .rounded(RADIUS)
            .text_size(TEXT)
            .text_color(palette.text)
            .hover(move |style| style.bg(lit))
            .when(keyed, |this| this.bg(lit))
            .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                if choose {
                    picker.close_icon_menu(cx);
                    Picker::choose_browser_icon(browser, window, cx);
                } else {
                    picker.set_browser_icon(browser, None, cx);
                }
            }))
            .child(Icon::new(icon).size(ICON).text_color(palette.secondary))
            .child(label)
    });
    let mut shadow = palette.shadow();
    shadow.insert(0, palette.outline());
    let panel = v_flex()
        .id("browser-icon-menu")
        .role(Role::Menu)
        .w(ICON_MENU_WIDTH)
        .p(SPACE_XS)
        .rounded(POPOVER_RADIUS)
        .bg(palette.raised)
        .shadow(shadow)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(rows);
    let tall = MENU_ROW * 2. + SPACE_XS * 2.;
    let below = at.bottom() + SPACE_XS;
    let top = if below + tall + SPACE_M <= viewport.height {
        below
    } else {
        at.top() - SPACE_XS - tall
    };
    deferred(
        anchored().child(
            div()
                .id("browser-icon-menu-layer")
                .w(viewport.width)
                .h(viewport.height)
                .block_mouse_except_scroll()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|picker, _, _, cx| picker.close_icon_menu(cx)),
                )
                .child(
                    anchored()
                        .position(point(at.left() - SPACE_S + HAIRLINE, top))
                        .child(panel),
                ),
        ),
    )
    .with_priority(ICON_MENU_LAYER)
    .into_any_element()
}

fn form(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> Vec<AnyElement> {
    let palette = draw.palette;
    let mut path_row = |path: PathField| {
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
            PathField::Icon => (
                ICON_LABEL,
                "Optional: a PNG, SVG or ICO file",
                "Choose an icon",
                "choose-icon",
            ),
        };
        let state = facts.form.field(path);
        let filled = !state.read(cx).value().is_empty();
        let (lead, trail) = if path == PathField::Icon {
            let clear_id = SharedString::from("clear-icon");
            let clear_focus = tab_stop(&clear_id, window, cx);
            let clear_keyed = keyed(&clear_focus, window);
            let hover = palette.hover_popover;
            (
                Some(browser_icon(facts.preview.clone(), FIELD_ICON, palette)),
                filled.then(|| {
                    div()
                        .id(clear_id)
                        .track_focus(&clear_focus)
                        .role(Role::Button)
                        .aria_label("Clear the icon")
                        .relative()
                        .size(CLEAR)
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(RADIUS)
                        .text_color(palette.secondary)
                        .hover(move |style| style.bg(hover))
                        .when(clear_keyed, |this| {
                            this.child(ring(RADIUS, Pixels::ZERO, palette))
                        })
                        .on_click(cx.listener(|picker, _: &ClickEvent, window, cx| {
                            picker.clear_icon_field(window, cx);
                        }))
                        .child(Icon::new(IconName::X).size(ICON))
                        .into_any_element()
                }),
            )
        } else {
            (None, None)
        };
        form_row()
            .child(
                div()
                    .w(FORM_LABEL)
                    .flex_shrink_0()
                    .text_color(palette.text)
                    .child(name),
            )
            .child(field(
                Field {
                    state,
                    paste: Some(Bound::Path),
                    label: name,
                    placeholder,
                    mono: Some(facts.mono.clone()),
                    ringed: draw.rings(state),
                    lead,
                    trail,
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
    let mut rows = vec![
        path_row(PathField::Program),
        path_row(PathField::DataFolder),
        path_row(PathField::Icon),
    ];
    if let Some((line, full)) = facts.refusal.clone() {
        rows.push(
            form_row()
                .child(div().w(FORM_LABEL).flex_shrink_0())
                .child(tipped(
                    div()
                        .id("form-refusal")
                        .flex_1()
                        .min_w_0()
                        .child(refusal_line(line, palette)),
                    "form-refusal",
                    full,
                    None,
                    draw.tip,
                ))
                .child(div().w(ICON_BUTTON).flex_shrink_0())
                .into_any_element(),
        );
    }
    rows.push(
        form_row()
            .justify_end()
            .gap(SPACE_M)
            .pr(SPACE_XL + ICON_BUTTON + SPACE_S)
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
    );
    rows
}

fn form_row() -> Div {
    row(false).min_h(FORM_ROW).py(SPACE_XS)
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
            .map(|this| {
                if letters.is_empty() {
                    this.child(Icon::new(IconName::User).size(SMALL))
                } else {
                    this.child(letters)
                }
            })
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
            let (face, name, colour) = match &rule.profile {
                Some((name, face)) => (mini_face(face.clone()), shown(name), palette.text),
                None => (
                    gone(palette),
                    "A profile no longer found".to_owned(),
                    palette.secondary,
                ),
            };
            let owner = format!("rule-domain-{index}");
            row(false)
                .child(tipped(
                    div()
                        .id(SharedString::from(owner.clone()))
                        .w(DOMAIN)
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(rule.shown.clone()),
                    &owner,
                    rule.full.clone(),
                    None,
                    draw.tip,
                ))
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
                    format!("Stop always opening {} here", rule.host.unicode()),
                    true,
                    draw,
                    clicked(cx, move |picker, window, cx| {
                        picker.remove_rule(&host, window, cx);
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
