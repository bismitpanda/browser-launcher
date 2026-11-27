use std::time::Duration;

use browser_launcher_core::launch::Link;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ElementExt, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Bounds, BoxShadow, ClickEvent, FocusHandle,
    FontWeight, HighlightStyle, InteractiveElement, IntoElement, ParentElement, Pixels, Role,
    SharedString, StatefulInteractiveElement, Styled, StyledText, Toggled, Transformation, Window,
    div, point, radians,
};

use crate::address::{Address, fitted, fitted_middle};
use crate::controls::{press_keeps_focus, ring};
use crate::message::{Lines, Message, Slot, card_lines};
use crate::metrics::{
    CARD, CARD_GAP, CARD_INSET, CARD_INSET_BESIDE_BUTTON, CARD_RADIUS, CHECK_EDGE, CHECK_GAP,
    CHECK_INSET, CHECK_MARK, FOCUS_RING, GUTTER, ICON, ICON_BUTTON, LINE, RADIUS, RADIUS_XS,
    SPACE_L, SPACE_S, TEXT,
};
use crate::palette::Palette;
use crate::{measure, placement};

pub const ALWAYS_USE: &str = "Always use this profile";
pub const DISMISS: &str = "Dismiss";
const OPEN_LINK: &str = "Choose a profile to open";
const TURN_AT_REST: f32 = std::f32::consts::FRAC_PI_6;
const CARD_LINES: usize = 2;

pub enum Content {
    Link { address: Address, always: bool },
    Text(Message),
}

pub struct CardLook {
    pub index: usize,
    pub slot: Slot,
    pub content: Content,
    pub lines: Lines,
}

pub type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
pub type OnHover = Box<dyn Fn(&bool, &mut Window, &mut App)>;
pub type OnBounds = Box<dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App)>;

pub struct Check {
    pub focus: FocusHandle,
    pub keyed: bool,
}

pub struct CardHandlers {
    pub check: Check,
    pub toggle: OnClick,
    pub hover: OnHover,
    pub bounds: OnBounds,
    pub dismiss: Option<AnyElement>,
}

pub fn card(look: CardLook, palette: &Palette, handlers: CardHandlers) -> AnyElement {
    let CardHandlers {
        check,
        toggle,
        hover,
        bounds,
        dismiss,
    } = handlers;
    let error = matches!(look.content, Content::Text(_)) && !look.slot.neutral();
    let wraps = look.lines != Lines::One;
    let name = match &look.content {
        Content::Link { address, .. } => format!(
            "{OPEN_LINK} {}{}{}",
            address.scheme, address.domain, address.rest
        ),
        Content::Text(message) => shown(message),
    };
    let (fill, mark, icon) = match look.content {
        Content::Text(_) if error => (palette.error_band, palette.error, IconName::CircleAlert),
        Content::Text(_) if look.slot == Slot::Reading => {
            (palette.band, palette.secondary, IconName::LoaderCircle)
        }
        Content::Text(_) if look.slot == Slot::Slow => {
            (palette.band, palette.secondary, IconName::Clock)
        }
        Content::Text(_) => (palette.band, palette.secondary, IconName::CircleAlert),
        Content::Link { .. } => (palette.band, palette.secondary, IconName::Link),
    };
    let icon = Icon::new(icon).size(ICON).text_color(mark);
    let icon = if look.slot == Slot::Reading {
        turning(icon)
    } else {
        icon.into_any_element()
    };
    let body = match look.content {
        Content::Link { address, always } => h_flex()
            .flex_1()
            .min_w_0()
            .gap(CARD_GAP)
            .child(address_line(address, palette))
            .child(checkbox(always, &check, palette, toggle))
            .into_any_element(),
        Content::Text(message) => {
            let tells = message.cause.is_some() || look.lines == Lines::Cut;
            div()
                .id(("card-text", look.index))
                .flex_1()
                .min_w_0()
                .map(|this| {
                    if wraps {
                        this.text_ellipsis().map(|mut this| {
                            this.text_style().line_clamp = Some(CARD_LINES);
                            this
                        })
                    } else {
                        this.truncate()
                    }
                })
                .text_color(palette.text)
                .child(lead_and_text(&message, palette))
                .when(tells, |this| this.on_hover(hover).on_prepaint(bounds))
                .into_any_element()
        }
    };
    let dismiss = dismiss.map(|button| {
        div()
            .flex_shrink_0()
            .when(wraps, |this| this.mt(-SPACE_S))
            .child(button)
    });
    h_flex()
        .id(look.slot.id())
        .flex_shrink_0()
        .map(|this| {
            if wraps {
                this.items_start().min_h(CARD).py(SPACE_L)
            } else {
                this.h(CARD)
            }
        })
        .pl(CARD_INSET)
        .pr(right_inset(dismiss.is_some()))
        .gap(CARD_GAP)
        .rounded(CARD_RADIUS)
        .bg(fill)
        .text_size(TEXT)
        .line_height(LINE)
        .role(if error { Role::Alert } else { Role::Status })
        .aria_label(name)
        .child(icon)
        .child(body)
        .children(dismiss)
        .into_any_element()
}

fn turning(icon: Icon) -> AnyElement {
    icon.with_animation(
        "turning",
        Animation::new(Duration::from_secs(1)).repeat(),
        |icon, turned| {
            icon.transform(Transformation::rotate(radians(
                turned.mul_add(std::f32::consts::TAU, TURN_AT_REST),
            )))
        },
    )
    .into_any_element()
}

fn lead_and_text(message: &Message, palette: &Palette) -> StyledText {
    let lead = HighlightStyle {
        color: Some(palette.error),
        font_weight: Some(FontWeight::MEDIUM),
        ..HighlightStyle::default()
    };
    StyledText::new(SharedString::from(shown(message)))
        .with_highlights([(0..message.lead.len(), lead)])
}

fn address_line(address: Address, palette: &Palette) -> impl IntoElement {
    let Address {
        scheme,
        domain,
        rest,
    } = address;
    h_flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(palette.secondary)
        .child(scheme)
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text)
                .child(domain),
        )
        .child(rest)
}

fn checkbox(always: bool, check: &Check, palette: &Palette, toggle: OnClick) -> impl IntoElement {
    let hover = palette.hover;
    let edge = BoxShadow {
        color: palette.secondary,
        offset: point(Pixels::ZERO, Pixels::ZERO),
        blur_radius: Pixels::ZERO,
        spread_radius: CHECK_EDGE,
        inset: true,
    };
    let mark = div()
        .relative()
        .flex_shrink_0()
        .size(ICON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_XS)
        .map(|this| {
            if always {
                this.bg(palette.accent).child(
                    Icon::new(IconName::Check)
                        .size(CHECK_MARK)
                        .text_color(palette.on_accent),
                )
            } else {
                this.shadow(vec![edge])
            }
        })
        .when(check.keyed, |this| {
            this.child(ring(RADIUS_XS, FOCUS_RING, palette))
        });
    press_keeps_focus(h_flex().id("always").track_focus(&check.focus))
        .relative()
        .flex_shrink_0()
        .h(ICON_BUTTON)
        .px(CHECK_INSET)
        .gap(CHECK_GAP)
        .rounded(RADIUS)
        .whitespace_nowrap()
        .text_color(palette.text)
        .role(Role::CheckBox)
        .aria_label(ALWAYS_USE)
        .aria_toggled(if always {
            Toggled::True
        } else {
            Toggled::False
        })
        .hover(move |style| style.bg(hover))
        .on_click(toggle)
        .child(mark)
        .child(ALWAYS_USE)
}

fn shown(message: &Message) -> String {
    let quote = message
        .quote
        .as_ref()
        .map_or_else(String::new, |quote| format!("“{quote}”"));
    if message.lead.is_empty() {
        format!("{quote}{}", message.text)
    } else {
        format!("{} {quote}{}", message.lead, message.text)
    }
}

const fn right_inset(dismissible: bool) -> Pixels {
    if dismissible {
        CARD_INSET_BESIDE_BUTTON
    } else {
        CARD_INSET
    }
}

fn body_room(window: &Window, dismissible: bool) -> Pixels {
    let button = if dismissible {
        CARD_GAP + ICON_BUTTON
    } else {
        Pixels::ZERO
    };
    placement::content(window).size.width
        - GUTTER * 2.
        - CARD_INSET
        - ICON
        - CARD_GAP
        - button
        - right_inset(dismissible)
}

#[must_use]
pub fn text_lines(
    message: &Message,
    dismissible: bool,
    family: &SharedString,
    window: &Window,
) -> Lines {
    card_lines(measure::lines(
        &shown(message),
        message.lead.len(),
        TEXT,
        family,
        body_room(window, dismissible),
        window,
    ))
}

fn width(text: &str, weight: FontWeight, family: &SharedString, window: &Window) -> Pixels {
    measure::width(text, TEXT, weight, family, window)
}

pub fn fitted_address(link: &Link, family: &SharedString, window: &Window) -> Address {
    let measure = |text: &str, weight| width(text, weight, family, window);
    let checkbox = CHECK_INSET * 2. + ICON + CHECK_GAP + measure(ALWAYS_USE, FontWeight::NORMAL);
    fitted(link, body_room(window, true) - CARD_GAP - checkbox, measure)
}

pub fn fitted_message(
    message: Message,
    dismissible: bool,
    family: &SharedString,
    window: &Window,
) -> Message {
    let Some(quote) = message.quote.as_deref() else {
        return message;
    };
    let plain = |text: &str| width(text, FontWeight::NORMAL, family, window);
    let around = width(message.lead, FontWeight::MEDIUM, family, window)
        + plain(&format!(" “”{}", message.text));
    let quote = fitted_middle(quote, body_room(window, dismissible) - around, plain);
    Message {
        quote: Some(quote),
        ..message
    }
}
