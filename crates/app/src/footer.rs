use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ElementExt, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderImage, Role, StatefulInteractiveElement, Styled, div, img,
};

use crate::action::Hint;
use crate::caps::{CapFace, boxed, face};
use crate::controls::OnTip;
use crate::mark::MANAGED;
use crate::metrics::{
    FOOTER, FOOTER_BROWSER, FOOTER_PROFILE, GUTTER, ICON, LINE, MARK, SMALL, SPACE_M, SPACE_XL,
    SPACE_XS,
};
use crate::palette::Palette;
use crate::text::shown;
use crate::tip::{Tip, TipOwner};

const NO_ACCOUNT: &str = "No account";
pub const PRIVATE: &str = "Private";
pub const ALWAYS: &str = "Always";
pub const MORE: &str = "More";
const NUMBERED: &str = "Open the numbered profile";
const THROUGH: &str = "–";

pub enum Hints {
    Keys(Vec<(Hint, &'static str)>),
    Numbers { lead: String, last: usize },
}

pub struct Detail {
    pub icon: Option<Arc<RenderImage>>,
    pub browser: String,
    pub profile: String,
    pub profile_tip: String,
    pub account: Option<String>,
    pub managed: bool,
}

pub fn footer(
    detail: Option<Detail>,
    hints: Hints,
    buttons: Vec<AnyElement>,
    palette: &Palette,
    tip: &OnTip,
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
                                .max_w(FOOTER_BROWSER)
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(palette.text)
                                .child(shown(&detail.browser)),
                        )
                        .child(own_name(&detail.profile, detail.profile_tip, palette, tip))
                        .when(detail.managed, |this| this.child(managed(palette, tip)))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(palette.secondary)
                                .child(detail.account.map_or_else(
                                    || NO_ACCOUNT.to_owned(),
                                    |account| shown(&account),
                                )),
                        )
                }),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap(SPACE_M)
                .text_color(palette.secondary)
                .map(|this| match hints {
                    Hints::Keys(hints) => this.children(hints.into_iter().map(|(hint, label)| {
                        h_flex()
                            .gap(SPACE_XS)
                            .child(boxed(face(hint, cx), palette))
                            .child(label)
                    })),
                    Hints::Numbers { lead, last } => this.child(numbers(lead, last, palette)),
                }),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .gap(SPACE_XS)
                .ml(SPACE_XS)
                .children(buttons),
        )
}

fn own_name(name: &str, told: String, palette: &Palette, tip: &OnTip) -> AnyElement {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = Rc::clone(&bounds);
    let tip = Rc::clone(tip);
    div()
        .id("own-name")
        .flex_shrink_0()
        .max_w(FOOTER_PROFILE)
        .truncate()
        .text_color(palette.text)
        .aria_description(told.clone())
        .on_prepaint(move |over, _, _| measured.set(over))
        .on_hover(move |hovered, window, cx| {
            let shown = Tip::above(
                TipOwner::Button("own-name".into()),
                told.clone(),
                bounds.get(),
            );
            tip(*hovered, shown, window, cx);
        })
        .child(shown(name))
        .into_any_element()
}

fn managed(palette: &Palette, tip: &OnTip) -> AnyElement {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = Rc::clone(&bounds);
    let tip = Rc::clone(tip);
    div()
        .id("managed")
        .flex_shrink_0()
        .role(Role::Image)
        .aria_label(MANAGED)
        .text_color(palette.secondary)
        .on_prepaint(move |over, _, _| measured.set(over))
        .on_hover(move |hovered, window, cx| {
            let shown = Tip::above(TipOwner::Button("managed".into()), MANAGED, bounds.get());
            tip(*hovered, shown, window, cx);
        })
        .child(Icon::new(IconName::Building2).size(MARK))
        .into_any_element()
}

fn numbers(lead: String, last: usize, palette: &Palette) -> Div {
    let cap = |text: String| boxed(CapFace::Text(text), palette);
    h_flex()
        .gap(SPACE_XS)
        .child(cap(lead))
        .child(cap(1.to_string()))
        .when(last > 1, |this| {
            this.child(THROUGH).child(cap(last.to_string()))
        })
        .child(NUMBERED)
}
