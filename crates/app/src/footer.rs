use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ElementExt as _, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderImage, Role, StatefulInteractiveElement as _,
    Styled as _, Window, div, img,
};

use crate::action::Hint;
use crate::caps::{boxed, face};
use crate::metrics::{
    FOOTER, GUTTER, ICON, ICON_BUTTON, LINE, RADIUS, SMALL, SPACE_M, SPACE_XL, SPACE_XS,
};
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

pub struct IconButton<C, H, B> {
    pub id: &'static str,
    pub icon: IconName,
    pub label: &'static str,
    pub fill: Hsla,
    pub click: C,
    pub hover: H,
    pub bounds: B,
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

pub fn icon_button<C, H, B>(button: IconButton<C, H, B>, palette: &Palette) -> AnyElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    H: Fn(&bool, &mut Window, &mut App) + 'static,
    B: FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
{
    let (hover, text) = (button.fill, palette.text);
    div()
        .id(button.id)
        .size(ICON_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS)
        .role(Role::Button)
        .aria_label(button.label)
        .text_color(palette.secondary)
        .hover(move |style| style.bg(hover).text_color(text))
        .on_click(button.click)
        .on_hover(button.hover)
        .on_prepaint(button.bounds)
        .child(Icon::new(button.icon).size(ICON))
        .into_any_element()
}
