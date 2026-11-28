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
    AVATAR_TOP, DIGIT, INITIALS_LINE, LINE, NAME_LINE, RADIUS_XS, RING, SMALL, SPACE_M, SPACE_XS,
    TEXT, TILE_RADIUS, Tiles,
};
use crate::name::{Fit, NameLines, lay_out};
use crate::palette::{Palette, Swatch};

const NAME_LINES: usize = 2;

const GROUP: &str = "tile";
const PINNED: &str = "Pinned";

#[derive(Clone)]
pub enum Face {
    Picture(Arc<RenderImage>),
    Initials { letters: String, colours: Swatch },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileSize {
    pub width: Pixels,
    pub tiles: Tiles,
}

pub struct Look {
    pub cell: TileSize,
    pub label: String,
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
    pub digit: Option<usize>,
    pub key: Option<String>,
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
        cell,
        label,
        face,
        badge,
        digit,
        key,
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
        .when(pinned, |this| {
            this.aria_description(
                key.map_or_else(|| PINNED.to_owned(), |key| format!("{PINNED}, {key}")),
            )
        })
        .relative()
        .flex_shrink_0()
        .w(cell.width)
        .h(cell.tiles.height)
        .rounded(TILE_RADIUS)
        .bg(ground)
        .when(!selected, |this| this.hover(move |style| style.bg(hover)))
        .on_click(handlers.open)
        .on_mouse_down(MouseButton::Right, handlers.menu)
        .on_hover(handlers.hover)
        .on_prepaint(handlers.bounds)
        .child(likeness(
            Likeness {
                cell,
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
    pub cell: TileSize,
    pub face: Face,
    pub badge: Option<Arc<RenderImage>>,
    pub ground: Ground,
    pub mark: Mark,
    pub name: Name,
}

pub fn likeness(likeness: Likeness, palette: &Palette) -> gpui_kit::Div {
    let Likeness {
        cell,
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
        .w(cell.width)
        .h(cell.tiles.height)
        .child(avatar(
            cell,
            (face, badge),
            ground,
            mark == Mark::Badge,
            palette,
        ))
        .child(name_element(
            name,
            cell.tiles,
            mark == Mark::BeforeName,
            palette,
        ))
}

#[derive(Clone, Copy)]
pub struct Ground {
    pub ground: gpui_kit::Hsla,
    pub selected: bool,
}

fn avatar(
    cell: TileSize,
    (face, badge): (Face, Option<Arc<RenderImage>>),
    ground: Ground,
    work: bool,
    palette: &Palette,
) -> AnyElement {
    let Ground { ground, selected } = ground;
    let tiles = cell.tiles;
    let disc = match face {
        Face::Picture(image) => img(image)
            .size(tiles.disc)
            .rounded_full()
            .into_any_element(),
        Face::Initials { letters, colours } => div()
            .size(tiles.disc)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colours.fill)
            .text_color(colours.ink)
            .text_size(tiles.initials)
            .line_height(INITIALS_LINE)
            .font_weight(FontWeight::MEDIUM)
            .map(|this| {
                if letters.is_empty() {
                    this.child(Icon::new(IconName::User).size(tiles.person))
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
                .size(tiles.badge)
                .text_color(palette.secondary)
                .into_any_element()
        },
        |image| img(image).size(tiles.badge).into_any_element(),
    );
    let offset = tiles.badge_offset();
    let ringed = |top: Pixels| {
        div()
            .absolute()
            .left(offset - RING)
            .top(top)
            .size(tiles.badge + RING * 2.)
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
        .left((cell.width - tiles.disc) / 2.)
        .top(AVATAR_TOP)
        .size(tiles.disc)
        .child(disc)
        .child(ringed(offset - RING).child(icon))
        .when(work, |this| {
            this.child(
                ringed(tiles.disc - offset - tiles.badge - RING).child(
                    div()
                        .size(tiles.badge)
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(palette.secondary)
                        .text_color(ground)
                        .when(!selected, |this| {
                            this.group_hover(GROUP, move |style| style.text_color(hover))
                        })
                        .child(Icon::new(IconName::Building2).size(tiles.mark_glyph)),
                ),
            )
        })
        .into_any_element()
}

// NOTE: the font's line is taller than NAME_LINE, so the clamp skips `line_clamp`'s clip.
fn name_element(name: Name, tiles: Tiles, marked: bool, palette: &Palette) -> impl IntoElement {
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
        .top(tiles.name_top())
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
                            .size(tiles.mark)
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

#[must_use]
pub fn name_room(cell: TileSize, marked: bool) -> Pixels {
    let room = cell.width - SPACE_XS * 2.;
    if marked {
        room - cell.tiles.mark - SPACE_XS
    } else {
        room
    }
}

pub fn name_lines(name: &str, room: Pixels, window: &Window, family: &SharedString) -> NameLines {
    let measure = |text: &str| measure::width(text, TEXT, FontWeight::MEDIUM, family, window);
    let breaks =
        |text: &str| measure::breaks_inside(text, TEXT, FontWeight::MEDIUM, family, window);
    lay_out(name, room, measure, breaks)
}
