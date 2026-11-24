use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{FocusableExt, Icon, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, App, BoxShadow, FocusHandle, Global, Hsla, Pixels, Styled, WeakEntity, Window, point,
};

use crate::metrics::FOCUS_RING;
use crate::palette::{Palette, Toned};

pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Deleted,
    Added,
    Failed,
}

pub struct Toast {
    pub tone: Tone,
    pub message: String,
    pub action: Option<(&'static str, Run)>,
}

pub const UNDO: &str = "Undo";
pub const TRY_AGAIN: &str = "Try again";

fn ring(accent: Hsla, gap: Hsla) -> Vec<BoxShadow> {
    let layer = |color, spread| BoxShadow {
        color,
        offset: point(Pixels::ZERO, Pixels::ZERO),
        blur_radius: Pixels::ZERO,
        spread_radius: spread,
        inset: false,
    };
    vec![layer(accent, FOCUS_RING * 2.), layer(gap, FOCUS_RING)]
}

pub fn show(toast: Toast, palette: &Palette, window: &mut Window, cx: &mut App) {
    let Toast {
        tone,
        message,
        action,
    } = toast;
    let (toned, icon): (Toned, IconName) = match tone {
        Tone::Deleted => (palette.toasts.info, IconName::Trash),
        Tone::Added => (palette.toasts.success, IconName::CircleCheck),
        Tone::Failed => (palette.toasts.error, IconName::CircleX),
    };
    let accent = palette.accent;
    let focus = cx.focus_handle().tab_stop(true);
    let note = Notification::new()
        .icon(Icon::new(icon).text_color(toned.colour))
        .message(message)
        .placement(Anchor::BottomCenter)
        .bg(toned.tint)
        .border_color(toned.line);
    let lasting = tone == Tone::Failed && action.is_some();
    let note = match action {
        None => note,
        Some((label, run)) => note.action(move |_, window, cx| {
            held(&focus, cx.entity().downgrade(), cx);
            let keyed = focus.is_focused(window) && window.last_input_was_keyboard();
            let run = Rc::clone(&run);
            Button::new("toast-action")
                .label(label)
                .map(|button| match tone {
                    Tone::Deleted => button.primary(),
                    Tone::Added => button.success(),
                    Tone::Failed => button.danger(),
                })
                .track_focus(&focus)
                .focus_ring(false)
                .when(keyed, |button| button.shadow(ring(accent, toned.tint)))
                .on_click(cx.listener(move |note, _, window, cx| {
                    note.dismiss(window, cx);
                    run(window, cx);
                }))
        }),
    };
    window.push_notification(note.autohide(!lasting), cx);
}

#[derive(Default)]
struct Held(Vec<(FocusHandle, WeakEntity<Notification>)>);

impl Global for Held {}

fn held(focus: &FocusHandle, note: WeakEntity<Notification>, cx: &mut App) {
    let held = cx.default_global::<Held>();
    held.0.retain(|(_, note)| note.upgrade().is_some());
    if !held.0.iter().any(|(kept, _)| kept == focus) {
        held.0.push((focus.clone(), note));
    }
}

pub fn dismiss_focused(window: &mut Window, cx: &mut App) -> bool {
    let Some(focused) = window.focused(cx) else {
        return false;
    };
    let note = cx.try_global::<Held>().and_then(|held| {
        held.0
            .iter()
            .find(|(focus, _)| *focus == focused)
            .and_then(|(_, note)| note.upgrade())
    });
    note.is_some_and(|note| {
        note.update(cx, |note, cx| note.dismiss(window, cx));
        true
    })
}
