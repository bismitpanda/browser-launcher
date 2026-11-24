use std::time::Duration;

use browser_launcher_core::catalog::ProfileId;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, Bounds, FontWeight, IntoElement, ParentElement as _, Pixels, SharedString,
    Styled as _, anchored, deferred, div, point,
};

use crate::metrics::{
    LINE, RADIUS, RADIUS_XS, SMALL, SPACE_L, SPACE_M, SPACE_S, SPACE_XS, TIP_GAP, TIP_MARGIN,
    TIP_WIDE,
};
use crate::palette::Palette;

pub const DELAY: Duration = Duration::from_millis(500);
const LAYER: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipOwner {
    Tile(ProfileId),
    Button(&'static str),
    Card(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub owner: TipOwner,
    pub text: SharedString,
    pub key: Option<String>,
    pub over: Bounds<Pixels>,
    pub lift: Pixels,
    pub wide: bool,
}

impl Tip {
    #[must_use]
    pub fn above(owner: TipOwner, text: impl Into<SharedString>, over: Bounds<Pixels>) -> Self {
        Self {
            owner,
            text: text.into(),
            key: None,
            over,
            lift: TIP_GAP,
            wide: false,
        }
    }
}

pub fn tip_layer(tip: &Tip, palette: &Palette) -> AnyElement {
    let at = point(tip.over.center().x, tip.over.top() - tip.lift);
    deferred(
        anchored()
            .anchor(Anchor::BottomCenter)
            .position(at)
            .snap_to_window_with_margin(TIP_MARGIN)
            .child(
                h_flex()
                    .map(|this| {
                        if tip.wide {
                            this.w(TIP_WIDE)
                        } else {
                            this.whitespace_nowrap()
                        }
                    })
                    .px(SPACE_L)
                    .py(SPACE_S)
                    .rounded(RADIUS)
                    .bg(palette.tip)
                    .text_color(palette.tip_text)
                    .text_size(SMALL)
                    .line_height(LINE)
                    .shadow(palette.shadow())
                    .child(div().flex_1().min_w_0().child(tip.text.clone()))
                    .when_some(tip.key.clone(), |this, key| {
                        this.child(
                            div()
                                .ml(SPACE_M)
                                .px(SPACE_XS)
                                .rounded(RADIUS_XS)
                                .bg(palette.tip_cap)
                                .font_weight(FontWeight::MEDIUM)
                                .child(key),
                        )
                    }),
            ),
    )
    .with_priority(LAYER)
    .into_any_element()
}
