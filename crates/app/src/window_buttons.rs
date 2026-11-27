use browser_launcher_core::window::Controls;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ElementExt, Icon, h_flex, window_corner_radii};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, Div, Global, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, RenderOnce, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, ViewElement, Window, WindowControlArea, div,
};

use crate::controls::{OnClick, OnTip, press_keeps_focus};
use crate::frame::{Buttons, DoublePress, buttons, double_press, marked};
use crate::metrics::{BAR, ICON};
use crate::palette::Palette;
use crate::tip::{Side, Tip, TipOwner};

const MINIMISE: &str = "Minimise";
const MAXIMISE: &str = "Maximise";
const RESTORE: &str = "Restore";
const CLOSE: &str = "Close";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ControlPress(pub bool);

impl Global for ControlPress {}

fn marks_the_press(_: &MouseDownEvent, _: &mut Window, cx: &mut App) {
    cx.set_global(ControlPress(true));
}

pub struct Chrome {
    pub controls: Controls,
    pub drag: Stateful<Div>,
    pub buttons: Option<Div>,
}

pub struct Presses {
    pub minimise: OnClick,
    pub zoom: OnClick,
    pub close: OnClick,
    pub close_key: String,
}

#[derive(Clone, Copy)]
enum Kind {
    Minimise,
    Zoom { maximised: bool },
    Close,
}

impl Kind {
    const fn icon(self) -> IconName {
        match self {
            Self::Minimise => IconName::WindowMinimize,
            Self::Zoom { maximised: false } => IconName::WindowMaximize,
            Self::Zoom { maximised: true } => IconName::WindowRestore,
            Self::Close => IconName::WindowClose,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Minimise => MINIMISE,
            Self::Zoom { maximised: false } => MAXIMISE,
            Self::Zoom { maximised: true } => RESTORE,
            Self::Close => CLOSE,
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Minimise => "window-minimise",
            Self::Zoom { .. } => "window-zoom",
            Self::Close => "window-close",
        }
    }

    const fn area(self) -> WindowControlArea {
        match self {
            Self::Minimise => WindowControlArea::Min,
            Self::Zoom { .. } => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }
}

pub fn window_buttons(
    (controls, covered): (Controls, bool),
    presses: Presses,
    palette: &Palette,
    tip: &OnTip,
    window: &Window,
) -> Option<Div> {
    let Buttons::Own { acted } = buttons(controls) else {
        return None;
    };
    let marks = marked(controls, covered);
    let Presses {
        minimise,
        zoom,
        close,
        close_key,
    } = presses;
    let maximised = window.is_maximized();
    let button = |kind: Kind, press: OnClick, key: Option<String>| WindowButton {
        kind,
        acted,
        marks,
        palette: *palette,
        tip: tip.clone(),
        press,
        key,
    };
    Some(
        h_flex()
            .flex_shrink_0()
            .h_full()
            .child(button(Kind::Minimise, minimise, None))
            .child(button(Kind::Zoom { maximised }, zoom, None))
            .child(button(Kind::Close, close, Some(close_key))),
    )
}

struct WindowButton {
    kind: Kind,
    acted: bool,
    marks: bool,
    palette: Palette,
    tip: OnTip,
    press: OnClick,
    key: Option<String>,
}

impl IntoElement for WindowButton {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for WindowButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            kind,
            acted,
            marks,
            palette,
            tip,
            press,
            key,
        } = self;
        let id = SharedString::from(kind.id());
        let drawn = window.use_keyed_state(id.clone(), cx, |_, _| Bounds::<Pixels>::default());
        let shown = Tip {
            side: Side::Below,
            key,
            ..Tip::above(TipOwner::Button(id.clone()), kind.label(), *drawn.read(cx))
        };
        let (fill, glyph) = match kind {
            Kind::Close => (palette.error, palette.toasts.error.on),
            Kind::Minimise | Kind::Zoom { .. } => (palette.hover, palette.text),
        };
        let measured = drawn.clone();
        let corner = match kind {
            Kind::Close => window_corner_radii(window, cx).top_right,
            Kind::Minimise | Kind::Zoom { .. } => Pixels::ZERO,
        };
        div()
            .id(id)
            .occlude()
            .w(BAR)
            .h_full()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded_tr(corner)
            .capture_any_mouse_down(marks_the_press)
            .role(Role::Button)
            .aria_label(kind.label())
            .text_color(palette.secondary)
            .hover(move |style| style.bg(fill).text_color(glyph))
            .map(|this| {
                if acted {
                    press_keeps_focus(this)
                        .on_click(move |event, window, cx| press(event, window, cx))
                } else if marks {
                    this.window_control_area(kind.area())
                } else {
                    this
                }
            })
            .on_hover(move |hovered, window, cx| {
                let mut shown = shown.clone();
                shown.over = *drawn.read(cx);
                tip(*hovered, shown, window, cx);
            })
            .on_prepaint(move |bounds, _, cx| {
                measured.update(cx, |drawn, _| *drawn = bounds);
            })
            .child(Icon::new(kind.icon()).size(ICON))
    }
}

pub fn drag_area(
    id: &'static str,
    (controls, covered): (Controls, bool),
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let area = div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .capture_any_mouse_down(marks_the_press);
    match double_press(controls) {
        DoublePress::LeftToTheSystem if marked(controls, covered) => {
            area.window_control_area(WindowControlArea::Drag)
        }
        DoublePress::LeftToTheSystem => area,
        twice @ (DoublePress::Zoom | DoublePress::TitleBar) => {
            let moving = window.use_keyed_state(SharedString::from(id), cx, |_, _| false);
            let (pressed, released, left, moved) =
                (moving.clone(), moving.clone(), moving.clone(), moving);
            area.on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    let double = event.click_count == 2;
                    pressed.update(cx, |moving, _| *moving = !double);
                    match twice {
                        _ if !double => {}
                        DoublePress::TitleBar => window.titlebar_double_click(),
                        _ => window.zoom_window(),
                    }
                },
            )
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                released.update(cx, |moving, _| *moving = false);
            })
            .on_mouse_down_out(move |_, _, cx| {
                left.update(cx, |moving, _| *moving = false);
            })
            .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                let starts = event.pressed_button == Some(MouseButton::Left) && *moved.read(cx);
                moved.update(cx, |moving, _| *moving = false);
                if starts {
                    window.start_window_move();
                }
            })
        }
    }
}

pub fn over_drag(element: impl IntoElement) -> AnyElement {
    div().occlude().child(element).into_any_element()
}
