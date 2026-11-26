use gpui_kit::{
    FontWeight, IndentAdjustment, LineFragment, Pixels, SharedString, TextRun, Window, font,
};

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

pub fn lines(
    text: &str,
    lead: usize,
    size: Pixels,
    family: &SharedString,
    wrap: Pixels,
    window: &Window,
) -> usize {
    let run = |len: usize, weight: FontWeight| TextRun {
        len,
        font: gpui_kit::Font {
            weight,
            ..font(family.clone())
        },
        color: gpui_kit::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let lead = lead.min(text.len());
    let runs = [
        run(lead, FontWeight::MEDIUM),
        run(text.len() - lead, FontWeight::NORMAL),
    ];
    window
        .text_system()
        .shape_text(
            SharedString::from(text.to_owned()),
            size,
            &runs,
            Some(wrap),
            None,
        )
        .map_or(1, |lines| {
            lines
                .iter()
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum()
        })
}

const UNBROKEN: &str = "zzzzzzzz";

pub fn breaks_inside(
    text: &str,
    size: Pixels,
    weight: FontWeight,
    family: &SharedString,
    window: &Window,
) -> bool {
    let probe = format!("{text}{UNBROKEN}");
    let wrap = width(text, size, weight, family, window)
        + width(UNBROKEN, size, weight, family, window) / 2.;
    let mut wrapper = window.text_system().line_wrapper(
        gpui_kit::Font {
            weight,
            ..font(family.clone())
        },
        size,
    );
    wrapper
        .wrap_line(
            &[LineFragment::text(&probe)],
            wrap,
            IndentAdjustment::NoIndent,
        )
        .next()
        .is_some_and(|boundary| boundary.ix <= text.len())
}
