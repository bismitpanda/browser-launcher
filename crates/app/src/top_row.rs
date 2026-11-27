use std::cell::Cell;
use std::rc::Rc;

use browser_launcher_core::session::Filter;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ElementExt, Icon, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Bounds, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Toggled,
    ViewElement, Window, div,
};

use crate::bounded::{Bound, bounded, pasting};
use crate::controls::{OnTip, held, keyed, press_keeps_focus, ring, tab_stop};
use crate::filter_row::Entry;
use crate::metrics::{
    BAR, FILTER_LABEL, HAIRLINE, ICON, RADIUS, RADIUS_M, SEARCH_BAR, SEARCH_TEXT, SEGMENT, SMALL,
    SMALL_ICON, SMALL_SEGMENT, SPACE_2XL, SPACE_2XS, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS,
};
use crate::palette::Palette;
use crate::tip::{Tip, TipOwner, tip_layer};

pub type Select = Rc<dyn Fn(&Filter, &mut Window, &mut App)>;
pub type Toggle = Rc<dyn Fn(&mut Window, &mut App)>;

const SEARCH: &str = "Search profiles";
const FILTER: &str = "Folder";

pub fn search_field(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    bounded(InputState::new(window, cx), Bound::Query)
}

#[derive(Clone)]
pub struct More {
    pub count: usize,
    pub chosen: bool,
    pub open: bool,
    pub toggle: Toggle,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
}

#[derive(Clone)]
pub struct Filters {
    pub entries: Vec<Entry>,
    pub labels: Vec<String>,
    pub tip: OnTip,
    pub selected: Filter,
    pub select: Select,
    pub more: Option<More>,
}

pub fn top_row(
    search: &Entity<InputState>,
    empty: bool,
    (leading, buttons): (Pixels, Option<Div>),
    palette: &Palette,
) -> Div {
    h_flex()
        .relative()
        .flex_shrink_0()
        .h(BAR)
        .pl(leading)
        .child(
            h_flex()
                .occlude()
                .flex_shrink_0()
                .w(SEARCH_BAR)
                .h_full()
                .gap(SPACE_XL)
                .px(SPACE_2XL)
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
                                .cleanable(true)
                                .on_paste(pasting(search, Bound::Query))
                                .aria_label(SEARCH),
                        )
                        .when(empty, |this| {
                            this.child(
                                h_flex()
                                    .absolute()
                                    .inset_0()
                                    .pl(SPACE_XL)
                                    .text_size(SEARCH_TEXT)
                                    .text_color(palette.secondary)
                                    .child(SEARCH),
                            )
                        }),
                ),
        )
        .child(div().flex_1())
        .children(buttons)
        .child(bar_line(palette))
}

pub fn bar_line(palette: &Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(HAIRLINE)
        .bg(palette.line)
}

pub fn filter_segments(filters: &Filters, palette: &Palette) -> impl IntoElement + use<> {
    let Filters {
        entries,
        labels,
        tip,
        selected,
        select,
        more,
    } = filters.clone();
    h_flex()
        .id("filter")
        .role(Role::RadioGroup)
        .aria_label(FILTER)
        .flex_shrink_0()
        .h(SEGMENT)
        .p(SPACE_2XS)
        .gap(SPACE_2XS)
        .rounded(RADIUS)
        .bg(palette.track)
        .children(
            entries
                .into_iter()
                .zip(labels)
                .enumerate()
                .map(|(index, (entry, shown))| Segment {
                    id: format!("filter-{index}").into(),
                    chosen: entry.filter == selected,
                    entry,
                    shown,
                    tip: Rc::clone(&tip),
                    palette: *palette,
                    select: Rc::clone(&select),
                }),
        )
        .children(more.map(|more| MoreSegment {
            more,
            palette: *palette,
        }))
}

struct Segment {
    id: SharedString,
    entry: Entry,
    shown: String,
    tip: OnTip,
    chosen: bool,
    palette: Palette,
    select: Select,
}

impl IntoElement for Segment {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for Segment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            entry,
            shown,
            tip,
            chosen,
            palette,
            select,
        } = self;
        let state = held(&id, window, cx);
        let focus = state.read(cx).focus.clone();
        let keyed = keyed(&focus, window);
        let cut = shown != entry.label;
        let whole = Tip::above(
            TipOwner::Button(id.clone()),
            entry.label.clone(),
            state.read(cx).bounds,
        );
        let (hovering, measuring) = (state.clone(), state);
        let filter = entry.filter;
        press_keeps_focus(h_flex().id(id).track_focus(&focus))
            .relative()
            .h(SMALL_SEGMENT)
            .pl(SPACE_S)
            .pr(SPACE_M)
            .gap(SPACE_XS)
            .rounded(RADIUS_M)
            .text_size(SMALL)
            .font_weight(FontWeight::MEDIUM)
            .role(Role::RadioButton)
            .aria_label(entry.label.clone())
            .aria_toggled(if chosen {
                Toggled::True
            } else {
                Toggled::False
            })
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
            .when(keyed, |this| {
                let gap = if chosen { HAIRLINE } else { Pixels::ZERO };
                this.child(ring(RADIUS_M, gap, &palette))
            })
            .on_click(move |_, window, cx| select(&filter, window, cx))
            .on_prepaint(move |bounds, _, cx| {
                measuring.update(cx, |held, _| held.bounds = bounds);
            })
            .when(cut, |this| {
                let hovered_tip = whole.clone();
                this.on_hover(move |hovered, window, cx| {
                    let mut shown = hovered_tip.clone();
                    shown.over = hovering.read(cx).bounds;
                    tip(*hovered, shown, window, cx);
                })
            })
            .child(Icon::new(entry.icon).size(SMALL_ICON))
            .child(div().whitespace_nowrap().child(shown))
            .when(cut && keyed, |this| {
                this.child(tip_layer(&whole, &palette, window, cx))
            })
    }
}

struct MoreSegment {
    more: More,
    palette: Palette,
}

impl IntoElement for MoreSegment {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

pub const MORE_ID: &str = "filter-more";

#[must_use]
pub fn more_label(count: usize) -> String {
    format!("{count} more")
}

impl RenderOnce for MoreSegment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { more, palette } = self;
        let id = SharedString::from(MORE_ID);
        let focus = tab_stop(&id, window, cx);
        let More {
            count,
            chosen,
            open,
            toggle,
            bounds,
        } = more;
        let label = more_label(count);
        press_keeps_focus(h_flex().id(id).track_focus(&focus))
            .relative()
            .h(SMALL_SEGMENT)
            .pl(SPACE_S)
            .pr(SPACE_M)
            .gap(SPACE_XS)
            .rounded(RADIUS_M)
            .text_size(SMALL)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_expanded(open)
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
            .when(keyed(&focus, window), |this| {
                let gap = if chosen { HAIRLINE } else { Pixels::ZERO };
                this.child(ring(RADIUS_M, gap, &palette))
            })
            .on_prepaint(move |over, _, _| bounds.set(over))
            .on_click(move |_, window, cx| toggle(window, cx))
            .child(Icon::new(IconName::ChevronDown).size(SMALL_ICON))
            .child(label)
    }
}

#[must_use]
pub fn segment_width(label: Pixels) -> Pixels {
    SPACE_S + SMALL_ICON + SPACE_XS + label.min(FILTER_LABEL) + SPACE_M
}
