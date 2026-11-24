use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, v_flex};
use gpui_kit::{Div, ParentElement as _, Styled as _, div};

use crate::controls::{OnClick, TextButton, Tone};
use crate::metrics::{GLYPH, GLYPH_ICON, HEADING, HEADING_LINE, SPACE_2XL, SPACE_3XL, SPACE_XS};
use crate::palette::Palette;

pub const ADD_BY_HAND: &str = "add-by-hand";

pub fn first_run(
    sentence: String,
    label: &'static str,
    click: OnClick,
    claim: bool,
    palette: &Palette,
) -> Div {
    v_flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .gap(SPACE_2XL)
        .pb(SPACE_3XL + SPACE_XS)
        .child(
            div()
                .size(GLYPH)
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(palette.track)
                .child(
                    Icon::new(IconName::AppWindow)
                        .size(GLYPH_ICON)
                        .text_color(palette.secondary),
                ),
        )
        .child(
            div()
                .text_size(HEADING)
                .line_height(HEADING_LINE)
                .text_color(palette.text)
                .child(sentence),
        )
        .child(TextButton {
            id: ADD_BY_HAND.into(),
            label: label.into(),
            icon: Some(IconName::Plus),
            cap: None,
            tone: Tone::Primary,
            scrolls: false,
            claim,
            palette: *palette,
            click,
        })
}
