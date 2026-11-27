use std::time::Duration;

use browser_launcher_core::catalog::ProfileId;
use gpui_kit::component::{ActiveTheme, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, FontWeight, Global, IntoElement, ParentElement, Pixels,
    SharedString, Size, Styled, Window, anchored, deferred, div, point, size,
};

use crate::metrics::{
    LINE, RADIUS, RADIUS_XS, SMALL, SPACE_L, SPACE_M, SPACE_S, SPACE_XS, TIP_GAP, TIP_MARGIN,
    TIP_MOST, TIP_PATH,
};
use crate::palette::Palette;
pub use crate::tip_place::Side;
use crate::tip_place::{Across, Down, Room, placed};
use crate::{measure, placement};

pub const DELAY: Duration = Duration::from_millis(500);
const LAYER: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipOwner {
    Tile(ProfileId),
    Button(SharedString),
    Card(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Fit,
    Most(Pixels),
    Fixed(Pixels),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    pub owner: TipOwner,
    pub text: SharedString,
    pub key: Option<String>,
    pub over: Bounds<Pixels>,
    pub lift: Pixels,
    pub width: Width,
    pub side: Side,
    pub mono: Option<SharedString>,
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
            width: Width::Fit,
            side: Side::Above,
            mono: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TipFloor(pub Pixels);

impl Global for TipFloor {}

fn estimated(tip: &Tip, window: &Window, cx: &App) -> Size<Pixels> {
    let family = tip
        .mono
        .clone()
        .unwrap_or_else(|| cx.theme().font_family.clone());
    let measure = |text: &str, weight| measure::width(text, SMALL, weight, &family, window);
    let cap = tip.key.as_ref().map_or(Pixels::ZERO, |key| {
        SPACE_M + SPACE_XS * 2. + measure(key, FontWeight::MEDIUM)
    });
    let most = match (&tip.mono, tip.width) {
        (Some(_), _) => TIP_PATH,
        (None, Width::Most(width) | Width::Fixed(width)) => width,
        (None, Width::Fit) => TIP_MOST,
    };
    let inner = most - SPACE_L * 2. - cap;
    let (mut lines, mut longest) = (0_u16, Pixels::ZERO);
    for paragraph in tip.text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            let width = measure(&candidate, FontWeight::NORMAL);
            if width <= inner {
                line = candidate;
                longest = longest.max(width);
                continue;
            }
            if !line.is_empty() {
                lines += 1;
            }
            let alone = measure(word, FontWeight::NORMAL);
            let mut rest = alone;
            while rest > inner && inner > Pixels::ZERO {
                lines = lines.saturating_add(1);
                rest -= inner;
            }
            longest = longest.max(alone.min(inner));
            word.clone_into(&mut line);
        }
        lines += 1;
    }
    let width = if let (Width::Fixed(width), None) = (tip.width, &tip.mono) {
        width
    } else {
        (longest + SPACE_L * 2. + cap).min(most)
    };
    size(width, LINE * f32::from(lines) + SPACE_S * 2.)
}

pub fn tip_layer(tip: &Tip, palette: &Palette, window: &Window, cx: &App) -> AnyElement {
    let floor = cx
        .try_global::<TipFloor>()
        .map_or(TIP_MARGIN, |floor| floor.0);
    let content = placement::content(window);
    let origin = content.origin;
    let (across, down) = placed(
        Bounds::new(tip.over.origin - origin, tip.over.size),
        estimated(tip, window, cx),
        tip.lift,
        Room {
            window: content.size,
            floor,
            margin: TIP_MARGIN,
        },
        tip.side,
    );
    let (x, horizontal) = match across {
        Across::Centre(x) => (origin.x + x, Horizontal::Centre),
        Across::Left(x) => (origin.x + x, Horizontal::Left),
        Across::Right(x) => (origin.x + x, Horizontal::Right),
    };
    let (y, bottom) = match down {
        Down::BottomAt(y) => (origin.y + y, true),
        Down::TopAt(y) => (origin.y + y, false),
    };
    let anchor = match (horizontal, bottom) {
        (Horizontal::Centre, true) => Anchor::BottomCenter,
        (Horizontal::Left, true) => Anchor::BottomLeft,
        (Horizontal::Right, true) => Anchor::BottomRight,
        (Horizontal::Centre, false) => Anchor::TopCenter,
        (Horizontal::Left, false) => Anchor::TopLeft,
        (Horizontal::Right, false) => Anchor::TopRight,
    };
    deferred(
        anchored()
            .anchor(anchor)
            .position(point(x, y))
            .snap_to_window_with_margin(TIP_MARGIN)
            .child(
                h_flex()
                    .map(|this| match (&tip.mono, tip.width) {
                        (Some(mono), _) => this.max_w(TIP_PATH).font_family(mono.clone()),
                        (None, Width::Fixed(width)) => this.w(width),
                        (None, Width::Most(width)) => this.max_w(width),
                        (None, Width::Fit) => this.max_w(TIP_MOST),
                    })
                    .px(SPACE_L)
                    .py(SPACE_S)
                    .rounded(RADIUS)
                    .bg(palette.tip)
                    .text_color(palette.tip_text)
                    .text_size(SMALL)
                    .line_height(LINE)
                    .shadow(palette.shadow())
                    .child(div().min_w_0().child(tip.text.clone()))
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

#[derive(Clone, Copy)]
enum Horizontal {
    Centre,
    Left,
    Right,
}
