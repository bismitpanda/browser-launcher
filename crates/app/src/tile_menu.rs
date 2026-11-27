use std::rc::Rc;

use browser_launcher_core::catalog::ProfileId;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, Role, ScrollHandle, StatefulInteractiveElement, Styled, Toggled, Window,
    anchored, deferred, div, point,
};

use crate::action::{Cursor, Line, Spot, sublines};
use crate::caps::{bare, face};
use crate::footer::MORE;
use crate::metrics::{
    HAIRLINE, ICON, MENU_ROW, MENU_WIDTH, POPOVER_RADIUS, RADIUS, SMALL, SPACE_L, SPACE_M,
    SPACE_XS, TEXT,
};
use crate::palette::Palette;

const LAYER: usize = 2;

pub enum MenuEvent {
    Hover(Spot),
    Choose(Spot),
    Dismiss,
}

pub type OnMenu = Rc<dyn Fn(&MenuEvent, &mut Window, &mut App)>;

pub struct TileMenu {
    pub profile: ProfileId,
    pub at: Point<Pixels>,
    pub lines: Vec<Line>,
    pub cursor: Cursor,
    pub leftward: bool,
    pub scroll: ScrollHandle,
}

pub fn menu_layer(
    menu: &TileMenu,
    sub_width: Pixels,
    room: Bounds<Pixels>,
    palette: &Palette,
    on: &OnMenu,
    cx: &App,
) -> AnyElement {
    let across = |at: Pixels, length: Pixels| {
        at.min(room.right() - SPACE_M - length)
            .max(room.left() + SPACE_M)
    };
    let down = |at: Pixels, length: Pixels| {
        at.min(room.bottom() - SPACE_M - length)
            .max(room.top() + SPACE_M)
    };
    let main_left = across(menu.at.x, MENU_WIDTH);
    let main_top = down(menu.at.y, height_of(&menu.lines));
    let opens_left =
        menu.leftward || main_left + MENU_WIDTH + SPACE_XS + sub_width > room.right() - SPACE_M;
    let submenu = menu.cursor.sub.map(|highlighted| {
        let lines = sublines(&menu.lines, menu.cursor.row);
        let wanted = main_top + offset_of(&menu.lines, menu.cursor.row) - SPACE_XS;
        let tall = height_of(lines).min(room.size.height - SPACE_M * 2.);
        let top = down(wanted, tall) - main_top;
        let beside = if opens_left {
            main_left - SPACE_XS - sub_width
        } else {
            main_left + MENU_WIDTH + SPACE_XS
        };
        let title = match menu.lines.get(menu.cursor.row) {
            Some(Line::Submenu { label, .. }) => label.clone(),
            _ => String::new(),
        };
        panel(sub_width, palette)
            .p_0()
            .absolute()
            .top(top)
            .left(across(beside, sub_width) - main_left)
            .h(tall)
            .child(
                v_flex()
                    .id("tile-submenu")
                    .role(Role::Menu)
                    .aria_label(title)
                    .size_full()
                    .p(SPACE_XS)
                    .overflow_y_scroll()
                    .track_scroll(&menu.scroll)
                    .children(rows(
                        lines,
                        (Some(highlighted), false),
                        Spot::Sub,
                        palette,
                        on,
                        cx,
                    )),
            )
            .vertical_scrollbar(&menu.scroll)
            .into_any_element()
    });
    let main = panel(MENU_WIDTH, palette)
        .id("tile-menu")
        .role(Role::Menu)
        .aria_label(MORE)
        .relative()
        .children(rows(
            &menu.lines,
            (Some(menu.cursor.row), menu.cursor.sub.is_some()),
            Spot::Main,
            palette,
            on,
            cx,
        ))
        .children(submenu);
    let dismiss = Rc::clone(on);
    let dismiss_right = Rc::clone(on);
    deferred(
        anchored().position(room.origin).child(
            div()
                .id("tile-menu-layer")
                .w(room.size.width)
                .h(room.size.height)
                .block_mouse_except_scroll()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    dismiss(&MenuEvent::Dismiss, window, cx);
                })
                .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    dismiss_right(&MenuEvent::Dismiss, window, cx);
                })
                .child(anchored().position(point(main_left, main_top)).child(main)),
        ),
    )
    .with_priority(LAYER)
    .into_any_element()
}

fn panel(width: Pixels, palette: &Palette) -> Div {
    let mut shadow = palette.shadow();
    shadow.insert(0, palette.outline());
    v_flex()
        .w(width)
        .p(SPACE_XS)
        .rounded(POPOVER_RADIUS)
        .bg(palette.raised)
        .shadow(shadow)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
}

fn offset_of(lines: &[Line], row: usize) -> Pixels {
    lines.iter().take(row).fold(SPACE_XS, |offset, line| {
        offset
            + if line.is_separator() {
                SPACE_XS * 2. + HAIRLINE
            } else {
                MENU_ROW
            }
    })
}

fn height_of(lines: &[Line]) -> Pixels {
    offset_of(lines, lines.len()) + SPACE_XS
}

fn rows(
    lines: &[Line],
    (highlighted, sub_open): (Option<usize>, bool),
    spot: fn(usize) -> Spot,
    palette: &Palette,
    on: &OnMenu,
    cx: &App,
) -> Vec<AnyElement> {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let (label, icon, hint, checked, opens) = match line {
                Line::Separator => {
                    return div()
                        .flex_shrink_0()
                        .h(HAIRLINE)
                        .my(SPACE_XS)
                        .mx(SPACE_M)
                        .bg(palette.line_popover)
                        .into_any_element();
                }
                Line::Item(item) => (&item.label, item.icon, item.hint, item.checked, false),
                Line::Submenu {
                    label, icon, hint, ..
                } => (label, *icon, *hint, false, true),
            };
            let lit = highlighted == Some(index);
            let (hovered, chosen) = (Rc::clone(on), Rc::clone(on));
            let at = spot(index);
            let icon_colour = if lit { palette.text } else { palette.secondary };
            let role = match at {
                Spot::Main(_) => Role::MenuItem,
                Spot::Sub(_) => Role::MenuItemRadio,
            };
            h_flex()
                .id(match at {
                    Spot::Main(row) => ("tile-menu-main", row),
                    Spot::Sub(row) => ("tile-menu-sub", row),
                })
                .role(role)
                .aria_label(label.clone())
                .when(role == Role::MenuItemRadio, |this| {
                    this.aria_toggled(if checked {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                })
                .when(opens, |this| this.aria_expanded(lit && sub_open))
                .flex_shrink_0()
                .h(MENU_ROW)
                .pl(SPACE_L)
                .pr(SPACE_M)
                .gap(SPACE_L)
                .rounded(RADIUS)
                .text_size(TEXT)
                .text_color(palette.text)
                .when(lit, |this| this.bg(palette.hover_popover))
                .on_hover(move |entered, window, cx| {
                    if *entered {
                        hovered(&MenuEvent::Hover(at), window, cx);
                    }
                })
                .on_click(move |_, window, cx| chosen(&MenuEvent::Choose(at), window, cx))
                .child(Icon::new(icon).size(ICON).text_color(icon_colour))
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .child(
                    h_flex()
                        .gap(SPACE_XS)
                        .text_size(SMALL)
                        .text_color(palette.secondary)
                        .when_some(hint, |this, hint| this.child(bare(face(hint, cx))))
                        .when(checked, |this| {
                            this.child(Icon::new(IconName::Check).size(ICON))
                        })
                        .when(opens, |this| {
                            this.child(Icon::new(IconName::ChevronRight).size(ICON))
                        }),
                )
                .into_any_element()
        })
        .collect()
}

pub fn widest_row(menu: &TileMenu, measure: impl Fn(&str) -> Pixels) -> Pixels {
    sublines(&menu.lines, submenu_row(&menu.lines))
        .iter()
        .filter_map(|line| match line {
            Line::Item(item) => Some(measure(&item.label)),
            _ => None,
        })
        .fold(Pixels::ZERO, Pixels::max)
        + SPACE_XS * 2.
        + SPACE_L * 3.
        + ICON * 2.
        + SPACE_M
}

fn submenu_row(lines: &[Line]) -> usize {
    lines
        .iter()
        .position(|line| matches!(line, Line::Submenu { .. }))
        .unwrap_or_default()
}
