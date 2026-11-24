use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::{ElementExt as _, Icon, IconName};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FontWeight, HighlightStyle,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    RenderImage, Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    StyledText, TextRun, Window, div, font, img,
};

use crate::metrics::{
    AVATAR, AVATAR_LEFT, BADGE, BADGE_OFFSET, DIGIT, INITIALS, INITIALS_LINE, LINE, NAME_LINE,
    NAME_TOP, RADIUS_XS, RING, SMALL, SPACE_M, SPACE_XS, TEXT, TILE_HEIGHT, TILE_RADIUS,
    TILE_WIDTH,
};
use crate::name::{NameLines, lay_out};
use crate::palette::{Palette, Swatch};

const NAME_LINES: usize = 2;

const GROUP: &str = "tile";

#[derive(Clone)]
pub enum Face {
    Picture(Arc<RenderImage>),
    Initials { letters: String, colours: Swatch },
}

pub struct Look {
    pub label: String,
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
    pub digit: Option<usize>,
    pub selected: bool,
    pub name: Name,
}

pub struct Name {
    pub text: String,
    pub emphasis: Vec<Range<usize>>,
    pub matching: bool,
}

pub struct Handlers<O, M, H, B> {
    pub open: O,
    pub menu: M,
    pub hover: H,
    pub bounds: B,
}

pub fn tile<O, M, H, B>(
    id: impl Into<ElementId>,
    look: Look,
    palette: &Palette,
    handlers: Handlers<O, M, H, B>,
) -> Stateful<gpui_kit::Div>
where
    O: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    M: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    H: Fn(&bool, &mut Window, &mut App) + 'static,
    B: FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
{
    let Look {
        label,
        face,
        badge,
        digit,
        selected,
        name,
    } = look;
    let ground = if selected {
        palette.selected
    } else {
        palette.window
    };
    let hover = palette.hover;
    div()
        .id(id)
        .group(GROUP)
        .role(Role::Button)
        .aria_label(label)
        .relative()
        .flex_shrink_0()
        .w(TILE_WIDTH)
        .h(TILE_HEIGHT)
        .rounded(TILE_RADIUS)
        .bg(ground)
        .when(!selected, |this| this.hover(move |style| style.bg(hover)))
        .on_click(handlers.open)
        .on_mouse_down(MouseButton::Right, handlers.menu)
        .on_hover(handlers.hover)
        .on_prepaint(handlers.bounds)
        .child(avatar(face, badge, ground, selected, palette))
        .child(name_element(name, palette))
        .when_some(digit, |this, digit| {
            this.child(digit_cap(digit, selected, palette))
        })
        .when(selected, |this| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(TILE_RADIUS)
                    .border(RING)
                    .border_color(palette.accent),
            )
        })
}

fn avatar(
    face: Face,
    badge: Option<Arc<RenderImage>>,
    ground: gpui_kit::Hsla,
    selected: bool,
    palette: &Palette,
) -> AnyElement {
    let disc = match face {
        Face::Picture(image) => img(image).size(AVATAR).rounded_full().into_any_element(),
        Face::Initials { letters, colours } => div()
            .size(AVATAR)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colours.fill)
            .text_color(colours.ink)
            .text_size(INITIALS)
            .line_height(INITIALS_LINE)
            .font_weight(FontWeight::MEDIUM)
            .child(letters)
            .into_any_element(),
    };
    let hover = palette.hover;
    let icon = badge.map_or_else(
        || {
            Icon::new(IconName::Globe)
                .size(BADGE)
                .text_color(palette.secondary)
                .into_any_element()
        },
        |image| img(image).size(BADGE).into_any_element(),
    );
    div()
        .absolute()
        .left(AVATAR_LEFT)
        .top(SPACE_M)
        .size(AVATAR)
        .child(disc)
        .child(
            div()
                .absolute()
                .left(BADGE_OFFSET - RING)
                .top(BADGE_OFFSET - RING)
                .size(BADGE + RING * 2.)
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(ground)
                .when(!selected, |this| {
                    this.group_hover(GROUP, move |style| style.bg(hover))
                })
                .child(icon),
        )
        .into_any_element()
}

// NOTE: the font's line is taller than NAME_LINE, so the clamp skips `line_clamp`'s clip.
fn name_element(name: Name, palette: &Palette) -> impl IntoElement {
    let Name {
        text,
        emphasis,
        matching,
    } = name;
    let base = if matching {
        palette.secondary
    } else {
        palette.text
    };
    let emphasised = HighlightStyle {
        color: Some(palette.text),
        ..HighlightStyle::default()
    };
    div()
        .absolute()
        .left(SPACE_XS)
        .right(SPACE_XS)
        .top(NAME_TOP)
        .text_center()
        .text_size(TEXT)
        .line_height(NAME_LINE)
        .font_weight(FontWeight::MEDIUM)
        .text_color(base)
        .map(|mut this| {
            this.text_style().line_clamp = Some(NAME_LINES);
            this
        })
        .text_ellipsis()
        .child(
            StyledText::new(SharedString::from(text))
                .with_highlights(emphasis.into_iter().map(|range| (range, emphasised))),
        )
}

fn digit_cap(digit: usize, selected: bool, palette: &Palette) -> impl IntoElement {
    let (fill, colour) = if selected {
        (palette.cap_selected, palette.text)
    } else {
        (palette.cap, palette.secondary)
    };
    div()
        .absolute()
        .left(SPACE_M)
        .top(SPACE_M)
        .min_w(DIGIT)
        .h(DIGIT)
        .px(SPACE_XS)
        .rounded(RADIUS_XS)
        .flex()
        .items_center()
        .justify_center()
        .bg(fill)
        .text_color(colour)
        .text_size(SMALL)
        .line_height(LINE)
        .font_weight(FontWeight::MEDIUM)
        .child(digit.to_string())
}

pub fn name_lines(name: &str, window: &Window, family: &SharedString) -> NameLines {
    let measure = |text: &str| {
        let run = TextRun {
            len: text.len(),
            font: gpui_kit::Font {
                weight: FontWeight::MEDIUM,
                ..font(family.clone())
            },
            color: gpui_kit::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(SharedString::from(text.to_owned()), TEXT, &[run], None)
            .width()
    };
    lay_out(name, TILE_WIDTH - SPACE_XS * 2., measure)
}
