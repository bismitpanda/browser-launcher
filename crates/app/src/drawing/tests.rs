use browser_launcher_core::firefox::STANDARD_AVATARS;
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint};

use super::{FIREFOX_AVATARS, icon_path, svg};

const MINT: Paint = Paint {
    fill: ArgbColor(0xFFD3_F2EC),
    ink: ArgbColor(0xFF0B_5B53),
};

#[test]
fn the_launcher_ships_a_drawing_for_every_avatar_firefox_offers() {
    let shipped: Vec<&str> = FIREFOX_AVATARS.iter().map(|(name, ..)| *name).collect();

    assert_eq!(shipped, STANDARD_AVATARS);
}

#[test]
fn every_shipped_firefox_drawing_paints_its_disc_and_its_glyph_with_the_profiles_colours() {
    for (name, twenty, forty_eight) in FIREFOX_AVATARS {
        for drawing in [twenty, forty_eight] {
            assert_eq!(
                drawing.matches("fill=\"context-fill\"").count(),
                1,
                "{name}"
            );
            assert!(drawing.contains("fill=\"context-stroke\""), "{name}");
            assert!(drawing.contains("Mozilla Public"), "{name}");
        }
    }
}

#[test]
fn a_firefox_drawing_takes_the_theme_background_for_its_disc_and_the_foreground_for_its_glyph() {
    let drawn = svg(Drawing::Firefox("book"), MINT, 48.0).unwrap();

    assert!(drawn.contains(r##"fill="#D3F2EC" fill-opacity="1.000""##));
    assert!(drawn.contains(r##"fill="#0B5B53" fill-opacity="1.000""##));
    assert!(!drawn.contains("context-"));
}

#[test]
fn a_theme_colour_that_is_partly_transparent_keeps_its_transparency() {
    let paint = Paint {
        fill: ArgbColor(0x8011_2233),
        ink: ArgbColor(0x0044_5566),
    };

    let drawn = svg(Drawing::Firefox("star"), paint, 48.0).unwrap();

    assert!(drawn.contains(r##"fill="#112233" fill-opacity="0.502""##));
    assert!(drawn.contains(r##"fill="#445566" fill-opacity="0.000""##));
}

#[test]
fn a_small_disc_takes_mozillas_twenty_pixel_drawing_and_a_tile_its_forty_eight_pixel_one() {
    let small = svg(Drawing::Firefox("leaf"), MINT, 24.0).unwrap();
    let large = svg(Drawing::Firefox("leaf"), MINT, 48.0).unwrap();

    assert!(small.contains(r#"viewBox="0 0 20 20""#), "{small}");
    assert!(large.contains(r#"viewBox="0 0 48 48""#), "{large}");
}

#[test]
fn an_avatar_name_with_no_drawing_draws_nothing() {
    assert_eq!(svg(Drawing::Firefox("lantern"), MINT, 48.0), None);
}

#[test]
fn each_vector_icon_command_becomes_the_svg_command_of_the_same_meaning() {
    let icon = "// Copyright\n\nCANVAS_DIMENSIONS, 20,\nFILL_RULE_NONZERO,\nMOVE_TO, 4.94f, 14.06f,\nR_ARC_TO, 8.24f, 8.24f, 0, 0, 1, 2.41f, -1.18f,\nARC_TO, 9.14f, 9.14f, 0, 0, 1, 10, 12.5f,\nR_CUBIC_TO, 0.92f, 0, 1.8f, 0.13f, 2.66f, 0.39f,\nCUBIC_TO, 13.34f, 4.13f, 11.81f, 3.5f, 10, 3.5f,\nCLOSE,\nR_MOVE_TO, 2.94f, -3.44f,\nCLOSE";

    assert_eq!(
        icon_path(icon),
        Some((
            20.0,
            "M 4.94 14.06 a 8.24 8.24 0 0 1 2.41 -1.18 A 9.14 9.14 0 0 1 10 12.5 c 0.92 0 1.8 0.13 2.66 0.39 C 13.34 4.13 11.81 3.5 10 3.5 Z m 2.94 -3.44 Z"
                .to_owned()
        ))
    );
}

#[test]
fn a_vector_icon_with_a_command_the_launcher_does_not_know_draws_nothing() {
    assert_eq!(
        icon_path("CANVAS_DIMENSIONS, 20,\nMOVE_TO, 1, 1,\nPATH_COLOR_ARGB, 0xFF, 0, 0, 0,\nCLOSE"),
        None
    );
}

#[test]
fn a_vector_icon_command_short_of_its_numbers_draws_nothing() {
    assert_eq!(icon_path("CANVAS_DIMENSIONS, 20,\nMOVE_TO, 1"), None);
}

#[test]
fn chromes_mark_sits_at_half_the_disc_in_its_middle_on_the_fill_colour() {
    let drawn = svg(Drawing::ChromiumPlaceholder, MINT, 48.0).unwrap();

    assert!(drawn.contains(r#"viewBox="0 0 40 40""#), "{drawn}");
    assert!(
        drawn.contains(r##"<circle cx="20" cy="20" r="20" fill="#D3F2EC" fill-opacity="1.000"/>"##),
        "{drawn}"
    );
    assert!(drawn.contains(r#"transform="translate(10 10)""#), "{drawn}");
    assert!(
        drawn.contains(r##"fill="#0B5B53" fill-opacity="1.000"/></svg>"##),
        "{drawn}"
    );
}

#[test]
fn the_shipped_chromium_mark_is_read_whole() {
    let (canvas, path) = icon_path(super::ACCOUNT_CIRCLE).unwrap();

    assert_eq!(canvas, 20.0);
    assert!(
        path.starts_with("M 4.94 14.06 a 8.24 8.24 0 0 1 2.41 -1.18"),
        "{path}"
    );
    assert!(path.ends_with("M 10 8.5 Z m 0 6.65 Z"), "{path}");
}
