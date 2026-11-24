use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::{App, Div, FontWeight, ParentElement as _, Styled as _};

use crate::action::Hint;
use crate::keys::cap;
use crate::metrics::{CAP, CAP_ICON, RADIUS_S, SMALL, SPACE_2XS, SPACE_XS};
use crate::palette::Palette;

pub enum CapFace {
    Icons(&'static [IconName]),
    Text(String),
}

#[must_use]
pub fn face(hint: Hint, cx: &App) -> CapFace {
    match hint {
        Hint::Enter => CapFace::Icons(&[IconName::CornerDownLeft]),
        Hint::ShiftEnter => CapFace::Icons(&[IconName::ArrowBigUp, IconName::CornerDownLeft]),
        Hint::Shortcut(shortcut) => CapFace::Text(cap(shortcut, cx)),
    }
}

pub fn bare(face: CapFace) -> Div {
    let row = h_flex().flex_shrink_0().justify_center().gap(SPACE_2XS);
    match face {
        CapFace::Icons(icons) => {
            row.children(icons.iter().map(|icon| Icon::new(*icon).size(CAP_ICON)))
        }
        CapFace::Text(text) => row.child(text),
    }
}

pub fn boxed(face: CapFace, palette: &Palette) -> Div {
    bare(face)
        .min_w(CAP)
        .h(CAP)
        .px(SPACE_XS)
        .rounded(RADIUS_S)
        .bg(palette.cap)
        .text_color(palette.secondary)
        .text_size(SMALL)
        .font_weight(FontWeight::MEDIUM)
}
