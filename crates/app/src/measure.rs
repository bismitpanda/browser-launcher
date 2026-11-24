use gpui_kit::{FontWeight, Pixels, SharedString, TextRun, Window, font};

use crate::text::shown;

pub fn width(
    text: &str,
    size: Pixels,
    weight: FontWeight,
    family: &SharedString,
    window: &Window,
) -> Pixels {
    let text = shown(text);
    let run = TextRun {
        len: text.len(),
        font: gpui_kit::Font {
            weight,
            ..font(family.clone())
        },
        color: gpui_kit::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(text), size, &[run], None)
        .width()
}
