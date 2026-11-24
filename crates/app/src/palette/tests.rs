use gpui_kit::{Hsla, Rgba};

use super::{Palette, dark, light};

const TEXT: f32 = 4.5;
const RING: f32 = 3.0;

fn luminance(colour: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = colour.into();
    let linear = |channel: f32| {
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.0722f32.mul_add(linear(b), 0.2126f32.mul_add(linear(r), 0.7152 * linear(g)))
}

fn contrast(one: Hsla, other: Hsla) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn text_pairs(palette: &Palette) -> Vec<(String, Hsla, Hsla)> {
    let p = palette;
    let mut pairs = Vec::new();
    for (surface, ground) in [
        ("window", p.window),
        ("raised", p.raised),
        ("band", p.band),
        ("track", p.track),
        ("thumb", p.thumb),
        ("hover", p.hover),
        ("hover_popover", p.hover_popover),
        ("selected", p.selected),
        ("cap", p.cap),
    ] {
        pairs.push((format!("text on {surface}"), p.text, ground));
        pairs.push((format!("secondary on {surface}"), p.secondary, ground));
    }
    pairs.extend(
        [
            ("text on cap_selected", p.text, p.cap_selected),
            ("text on error_band", p.text, p.error_band),
            ("error on error_band", p.error, p.error_band),
            ("error on window", p.error, p.window),
            ("error on raised", p.error, p.raised),
            ("error on hover_popover", p.error, p.hover_popover),
            ("on_accent on accent", p.on_accent, p.accent),
            ("tip_text on tip", p.tip_text, p.tip),
            ("tip_text on tip_cap", p.tip_text, p.tip_cap),
        ]
        .map(|(pair, text, ground)| (pair.to_owned(), text, ground)),
    );
    for (kind, toned) in [
        ("info", p.toasts.info),
        ("success", p.toasts.success),
        ("error", p.toasts.error),
    ] {
        pairs.push((format!("text on the {kind} toast"), p.text, toned.tint));
        pairs.push((format!("button text on {kind}"), toned.on, toned.colour));
        pairs.push((
            format!("button text on {kind} pressed"),
            toned.on,
            toned.pressed,
        ));
    }
    pairs.extend(
        p.swatches
            .iter()
            .enumerate()
            .map(|(index, swatch)| (format!("initials on fill {index}"), swatch.ink, swatch.fill)),
    );
    pairs
}

fn ring_pairs(palette: &Palette) -> Vec<(&'static str, Hsla, Hsla)> {
    let p = palette;
    vec![
        ("ring on the window", p.accent, p.window),
        ("ring on a box", p.accent, p.raised),
        ("ring on the band", p.accent, p.band),
        ("ring on the track", p.accent, p.track),
        ("ring beside a chosen segment", p.accent, p.thumb),
        ("ring on a hovered tile", p.accent, p.hover),
        ("ring on a selected tile", p.accent, p.selected),
        ("ring on a highlighted row", p.accent, p.hover_popover),
        ("ring on the info toast", p.accent, p.toasts.info.tint),
        ("ring on the success toast", p.accent, p.toasts.success.tint),
        ("ring on the error toast", p.accent, p.toasts.error.tint),
    ]
}

#[test]
fn every_text_colour_reads_at_least_four_and_a_half_to_one_on_its_surface_in_both_themes() {
    for palette in [light(), dark()] {
        for (pair, text, ground) in text_pairs(&palette) {
            let ratio = contrast(text, ground);
            assert!(ratio >= TEXT, "{pair} reads {ratio:.2}");
        }
    }
}

#[test]
fn the_focus_ring_stands_at_least_three_to_one_against_every_surface_it_touches() {
    for palette in [light(), dark()] {
        for (pair, ring, ground) in ring_pairs(&palette) {
            let ratio = contrast(ring, ground);
            assert!(ratio >= RING, "{pair} reads {ratio:.2}");
        }
    }
}
