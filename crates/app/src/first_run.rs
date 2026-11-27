use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ElementExt, Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, Div, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, ViewElement, Window, div, img,
};

use crate::controls::{OnClick, OnTip, TextButton, Tone, keyed, ring};
use crate::empty::{Alone, Glyph};
use crate::metrics::{
    BOX_RADIUS, GLYPH, GLYPH_ICON, HAIRLINE, HEADING, HEADING_LINE, ICON, LINE, RADIUS,
    REASON_ICON, REASONS, ROW, SMALL, SPACE_2XL, SPACE_3XL, SPACE_S, SPACE_XL, SPACE_XS, TEXT,
    TIP_REASON, UNDER_SENTENCE,
};
use crate::palette::Palette;
use crate::tip::{Side, Tip, TipOwner, Width, tip_layer};
use crate::window_buttons::over_drag;

pub const ADD_BY_HAND: &str = "add-by-hand";

pub struct Page {
    pub alone: Alone,
    pub sentence_width: Option<Pixels>,
    pub rows: Vec<AnyElement>,
    pub click: OnClick,
    pub claim: bool,
}

pub fn first_run(page: Page, palette: &Palette) -> Div {
    let Page {
        alone,
        sentence_width,
        rows,
        click,
        claim,
    } = page;
    let glyph = match alone.glyph {
        Glyph::Browser => IconName::AppWindow,
        Glyph::Person => IconName::UserRound,
        Glyph::Alert => IconName::CircleAlert,
    };
    let listed = !rows.is_empty();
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
                    Icon::new(glyph)
                        .size(GLYPH_ICON)
                        .text_color(palette.secondary),
                ),
        )
        .child(
            div()
                .occlude()
                .when_some(sentence_width, |this, width| this.w(width).text_center())
                .text_size(HEADING)
                .line_height(HEADING_LINE)
                .text_color(palette.text)
                .child(alone.sentence),
        )
        .when(listed, |this| {
            this.child(
                v_flex()
                    .occlude()
                    .w(REASONS)
                    .rounded(BOX_RADIUS)
                    .bg(palette.raised)
                    .shadow(vec![palette.outline()])
                    .children(rows),
            )
        })
        .when_some(alone.detail, |this, detail| {
            this.child(
                div()
                    .occlude()
                    .max_w(UNDER_SENTENCE)
                    .text_center()
                    .text_size(TEXT)
                    .line_height(LINE)
                    .text_color(palette.secondary)
                    .child(detail),
            )
        })
        .when_some(alone.remedy, |this, remedy| {
            this.child(over_drag(TextButton {
                id: ADD_BY_HAND.into(),
                label: remedy.label().into(),
                icon: Some(IconName::Plus),
                cap: None,
                tone: Tone::Primary,
                scrolls: false,
                claim,
                palette: *palette,
                click,
            }))
        })
}

pub struct ReasonRow {
    pub id: SharedString,
    pub first: bool,
    pub last: bool,
    pub browser: String,
    pub icon: Option<Arc<RenderImage>>,
    pub reason: String,
    pub help: String,
    pub palette: Palette,
    pub tip: OnTip,
}

struct Held {
    focus: FocusHandle,
    bounds: Bounds<Pixels>,
}

fn held(id: &SharedString, window: &mut Window, cx: &mut App) -> Entity<Held> {
    window.use_keyed_state(id.clone(), cx, |_, cx| Held {
        focus: cx.focus_handle().tab_stop(true),
        bounds: Bounds::default(),
    })
}

impl IntoElement for ReasonRow {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for ReasonRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            first,
            last,
            browser,
            icon,
            reason,
            help,
            palette,
            tip,
        } = self;
        let state = held(&id, window, cx);
        let (focus, over) = {
            let held = state.read(cx);
            (held.focus.clone(), held.bounds)
        };
        let keyed = keyed(&focus, window);
        let mut shown = Tip::above(TipOwner::Button(id.clone()), help.clone(), over);
        shown.width = Width::Most(TIP_REASON);
        shown.side = Side::Below;
        let hover = palette.hover_popover;
        let top = if first { BOX_RADIUS } else { Pixels::ZERO };
        let bottom = if last { BOX_RADIUS } else { Pixels::ZERO };
        let hovering = state.clone();
        let measuring = state;
        let hover_tip = shown.clone();
        h_flex()
            .id(id)
            .track_focus(&focus)
            .role(Role::ListItem)
            .aria_label(SharedString::from(format!("{browser}. {reason}")))
            .aria_description(help)
            .relative()
            .min_h(ROW)
            .gap(SPACE_XL)
            .py(SPACE_S)
            .pl(SPACE_XL)
            .pr(SPACE_S + SPACE_S)
            .rounded_tl(top)
            .rounded_tr(top)
            .rounded_bl(bottom)
            .rounded_br(bottom)
            .when(keyed, |this| this.bg(hover))
            .hover(move |style| style.bg(hover))
            .when(!first, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(SPACE_XL)
                        .right_0()
                        .h(HAIRLINE)
                        .bg(palette.line_box),
                )
            })
            .child(icon.map_or_else(
                || {
                    Icon::new(IconName::Globe)
                        .size(REASON_ICON)
                        .text_color(palette.secondary)
                        .into_any_element()
                },
                |icon| {
                    img(icon)
                        .size(REASON_ICON)
                        .flex_shrink_0()
                        .into_any_element()
                },
            ))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(TEXT)
                            .line_height(LINE)
                            .text_color(palette.text)
                            .child(browser),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(SMALL)
                            .line_height(LINE)
                            .text_color(palette.secondary)
                            .child(reason),
                    ),
            )
            .child(
                Icon::new(IconName::Info)
                    .size(ICON)
                    .flex_shrink_0()
                    .text_color(palette.secondary),
            )
            .when(keyed, |this| {
                this.child(ring(RADIUS, Pixels::ZERO, &palette))
            })
            .on_hover(move |hovered, window, cx| {
                let mut shown = hover_tip.clone();
                shown.over = hovering.read(cx).bounds;
                tip(*hovered, shown, window, cx);
            })
            .on_prepaint(move |bounds, _, cx| {
                measuring.update(cx, |held, _| held.bounds = bounds);
            })
            .when(keyed, |this| {
                this.child(tip_layer(&shown, &palette, window, cx))
            })
    }
}
