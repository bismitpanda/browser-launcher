use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ElementExt, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, Entity, FocusHandle, Focusable, FontWeight, Global,
    Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Toggled, ViewElement, Window, div,
};

use crate::bounded::{Bound, pasting};
use crate::caps::{CapFace, boxed};
use crate::metrics::{
    FIELD, FOCUS_RING, HAIRLINE, ICON, ICON_BUTTON, PRIMARY, RADIUS, RADIUS_M, SMALL, SPACE_2XS,
    SPACE_L, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, TEXT,
};
use crate::palette::Palette;
use crate::tip::{Tip, TipOwner, tip_layer};

pub type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub type OnTip = Rc<dyn Fn(bool, Tip, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain { fill: Hsla },
    Boxed { open: bool },
    Segment { chosen: bool },
}

pub struct IconButton {
    pub id: SharedString,
    pub icon: IconName,
    pub label: SharedString,
    pub key: Option<String>,
    pub look: Look,
    pub danger: bool,
    pub claim: bool,
    pub palette: Palette,
    pub click: OnClick,
    pub tip: OnTip,
    pub with: Option<Tip>,
}

pub struct Held {
    pub focus: FocusHandle,
    pub bounds: Bounds<Pixels>,
}

pub fn held(id: &SharedString, window: &mut Window, cx: &mut App) -> Entity<Held> {
    window.use_keyed_state(id.clone(), cx, |_, cx| Held {
        focus: cx.focus_handle().tab_stop(true),
        bounds: Bounds::default(),
    })
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Shown(pub Option<Bounds<Pixels>>);

impl Global for Shown {}

pub fn shown_when(focused: bool) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    move |bounds, _, cx| {
        if focused {
            cx.set_global(Shown(Some(bounds)));
        }
    }
}

pub fn tab_stop(id: &SharedString, window: &mut Window, cx: &mut App) -> FocusHandle {
    held(id, window, cx).read(cx).focus.clone()
}

#[must_use]
pub fn keyed(focus: &FocusHandle, window: &Window) -> bool {
    focus.is_focused(window) && window.last_input_was_keyboard()
}

// NOTE: a pointer press on a grid control leaves the focus in the search field; Tab still reaches it.
pub fn press_keeps_focus<E: InteractiveElement>(element: E) -> E {
    element.capture_any_mouse_down(|_, window, _| window.prevent_default())
}

pub fn ring(radius: Pixels, gap: Pixels, palette: &Palette) -> Div {
    let out = gap + FOCUS_RING;
    div()
        .absolute()
        .top(-out)
        .left(-out)
        .right(-out)
        .bottom(-out)
        .rounded(radius + out)
        .border(FOCUS_RING)
        .border_color(palette.accent)
}

impl IntoElement for IconButton {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            icon,
            label,
            key,
            look,
            danger,
            claim,
            palette,
            click,
            tip,
            with,
        } = self;
        let state = held(&id, window, cx);
        let (focus, over) = {
            let held = state.read(cx);
            (held.focus.clone(), held.bounds)
        };
        if claim {
            let claimed = focus.clone();
            window.defer(cx, move |window, cx| claimed.focus(window, cx));
        }
        let keyed = keyed(&focus, window);
        let mut shown = Tip::above(TipOwner::Button(id.clone()), label.clone(), over);
        shown.key = key;
        let stress = if danger { palette.error } else { palette.text };
        let radius = if matches!(look, Look::Segment { .. }) {
            RADIUS_M
        } else {
            RADIUS
        };
        let gap = if matches!(look, Look::Boxed { .. } | Look::Segment { chosen: true }) {
            HAIRLINE
        } else {
            Pixels::ZERO
        };
        let hovering = state.clone();
        let measuring = state;
        let hover_tip = shown.clone();
        div()
            .id(id)
            .track_focus(&focus)
            .relative()
            .size(ICON_BUTTON)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .aria_label(label)
            .map(|this| match look {
                Look::Plain { fill } => this
                    .role(Role::Button)
                    .rounded(RADIUS)
                    .text_color(palette.secondary)
                    .hover(move |style| style.bg(fill).text_color(stress)),
                Look::Boxed { open } => {
                    let fill = palette.hover_popover;
                    this.role(Role::Button)
                        .rounded(RADIUS)
                        .border_1()
                        .border_color(palette.edge)
                        .bg(if open { fill } else { palette.raised })
                        .text_color(palette.text)
                        .hover(move |style| style.bg(fill))
                }
                Look::Segment { chosen } => {
                    let text = palette.text;
                    this.role(Role::RadioButton)
                        .aria_toggled(if chosen {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .rounded(RADIUS_M)
                        .when(chosen, |this| {
                            this.bg(palette.thumb)
                                .text_color(text)
                                .shadow(vec![palette.outline()])
                        })
                        .when(!chosen, |this| {
                            this.text_color(palette.secondary)
                                .hover(move |style| style.text_color(text))
                        })
                }
            })
            .when(keyed, |this| {
                this.text_color(stress).child(ring(radius, gap, &palette))
            })
            .on_click(move |event, window, cx| click(event, window, cx))
            .on_hover(move |hovered, window, cx| {
                let mut shown = hover_tip.clone();
                shown.over = hovering.read(cx).bounds;
                tip(*hovered, shown, window, cx);
            })
            .on_prepaint(move |bounds, window, cx| {
                measuring.update(cx, |held, _| held.bounds = bounds);
                shown_when(keyed)(bounds, window, cx);
            })
            .child(Icon::new(icon).size(ICON))
            .when(keyed, |this| {
                let keyed_tip = match with {
                    Some(mut with) => {
                        with.text = format!("{}\n{}", shown.text, with.text).into();
                        with
                    }
                    None => shown,
                };
                this.child(tip_layer(&keyed_tip, &palette, window, cx))
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Edge,
    Primary,
    PrimarySmall,
}

pub struct TextButton {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub cap: Option<String>,
    pub tone: Tone,
    pub scrolls: bool,
    pub claim: bool,
    pub palette: Palette,
    pub click: OnClick,
}

impl IntoElement for TextButton {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for TextButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            label,
            icon,
            cap,
            tone,
            scrolls,
            claim,
            palette,
            click,
        } = self;
        let focus = tab_stop(&id, window, cx);
        if claim {
            let claimed = focus.clone();
            window.defer(cx, move |window, cx| claimed.focus(window, cx));
        }
        let keyed = keyed(&focus, window);
        let gap = match tone {
            Tone::Quiet => Pixels::ZERO,
            Tone::Edge => HAIRLINE,
            Tone::Primary | Tone::PrimarySmall => FOCUS_RING,
        };
        let (hover, icon_colour) = match tone {
            Tone::Quiet | Tone::Edge => (palette.hover, palette.secondary),
            Tone::Primary | Tone::PrimarySmall => (palette.accent.opacity(0.9), palette.on_accent),
        };
        h_flex()
            .id(id)
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(label.clone())
            .relative()
            .flex_shrink_0()
            .rounded(RADIUS)
            .text_size(TEXT)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .map(|this| match tone {
                Tone::Quiet => this
                    .h(ICON_BUTTON)
                    .pl(SPACE_S)
                    .pr(SPACE_XS)
                    .gap(SPACE_XS)
                    .text_color(palette.text),
                Tone::Edge => this
                    .h(ICON_BUTTON)
                    .px(SPACE_XL)
                    .gap(SPACE_M)
                    .bg(palette.raised)
                    .border_1()
                    .border_color(palette.edge)
                    .text_color(palette.text),
                Tone::Primary => this
                    .h(PRIMARY)
                    .px(SPACE_XL + SPACE_XS)
                    .gap(SPACE_M)
                    .bg(palette.accent)
                    .text_color(palette.on_accent),
                Tone::PrimarySmall => this
                    .h(ICON_BUTTON)
                    .px(SPACE_XL + SPACE_2XS)
                    .gap(SPACE_M)
                    .bg(palette.accent)
                    .text_color(palette.on_accent),
            })
            .hover(move |style| style.bg(hover))
            .when(keyed, |this| this.child(ring(RADIUS, gap, &palette)))
            .on_prepaint(shown_when(keyed && scrolls))
            .on_click(move |event, window, cx| click(event, window, cx))
            .when_some(icon, |this, icon| {
                this.child(Icon::new(icon).size(ICON).text_color(icon_colour))
            })
            .child(label)
            .when_some(cap, |this, cap| {
                this.child(
                    div()
                        .ml(SPACE_XS)
                        .child(boxed(CapFace::Text(cap), &palette)),
                )
            })
    }
}

pub struct Field<'a> {
    pub state: &'a Entity<InputState>,
    pub paste: Option<Bound>,
    pub label: &'static str,
    pub placeholder: &'static str,
    pub mono: Option<SharedString>,
    pub ringed: bool,
    pub lead: Option<AnyElement>,
    pub trail: Option<AnyElement>,
    pub cut: Option<AnyElement>,
}

pub fn field(field: Field<'_>, palette: &Palette, window: &Window, cx: &App) -> Div {
    let Field {
        state,
        paste,
        label,
        placeholder,
        mono,
        ringed,
        lead,
        trail,
        cut,
    } = field;
    let input = state.read(cx);
    let focused = input.focus_handle(cx).is_focused(window);
    let keyed = focused && ringed;
    let empty = input.value().is_empty();
    let size = if mono.is_some() { SMALL } else { TEXT };
    h_flex()
        .flex_1()
        .min_w_0()
        .h(FIELD)
        .px(SPACE_L)
        .relative()
        .rounded(RADIUS)
        .bg(palette.window)
        .border_1()
        .border_color(palette.edge)
        .when(keyed, |this| this.child(ring(RADIUS, HAIRLINE, palette)))
        .on_prepaint(shown_when(keyed))
        .when_some(lead, |this, lead| this.gap(SPACE_M).child(lead))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    Input::new(state)
                        .appearance(false)
                        .size_full()
                        .px_0()
                        .text_size(size)
                        .when_some(mono.clone(), Styled::font_family)
                        .when_some(paste, |input, paste| input.on_paste(pasting(state, paste)))
                        .when(cut.is_some(), |input| input.opacity(0.))
                        .aria_label(label),
                )
                .when_some(cut, |this, cut| {
                    this.child(
                        h_flex()
                            .absolute()
                            .inset_0()
                            .text_size(size)
                            .text_color(palette.text)
                            .child(cut),
                    )
                })
                .when(empty, |this| {
                    this.child(
                        h_flex()
                            .absolute()
                            .inset_0()
                            .when(focused, |this| this.pl(SPACE_M - HAIRLINE))
                            .text_size(size)
                            .when_some(mono, Styled::font_family)
                            .text_color(palette.secondary)
                            .child(placeholder),
                    )
                }),
        )
        .when_some(trail, |this, trail| this.pr(SPACE_XS).child(trail))
}
