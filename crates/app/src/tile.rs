use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::{ElementExt, Icon, IconName};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FontWeight, HighlightStyle, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, RenderImage, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledText, Window, div, img,
};

use crate::mark::Mark;
use crate::measure;
use crate::metrics::{
    AVATAR, AVATAR_LEFT, BADGE, BADGE_OFFSET, DIGIT, INITIALS, INITIALS_LINE, LINE, MARK,
    MARK_GLYPH, NAME_LINE, NAME_TOP, RADIUS_XS, RING, SMALL, SPACE_M, SPACE_XS, TEXT, TILE_HEIGHT,
    TILE_RADIUS, TILE_WIDTH,
};
use crate::name::{Fit, NameLines, lay_out};
use crate::palette::{Palette, Swatch};

const PERSON: gpui_kit::Pixels = gpui_kit::px(46.);

const NAME_LINES: usize = 2;

const GROUP: &str = "tile";
const PINNED: &str = "Pinned";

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
    pub pinned: bool,
    pub mark: Mark,
    pub name: Name,
}

pub struct Name {
    pub text: String,
    pub emphasis: Vec<Range<usize>>,
    pub matching: bool,
    pub stand_in: bool,
    pub fit: Fit,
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
        pinned,
        mark,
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
        .aria_selected(selected)
        .when(pinned, |this| this.aria_description(PINNED))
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
        .child(likeness(
            Likeness {
                face,
                badge,
                ground: Ground { ground, selected },
                mark,
                name,
            },
            palette,
        ))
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

pub struct Likeness {
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
    pub ground: Ground,
    pub mark: Mark,
    pub name: Name,
}

pub fn likeness(likeness: Likeness, palette: &Palette) -> gpui_kit::Div {
    let Likeness {
        face,
        badge,
        ground,
        mark,
        name,
    } = likeness;
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(TILE_WIDTH)
        .h(TILE_HEIGHT)
        .child(avatar(face, badge, ground, mark == Mark::Badge, palette))
        .child(name_element(name, mark == Mark::BeforeName, palette))
}

#[derive(Clone, Copy)]
pub struct Ground {
    pub ground: gpui_kit::Hsla,
    pub selected: bool,
}

fn avatar(
    face: Face,
    badge: Option<Arc<RenderImage>>,
    ground: Ground,
    work: bool,
    palette: &Palette,
) -> AnyElement {
    let Ground { ground, selected } = ground;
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
            .map(|this| {
                if letters.is_empty() {
                    this.child(Icon::new(IconName::User).size(PERSON))
                } else {
                    this.child(letters)
                }
            })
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
    let ringed = |top: gpui_kit::Pixels| {
        div()
            .absolute()
            .left(BADGE_OFFSET - RING)
            .top(top)
            .size(BADGE + RING * 2.)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(ground)
            .when(!selected, |this| {
                this.group_hover(GROUP, move |style| style.bg(hover))
            })
    };
    div()
        .absolute()
        .left(AVATAR_LEFT)
        .top(SPACE_M)
        .size(AVATAR)
        .child(disc)
        .child(ringed(BADGE_OFFSET - RING).child(icon))
        .when(work, |this| {
            this.child(
                ringed(AVATAR - BADGE_OFFSET - BADGE - RING).child(
                    div()
                        .size(BADGE)
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(palette.secondary)
                        .text_color(ground)
                        .when(!selected, |this| {
                            this.group_hover(GROUP, move |style| style.text_color(hover))
                        })
                        .child(Icon::new(IconName::Building2).size(MARK_GLYPH)),
                ),
            )
        })
        .into_any_element()
}

// NOTE: the font's line is taller than NAME_LINE, so the clamp skips `line_clamp`'s clip.
fn name_element(name: Name, marked: bool, palette: &Palette) -> impl IntoElement {
    let Name {
        text,
        emphasis,
        matching,
        stand_in,
        fit,
    } = name;
    let base = if matching || stand_in {
        palette.secondary
    } else {
        palette.text
    };
    let emphasised = HighlightStyle {
        color: Some(palette.text),
        ..HighlightStyle::default()
    };
    let styled = |line: &str, from: usize| {
        let end = from + line.len();
        StyledText::new(SharedString::from(line.to_owned())).with_highlights(
            emphasis
                .iter()
                .filter(|range| range.start < end && range.end > from)
                .map(|range| {
                    (
                        range.start.max(from) - from..range.end.min(end) - from,
                        emphasised,
                    )
                }),
        )
    };
    let placed = div()
        .absolute()
        .left(SPACE_XS)
        .right(SPACE_XS)
        .top(NAME_TOP)
        .text_center()
        .text_size(TEXT)
        .line_height(NAME_LINE)
        .font_weight(FontWeight::MEDIUM)
        .text_color(base);
    if marked {
        let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
        let second = first.len() + 1;
        return placed
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .max_w_full()
                    .child(
                        Icon::new(IconName::Building2)
                            .size(MARK)
                            .flex_shrink_0()
                            .text_color(palette.secondary),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_x_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(styled(first, 0)),
                    ),
            )
            .when(!rest.is_empty(), |this| {
                this.child(
                    div()
                        .max_w_full()
                        .overflow_x_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(styled(rest, second)),
                )
            })
            .into_any_element();
    }
    if fit == Fit::CutOnOneLine {
        return placed
            .whitespace_nowrap()
            .overflow_x_hidden()
            .text_ellipsis()
            .child(styled(&text, 0))
            .into_any_element();
    }
    let unbroken = fit == Fit::Cut && !text.contains('\n');
    placed
        .map(|mut this| {
            this.text_style().line_clamp = Some(NAME_LINES);
            this
        })
        .when(unbroken, Styled::text_ellipsis)
        .child(styled(&text, 0))
        .into_any_element()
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

pub fn name_lines(name: &str, marked: bool, window: &Window, family: &SharedString) -> NameLines {
    let measure = |text: &str| measure::width(text, TEXT, FontWeight::MEDIUM, family, window);
    let breaks =
        |text: &str| measure::breaks_inside(text, TEXT, FontWeight::MEDIUM, family, window);
    let room = TILE_WIDTH - SPACE_XS * 2.;
    lay_out(
        name,
        if marked { room - MARK - SPACE_XS } else { room },
        measure,
        breaks,
    )
}
