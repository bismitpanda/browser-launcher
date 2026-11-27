use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::Host;
use browser_launcher_core::settings::{BrowserId, Spacing, Theme, WorkMark};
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
    Field, IconButton, Look, OnClick, OnTip, TextButton, Tone, field, held, keyed, ring,
    shown_when, tab_stop,
};
use crate::mark::Mark;
use crate::metrics::{
    BOX_RADIUS, CLEAR, DOMAIN, FIELD_ICON, FOCUS_RING, FORM_LABEL, FORM_ROW, HAIRLINE, ICON,
    ICON_BUTTON, ICON_MENU_WIDTH, ICON_SEGMENTS, LINE, LOCAL_NAME, MENU_ROW, MINI_AVATAR,
    MINI_BADGE, POPOVER_RADIUS, RADIO, RADIO_DOT, RADIUS, RADIUS_M, SAMPLE_HEIGHT, SAMPLE_WIDTH,
    SEGMENT, SMALL, SMALL_SEGMENT, SPACE_2XL, SPACE_2XS, SPACE_L, SPACE_M, SPACE_S, SPACE_XL,
    SPACE_XS, SWITCH_RADIUS, TEXT, TILE_RADIUS, TILE_WIDTH, tiles,
};
use crate::name::Fit;
use crate::palette::Palette;
use crate::picker::{Picker, clicked};
use crate::placement;
use crate::preferences::{Refusal, RefusalLines};
use crate::sections::{boxed, group, quiet_line, refusal_line, row};
use crate::text::shown;
use crate::theme::{THEMES, label};
use crate::tile::{Face, Ground, Likeness, Name, TileSize, likeness};
use crate::tip::{Side, Tip, TipOwner, Width, tip_layer};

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
const SPACING: &str = "Spacing";
const SPACING_NOTE: &str = "Fewer, larger profiles per row as it grows";
const SPACING_CHOICES: [(Spacing, &str, &str); 3] = [
    (Spacing::Compact, "spacing-compact", "Compact"),
    (Spacing::Comfortable, "spacing-comfortable", "Comfortable"),
    (Spacing::Spacious, "spacing-spacious", "Spacious"),
];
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

#[must_use]
pub fn name_trash(index: usize) -> String {
    format!("drop-name-{index}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Grid,
    Marks,
    Browsers,
    Sites,
    Names,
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
    pub refusal: Option<(Group, Refusal)>,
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

pub struct Named {
    pub profile: ProfileId,
    pub local: String,
    pub local_cut: bool,
    pub own: String,
    pub browser: String,
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
}

pub struct Sample {
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
}

pub struct Facts<'a> {
    pub theme: Theme,
    pub close: bool,
    pub mark: WorkMark,
    pub spacing: Spacing,
    pub sample: Sample,
    pub added: Vec<Added>,
    pub rules: Vec<Rule>,
    pub names: Vec<Named>,
    pub menu_cap: String,
    pub data_folder: Option<(String, String)>,
    pub fields: [Option<String>; 3],
    pub unknown_folder: String,
    pub form: &'a SettingsForm,
    pub preview: Option<Arc<RenderImage>>,
    pub refusal: Option<(Group, Said)>,
    pub mono: SharedString,
}

pub enum Said {
    Plain(String),
    Line {
        shown: String,
        full: String,
    },
    Path {
        lines: RefusalLines,
        path: String,
        full: String,
    },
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
        grid(facts, draw, window, cx),
        marks(facts, draw, window, cx),
        browsers(facts, draw, window, cx),
        sites(facts, draw, cx),
        names(facts, draw, cx),
        data(facts, draw, window, cx),
    ]
}

fn with_refusal(body: Div, group: Group, facts: &Facts<'_>, draw: &Draw<'_>) -> Div {
    let refusal = facts
        .refusal
        .as_ref()
        .filter(|(refused, _)| {
            *refused == group && !(group == Group::Browsers && facts.form.adding)
        })
        .map(|(_, refusal)| said(refusal, "group-refusal", facts, draw));
    v_flex()
        .gap(SPACE_M)
        .child(body)
        .when_some(refusal, |this, refusal| {
            this.child(div().px(SPACE_XL).child(refusal))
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
        with: None,
    }
}

fn tipped(
    element: Stateful<Div>,
    owner: &str,
    text: String,
    mono: Option<SharedString>,
    tip: &OnTip,
) -> Stateful<Div> {
    tipped_as(element, owner, text, (mono, Width::Fit), tip)
}

fn path_at(owner: &str, window: &mut Window, cx: &mut App) -> Entity<Bounds<Pixels>> {
    window.use_keyed_state(SharedString::from(format!("{owner}-at")), cx, |_, _| {
        Bounds::default()
    })
}

fn remember(at: &Entity<Bounds<Pixels>>, over: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if *at.read(cx) != over {
        at.update(cx, |at, _| *at = over);
        window.refresh();
    }
}

fn path_tip(owner: &str, text: &str, over: Bounds<Pixels>, mono: &SharedString, side: Side) -> Tip {
    let mut tip = Tip::above(
        TipOwner::Button(SharedString::from(owner.to_owned())),
        text.to_owned(),
        over,
    );
    tip.mono = Some(mono.clone());
    tip.side = side;
    tip
}

fn tipped_path(
    element: Stateful<Div>,
    owner: &str,
    path: String,
    mono: &SharedString,
    tip: &OnTip,
) -> Stateful<Div> {
    let hidden = Tip::above(
        TipOwner::Button(SharedString::from(owner.to_owned())),
        path.clone(),
        Bounds::default(),
    );
    let hide = Rc::clone(tip);
    tipped_as(element, owner, path, (Some(mono.clone()), Width::Fit), tip).on_mouse_down(
        MouseButton::Left,
        move |_, window, cx| {
            hide(false, hidden.clone(), window, cx);
        },
    )
}

fn tipped_as(
    element: Stateful<Div>,
    owner: &str,
    text: String,
    (mono, width): (Option<SharedString>, Width),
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
            shown.width = width;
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
        with_refusal(boxed(rows, palette), Group::General, facts, draw),
        palette,
    )
}

fn grid(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = *draw.palette;
    let segments = SPACING_CHOICES.map(|(spacing, id, caption)| {
        let id = SharedString::from(id);
        let focus = tab_stop(&id, window, cx);
        let keyed = keyed(&focus, window);
        let chosen = spacing == facts.spacing;
        h_flex()
            .id(id)
            .track_focus(&focus)
            .relative()
            .h(SMALL_SEGMENT)
            .pl(SPACE_M)
            .pr(SPACE_L)
            .rounded(RADIUS_M)
            .text_size(SMALL)
            .line_height(LINE)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .role(Role::RadioButton)
            .aria_label(caption)
            .aria_toggled(if chosen {
                Toggled::True
            } else {
                Toggled::False
            })
            .map(|this| {
                if chosen {
                    this.bg(palette.thumb)
                        .text_color(palette.text)
                        .shadow(vec![palette.outline()])
                } else {
                    let text = palette.text;
                    this.text_color(palette.secondary)
                        .hover(move |style| style.text_color(text))
                }
            })
            .when(keyed, |this| {
                let gap = if chosen { HAIRLINE } else { Pixels::ZERO };
                this.child(ring(RADIUS_M, gap, &palette))
            })
            .on_prepaint(shown_when(keyed))
            .on_click(cx.listener(move |picker, _: &ClickEvent, _, cx| {
                picker.choose_spacing(spacing, cx);
            }))
            .child(caption)
    });
    let rows = vec![
        row(false)
            .child(
                v_flex().flex_1().min_w_0().child(SPACING).child(
                    div()
                        .text_size(SMALL)
                        .text_color(palette.secondary)
                        .child(SPACING_NOTE),
                ),
            )
            .child(
                h_flex()
                    .id("spacing")
                    .role(Role::RadioGroup)
                    .aria_label(SPACING)
                    .flex_shrink_0()
                    .h(SEGMENT)
                    .p(SPACE_2XS)
                    .gap(SPACE_2XS)
                    .rounded(RADIUS)
                    .bg(palette.track)
                    .children(segments),
            )
            .into_any_element(),
    ];
    group(
        "Grid",
        None,
        with_refusal(boxed(rows, &palette), Group::Grid, facts, draw),
        &palette,
    )
}

fn marks(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let sample = TileSize {
        width: TILE_WIDTH,
        tiles: tiles(Spacing::Compact),
    };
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
                        .h(sample.tiles.height)
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .relative()
                                .w(sample.width)
                                .h(sample.tiles.height)
                                .child(likeness(
                                    Likeness {
                                        cell: sample,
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
                                            fit: Fit::Whole,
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
        with_refusal(v_flex().child(body), Group::Marks, facts, draw),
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
        let owner = format!("browser-paths-{}", id.0);
        let at = path_at(&owner, window, cx);
        let measured = at.clone();
        let hovered = at.clone();
        let tip = Rc::clone(draw.tip);
        let (hover_details, mono) = (details.clone(), facts.mono.clone());
        let cut = added.program_shown != shown(&added.program);
        let below = cut.then(|| path_tip(&owner, &details, *at.read(cx), &facts.mono, Side::Above));
        let icon_keyed = keyed(
            &held(&SharedString::from(browser_icon_button(id)), window, cx)
                .read(cx)
                .focus,
            window,
        );
        let text = v_flex()
            .id(SharedString::from(owner.clone()))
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
                    .on_prepaint(move |over, window, cx| remember(&measured, over, window, cx))
                    .child(added.program_shown.clone()),
            )
            .on_hover(move |hovering, window, cx| {
                let shown = path_tip(
                    &owner,
                    &hover_details,
                    *hovered.read(cx),
                    &mono,
                    Side::Above,
                );
                tip(*hovering, shown, window, cx);
            })
            .when_some(below.clone().filter(|_| icon_keyed), |this, below| {
                this.child(tip_layer(&below, palette, window, cx))
            });
        rows.push(
            row(true)
                .child(icon)
                .child(text)
                .child(IconButton {
                    with: below,
                    ..icon_button(
                        browser_trash(id),
                        IconName::Trash,
                        format!("Remove {}", shown(&added.name)),
                        true,
                        draw,
                        clicked(cx, move |picker, window, cx| {
                            picker.remove_browser(id, window, cx);
                        }),
                    )
                })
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
        with_refusal(body, Group::Browsers, facts, draw),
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
    let room = placement::content(window);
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
    let top = if below + tall + SPACE_M <= room.bottom() {
        below
    } else {
        at.top() - SPACE_XS - tall
    };
    deferred(
        anchored().position(room.origin).child(
            div()
                .id("browser-icon-menu-layer")
                .w(room.size.width)
                .h(room.size.height)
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
        let cut = facts.fields[match path {
            PathField::Program => 0,
            PathField::DataFolder => 1,
            PathField::Icon => 2,
        }]
        .clone()
        .map(|kept| {
            let owner = format!("{id}-path");
            tipped_path(
                div()
                    .id(SharedString::from(owner.clone()))
                    .size_full()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .font_family(facts.mono.clone())
                    .child(kept),
                &owner,
                shown(&state.read(cx).value()),
                &facts.mono,
                draw.tip,
            )
            .into_any_element()
        });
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
                    label: name.into(),
                    placeholder: placeholder.into(),
                    mono: Some(facts.mono.clone()),
                    ringed: draw.rings(state),
                    lead,
                    trail,
                    cut,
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
    if let Some((Group::Browsers, refusal)) = facts.refusal.as_ref() {
        let said = said(refusal, "form-refusal", facts, draw);
        rows.push(
            form_row()
                .child(div().w(FORM_LABEL).flex_shrink_0())
                .child(said)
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

fn said(refusal: &Said, id: &str, facts: &Facts<'_>, draw: &Draw<'_>) -> AnyElement {
    let palette = draw.palette;
    match refusal {
        Said::Plain(line) => refusal_line(line.clone(), palette).into_any_element(),
        Said::Line { shown, full } => tipped(
            div()
                .id(SharedString::from(id.to_owned()))
                .flex_1()
                .min_w_0()
                .child(refusal_line(shown.clone(), palette)),
            id,
            full.clone(),
            None,
            draw.tip,
        )
        .into_any_element(),
        Said::Path { lines, path, full } => {
            let owner = format!("{id}-path");
            let named = div()
                .id(SharedString::from(owner.clone()))
                .flex_shrink_0()
                .child(lines.path.clone());
            let named = if lines.cut {
                tipped_path(named, &owner, path.clone(), &facts.mono, draw.tip)
            } else {
                named
            };
            let said = v_flex()
                .id(SharedString::from(id.to_owned()))
                .flex_1()
                .min_w_0()
                .text_size(SMALL)
                .line_height(LINE)
                .text_color(palette.error)
                .when_some(lines.above.clone(), ParentElement::child)
                .child(
                    h_flex()
                        .whitespace_nowrap()
                        .child(lines.before.clone())
                        .child(named)
                        .child(lines.after.clone()),
                )
                .when_some(lines.below.clone(), ParentElement::child);
            if lines.cut {
                said.into_any_element()
            } else {
                tipped(said, id, full.clone(), None, draw.tip).into_any_element()
            }
        }
    }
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
        with_refusal(boxed(rows, palette), Group::Sites, facts, draw),
        palette,
    )
}

fn named_disc(named: &Named, index: usize, draw: &Draw<'_>) -> AnyElement {
    let palette = draw.palette;
    let owner = format!("name-disc-{index}");
    let badge = div()
        .absolute()
        .right(-(SPACE_XS + SPACE_2XS))
        .bottom(-(SPACE_XS + SPACE_2XS))
        .size(MINI_BADGE + SPACE_XS)
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(palette.raised)
        .child(browser_icon(named.badge.clone(), MINI_BADGE, palette));
    tipped(
        div()
            .id(SharedString::from(owner.clone()))
            .relative()
            .flex_shrink_0()
            .size(MINI_AVATAR)
            .role(Role::Image)
            .aria_label(named.browser.clone())
            .child(mini_face(named.face.clone()))
            .child(badge),
        &owner,
        named.browser.clone(),
        None,
        draw.tip,
    )
    .into_any_element()
}

fn names(facts: &Facts<'_>, draw: &Draw<'_>, cx: &Context<Picker>) -> AnyElement {
    let palette = draw.palette;
    let mut rows: Vec<AnyElement> = facts
        .names
        .iter()
        .enumerate()
        .map(|(index, named)| {
            let profile = named.profile.clone();
            let local = div()
                .id(SharedString::from(format!("local-name-{index}")))
                .w(LOCAL_NAME)
                .flex_shrink_0()
                .truncate()
                .child(named.local.clone());
            let local = if named.local_cut {
                let owner = format!("local-name-{index}");
                tipped(local, &owner, named.local.clone(), None, draw.tip).into_any_element()
            } else {
                local.into_any_element()
            };
            let owner = format!("own-name-{index}");
            row(false)
                .child(named_disc(named, index, draw))
                .child(local)
                .child(
                    Icon::new(IconName::ArrowRight)
                        .size(ICON)
                        .text_color(palette.secondary),
                )
                .child(tipped(
                    div()
                        .id(SharedString::from(owner.clone()))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(named.own.clone()),
                    &owner,
                    format!("“{}” in {}", named.own, named.browser),
                    None,
                    draw.tip,
                ))
                .child(icon_button(
                    name_trash(index),
                    IconName::Trash,
                    format!(
                        "Use the browser’s name, “{}”, in {}",
                        named.own, named.browser
                    ),
                    true,
                    draw,
                    clicked(cx, move |picker, window, cx| {
                        picker.drop_name(&profile, window, cx);
                    }),
                ))
                .into_any_element()
        })
        .collect();
    if rows.is_empty() {
        rows.push(quiet_line(
            format!(
                "No profile has a name of its own. Rename one from its menu ({}).",
                facts.menu_cap
            ),
            palette,
        ));
    }
    group(
        "Profiles with a name of your own",
        None,
        with_refusal(boxed(rows, palette), Group::Names, facts, draw),
        palette,
    )
}

fn data(
    facts: &Facts<'_>,
    draw: &Draw<'_>,
    window: &mut Window,
    cx: &mut Context<Picker>,
) -> AnyElement {
    let palette = draw.palette;
    let at = path_at("data-folder-path", window, cx);
    let line = facts.data_folder.as_ref().map_or_else(
        || quiet_line(facts.unknown_folder.clone(), palette),
        |(shown, whole)| {
            let measured = at.clone();
            let below = (shown != whole).then(|| {
                path_tip(
                    "data-folder-path",
                    whole,
                    *at.read(cx),
                    &facts.mono,
                    Side::Above,
                )
            });
            let path = div()
                .id("data-folder-path")
                .on_prepaint(move |over, window, cx| remember(&measured, over, window, cx))
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .font_family(facts.mono.clone())
                .text_size(SMALL)
                .line_height(LINE)
                .child(shown.clone());
            row(false)
                .map(|this| {
                    if shown == whole {
                        this.child(path)
                    } else {
                        this.child(tipped_path(
                            path,
                            "data-folder-path",
                            whole.clone(),
                            &facts.mono,
                            draw.tip,
                        ))
                    }
                })
                .child(IconButton {
                    with: below,
                    ..icon_button(
                        OPEN_DATA_FOLDER,
                        IconName::FolderOpen,
                        "Open the data folder",
                        false,
                        draw,
                        clicked(cx, |picker, _, cx| picker.open_data_folder(cx)),
                    )
                })
                .into_any_element()
        },
    );
    group(
        "Where the data is kept",
        None,
        with_refusal(boxed(vec![line], palette), Group::Data, facts, draw),
        palette,
    )
}
