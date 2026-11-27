use std::cell::Cell;
use std::rc::Rc;

use browser_launcher_core::session::Filter;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ElementExt, Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Role, ScrollHandle, StatefulInteractiveElement, Styled, Toggled, Window, anchored, deferred,
    div, point,
};

use crate::controls::OnTip;
use crate::filter_row::Entry;
use crate::metrics::{
    FOOTER, ICON, MENU_ROW, MORE_MENU_WIDTH, POPOVER_RADIUS, RADIUS, SPACE_L, SPACE_M, SPACE_XS,
    TEXT,
};
use crate::palette::Palette;
use crate::tip::{Tip, TipOwner};

const LAYER: usize = 2;
const TITLE: &str = "More folders";

pub struct MoreMenu {
    pub cursor: usize,
    pub scroll: ScrollHandle,
    pub lit: Rc<Cell<Bounds<Pixels>>>,
}

#[derive(Clone, Copy)]
pub struct Folded<'a> {
    pub entries: &'a [Entry],
    pub labels: &'a [String],
    pub selected: Filter,
}

#[must_use]
pub fn row_owner(index: usize) -> TipOwner {
    TipOwner::Button(format!("more-folder-{index}").into())
}

pub type OnMore = Rc<dyn Fn(Option<Filter>, &mut Window, &mut App)>;

pub fn more_layer(
    menu: &MoreMenu,
    folded: Folded<'_>,
    below: Bounds<Pixels>,
    room: Bounds<Pixels>,
    palette: &Palette,
    on: &OnMore,
    tip: &OnTip,
) -> AnyElement {
    let Folded {
        entries,
        labels,
        selected,
    } = folded;
    let top = below.bottom() + SPACE_M;
    let left = (below.right() - MORE_MENU_WIDTH).max(room.left() + SPACE_M);
    let tallest = (room.bottom() - FOOTER - SPACE_M - top).max(MENU_ROW + SPACE_XS * 2.);
    let rows = entries
        .iter()
        .zip(labels)
        .enumerate()
        .map(|(index, (entry, shown))| {
            let filter = entry.filter;
            let chosen = filter == selected;
            let lit = index == menu.cursor;
            let pick = Rc::clone(on);
            let cut = *shown != entry.label;
            let bounds = Rc::new(Cell::new(Bounds::default()));
            let (measured, hovered) = (Rc::clone(&bounds), bounds);
            let lit_at = Rc::clone(&menu.lit);
            let whole = Tip::above(row_owner(index), entry.label.clone(), Bounds::default());
            let tip = Rc::clone(tip);
            h_flex()
                .id(("more-folder", index))
                .role(Role::MenuItemRadio)
                .aria_label(entry.label.clone())
                .aria_toggled(if chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .flex_shrink_0()
                .h(MENU_ROW)
                .pl(SPACE_L)
                .pr(SPACE_M)
                .gap(SPACE_L)
                .rounded(RADIUS)
                .text_size(TEXT)
                .text_color(palette.text)
                .when(lit, |this| this.bg(palette.hover_popover))
                .hover(|style| style.bg(palette.hover_popover))
                .on_click(move |_, window, cx| pick(Some(filter), window, cx))
                .on_prepaint(move |over, window, _| {
                    measured.set(over);
                    if lit && lit_at.get() != over {
                        lit_at.set(over);
                        window.refresh();
                    }
                })
                .when(cut, |this| {
                    this.on_hover(move |hovering, window, cx| {
                        let mut shown = whole.clone();
                        shown.over = hovered.get();
                        tip(*hovering, shown, window, cx);
                    })
                })
                .child(Icon::new(entry.icon).size(ICON).text_color(if lit {
                    palette.text
                } else {
                    palette.secondary
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(shown.clone()),
                )
                .when(chosen, |this| {
                    this.child(
                        Icon::new(IconName::Check)
                            .size(ICON)
                            .text_color(palette.secondary),
                    )
                })
        });
    let mut shadow = palette.shadow();
    shadow.insert(0, palette.outline());
    let panel = div()
        .relative()
        .w(MORE_MENU_WIDTH)
        .max_h(tallest)
        .flex()
        .flex_col()
        .rounded(POPOVER_RADIUS)
        .bg(palette.raised)
        .shadow(shadow)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            v_flex()
                .id("more-folders")
                .role(Role::Menu)
                .aria_label(TITLE)
                .flex_1()
                .min_h_0()
                .p(SPACE_XS)
                .overflow_y_scroll()
                .track_scroll(&menu.scroll)
                .children(rows),
        )
        .vertical_scrollbar(&menu.scroll);
    let dismiss = Rc::clone(on);
    deferred(
        anchored().position(room.origin).child(
            div()
                .id("more-folders-layer")
                .w(room.size.width)
                .h(room.size.height)
                .block_mouse_except_scroll()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    dismiss(None, window, cx);
                })
                .child(anchored().position(point(left, top)).child(panel)),
        ),
    )
    .with_priority(LAYER)
    .into_any_element()
}

#[must_use]
pub fn label_room(chosen: bool) -> Pixels {
    let check = if chosen { SPACE_L + ICON } else { Pixels::ZERO };
    MORE_MENU_WIDTH - SPACE_XS * 2. - SPACE_L - SPACE_M - ICON - SPACE_L - check
}
