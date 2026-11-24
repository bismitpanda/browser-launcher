use std::rc::Rc;

use browser_launcher_core::session::Filter;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

use crate::filter_row::Entry;
use crate::metrics::{
    CONTROL, GUTTER, HAIRLINE, ICON, RADIUS, RADIUS_M, SEARCH_TEXT, SEGMENT, SPACE_2XL, SPACE_L,
    SPACE_M, SPACE_S, SPACE_XL, SPACE_XS, TEXT,
};
use crate::palette::Palette;

pub type Select = Rc<dyn Fn(&Filter, &mut Window, &mut App)>;

const SEARCH: &str = "Search profiles";

pub fn search_field(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx)
}

pub fn top_row(
    search: &Entity<InputState>,
    empty: bool,
    entries: &[Entry],
    selected: Filter,
    select: &Select,
    palette: &Palette,
) -> Div {
    h_flex()
        .flex_shrink_0()
        .gap(SPACE_XL)
        .pt(SPACE_2XL)
        .px(GUTTER)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .h(CONTROL)
                .gap(SPACE_M)
                .px(SPACE_XL)
                .rounded(RADIUS)
                .bg(palette.raised)
                .border_1()
                .border_color(palette.edge)
                .child(
                    Icon::new(IconName::Search)
                        .size(ICON)
                        .text_color(palette.secondary),
                )
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .h_full()
                        .child(
                            Input::new(search)
                                .appearance(false)
                                .size_full()
                                .px_0()
                                .text_size(SEARCH_TEXT)
                                .aria_label(SEARCH),
                        )
                        .when(empty, |this| {
                            this.child(
                                h_flex()
                                    .absolute()
                                    .inset_0()
                                    .pl(SPACE_M - HAIRLINE)
                                    .text_size(SEARCH_TEXT)
                                    .text_color(palette.secondary)
                                    .child(SEARCH),
                            )
                        }),
                ),
        )
        .when(!entries.is_empty(), |this| {
            this.child(segments(entries, selected, select, palette))
        })
}

fn segments(entries: &[Entry], selected: Filter, select: &Select, palette: &Palette) -> Div {
    h_flex()
        .flex_shrink_0()
        .h(CONTROL)
        .p(SPACE_XS)
        .gap(SPACE_XS)
        .rounded(RADIUS)
        .bg(palette.track)
        .children(entries.iter().enumerate().map(|(index, entry)| {
            let chosen = entry.filter == selected;
            let filter = entry.filter;
            let select = Rc::clone(select);
            h_flex()
                .id(("filter", index))
                .h(SEGMENT)
                .pl(SPACE_M)
                .pr(SPACE_L)
                .gap(SPACE_S)
                .rounded(RADIUS_M)
                .text_size(TEXT)
                .font_weight(FontWeight::MEDIUM)
                .role(Role::RadioButton)
                .aria_label(entry.label.clone())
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
                .on_click(move |_, window, cx| select(&filter, window, cx))
                .child(Icon::new(entry.icon).size(ICON))
                .child(entry.label.clone())
        }))
}
