use std::sync::Arc;

use browser_launcher_core::catalog::Profile;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, Image, IntoElement as _, ParentElement as _, Pixels,
    Styled as _, div, img, px,
};

use crate::face::{Mark, MarkColours};

const WIDTH: Pixels = px(168.);
const HEIGHT: Pixels = px(184.);
const PORTRAIT: Pixels = px(72.);

pub enum Portrait {
    Image(Arc<Image>),
    Mark(Mark),
}

pub fn card(id: ElementId, profile: &Profile, portrait: Portrait, cx: &App) -> Button {
    let muted = cx.theme().muted_foreground;
    let line = || div().w_full().text_center().truncate();
    Button::new(id)
        .outline()
        .w(WIDTH)
        .h(HEIGHT)
        .accessibility_label(format!("{} in {}", profile.name, profile.browser))
        .child(
            v_flex()
                .w_full()
                .items_center()
                .gap_1()
                .child(portrait_element(portrait, cx))
                .child(
                    line()
                        .pt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(profile.name.clone()),
                )
                .when_some(profile.account.clone(), |this, account| {
                    this.child(line().text_xs().text_color(muted).child(account))
                })
                .child(
                    line()
                        .text_xs()
                        .text_color(muted)
                        .child(profile.browser.clone()),
                ),
        )
}

fn portrait_element(portrait: Portrait, cx: &App) -> AnyElement {
    match portrait {
        Portrait::Image(image) => img(image)
            .size(PORTRAIT)
            .rounded_full()
            .flex_shrink_0()
            .into_any_element(),
        Portrait::Mark(mark) => {
            let theme = cx.theme();
            let colours = mark.colours.unwrap_or_else(|| MarkColours {
                fill: theme.secondary.into(),
                letter: theme.secondary_foreground.into(),
            });
            div()
                .size(PORTRAIT)
                .flex_shrink_0()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(colours.fill)
                .text_color(colours.letter)
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(mark.letter)
                .into_any_element()
        }
    }
}
