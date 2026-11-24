use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, RenderImage, Styled as _,
    div, img,
};

use crate::action::Hint;
use crate::caps::{boxed, face};
use crate::metrics::{FOOTER, GUTTER, ICON, LINE, SMALL, SPACE_M, SPACE_XL, SPACE_XS};
use crate::palette::Palette;

const NO_ACCOUNT: &str = "No account";
pub const PRIVATE: &str = "Private";
pub const ALWAYS: &str = "Always";
pub const MORE: &str = "More";

pub struct Detail {
    pub icon: Option<Arc<RenderImage>>,
    pub browser: String,
    pub account: Option<String>,
}

pub fn footer(
    detail: Option<Detail>,
    hints: Vec<(Hint, &'static str)>,
    buttons: Vec<AnyElement>,
    palette: &Palette,
    cx: &App,
) -> Div {
    h_flex()
        .flex_shrink_0()
        .h(FOOTER)
        .pl(GUTTER)
        .pr(SPACE_XL)
        .gap(SPACE_XL)
        .border_t_1()
        .border_color(palette.line)
        .text_size(SMALL)
        .line_height(LINE)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(SPACE_M)
                .whitespace_nowrap()
                .when_some(detail, |this, detail| {
                    let icon = detail.icon.map_or_else(
                        || {
                            Icon::new(IconName::Globe)
                                .size(ICON)
                                .text_color(palette.secondary)
                                .into_any_element()
                        },
                        |image| img(image).size(ICON).flex_shrink_0().into_any_element(),
                    );
                    this.child(icon)
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text)
                                .child(detail.browser),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(palette.secondary)
                                .child(detail.account.unwrap_or_else(|| NO_ACCOUNT.to_owned())),
                        )
                }),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap(SPACE_M)
                .text_color(palette.secondary)
                .children(hints.into_iter().map(|(hint, label)| {
                    h_flex()
                        .gap(SPACE_XS)
                        .child(boxed(face(hint, cx), palette))
                        .child(label)
                })),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap(SPACE_XS)
                .ml(SPACE_XS)
                .children(buttons),
        )
}
