use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, div,
};

use crate::controls::TextButton;
use crate::frame::leading;
use crate::metrics::{
    BAR, BOX_RADIUS, GROUP_LABEL, HAIRLINE, HEADING, HEADING_LINE, LINE, ROW, SMALL, SPACE_2XL,
    SPACE_2XS, SPACE_3XL, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, TEXT, VIEW_COLUMN,
};
use crate::palette::Palette;
use crate::top_row::bar_line;
use crate::window_buttons::{Chrome, over_drag};

pub fn view(
    title: &'static str,
    back: TextButton,
    column: Vec<AnyElement>,
    scroll: &ScrollHandle,
    palette: &Palette,
    chrome: Chrome,
) -> Div {
    let Chrome {
        controls,
        drag,
        buttons,
    } = chrome;
    v_flex()
        .size_full()
        .child(
            h_flex()
                .relative()
                .flex_shrink_0()
                .h(BAR)
                .pl(leading(controls, SPACE_M))
                .pr(if buttons.is_some() {
                    Pixels::ZERO
                } else {
                    SPACE_2XL
                })
                .child(drag.size_full())
                .child(over_drag(back))
                .children(
                    buttons.map(|buttons| h_flex().flex_1().h_full().justify_end().child(buttons)),
                )
                .child(
                    h_flex()
                        .absolute()
                        .inset_0()
                        .justify_center()
                        .text_size(HEADING)
                        .line_height(HEADING_LINE)
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(bar_line(palette)),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("view")
                        .size_full()
                        .track_scroll(scroll)
                        .overflow_y_scroll()
                        .pt(SPACE_3XL)
                        .pb(SPACE_2XL)
                        .child(
                            v_flex()
                                .w(VIEW_COLUMN)
                                .mx_auto()
                                .gap(SPACE_3XL)
                                .children(column),
                        ),
                )
                .vertical_scrollbar(scroll),
        )
}

pub fn group(
    label: &'static str,
    action: Option<AnyElement>,
    body: impl IntoElement,
    palette: &Palette,
) -> AnyElement {
    v_flex()
        .gap(SPACE_M)
        .child(
            h_flex()
                .h(GROUP_LABEL)
                .pl(SPACE_XL)
                .pr(SPACE_XS)
                .justify_between()
                .text_size(SMALL)
                .line_height(LINE)
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.secondary)
                .child(label)
                .when_some(action, |this, action| {
                    this.child(div().mr(SPACE_2XS).child(action))
                }),
        )
        .child(body)
        .into_any_element()
}

pub fn boxed(rows: Vec<AnyElement>, palette: &Palette) -> Div {
    let line = palette.line_box;
    v_flex()
        .rounded(BOX_RADIUS)
        .bg(palette.raised)
        .shadow(vec![palette.outline()])
        .children(rows.into_iter().enumerate().map(move |(index, row)| {
            div().relative().child(row).when(index > 0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(SPACE_XL)
                        .right_0()
                        .h(HAIRLINE)
                        .bg(line),
                )
            })
        }))
}

pub fn row(beside_button: bool) -> Div {
    h_flex()
        .min_h(ROW)
        .gap(SPACE_XL)
        .py(SPACE_S)
        .pr(SPACE_S)
        .pl(if beside_button { SPACE_S } else { SPACE_XL })
        .text_size(TEXT)
        .line_height(LINE)
}

pub fn quiet_line(text: impl Into<SharedString>, palette: &Palette) -> AnyElement {
    row(false)
        .text_color(palette.secondary)
        .child(text.into())
        .into_any_element()
}

pub fn refusal_line(text: String, palette: &Palette) -> Div {
    div()
        .text_size(SMALL)
        .line_height(LINE)
        .text_color(palette.error)
        .child(text)
}
