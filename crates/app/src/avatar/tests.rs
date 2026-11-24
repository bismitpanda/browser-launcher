use gpui_kit::{Hsla, Rgba};

use super::initials;
use crate::palette::{dark, light};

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

#[test]
fn initials_are_the_first_letters_of_the_first_two_words() {
    for (name, expected) in [
        ("Work", "W"),
        ("Client: Tessel", "CT"),
        ("Testing a second time", "TA"),
        ("Überprüfung", "Ü"),
        ("mary-jane watson", "MJ"),
        ("  ", ""),
    ] {
        assert_eq!(initials(name), expected, "for {name:?}");
    }
}

#[test]
fn every_initial_colour_reads_at_least_four_and_a_half_to_one_on_its_fill_in_both_themes() {
    for palette in [light(), dark()] {
        for colours in palette.swatches {
            assert!(
                contrast(colours.ink, colours.fill) >= 4.5,
                "{colours:?} reads {}",
                contrast(colours.ink, colours.fill)
            );
        }
    }
}
