use browser_launcher_core::firefox::css_colour;
use browser_launcher_core::picture::ArgbColor;
use proptest::prelude::*;

fn colour(text: &str) -> Option<u32> {
    css_colour(text).map(|colour| colour.0)
}

#[test]
fn the_colours_firefox_writes_for_its_default_theme_are_read() {
    assert_eq!(colour("rgb(21,20,26)"), Some(0xFF15_141A));
    assert_eq!(colour("rgba(28, 27, 34, 1)"), Some(0xFF1C_1B22));
    assert_eq!(colour("rgba(240, 240, 244, 0.5)"), Some(0x80F0_F0F4));
}

#[test]
fn hexadecimal_colours_of_three_four_six_and_eight_digits_are_read() {
    assert_eq!(colour("#F9F9FB"), Some(0xFFF9_F9FB));
    assert_eq!(colour("#abc"), Some(0xFFAA_BBCC));
    assert_eq!(colour("#abc8"), Some(0x88AA_BBCC));
    assert_eq!(colour("#11223344"), Some(0x4411_2233));
}

#[test]
fn the_space_separated_form_with_a_slash_before_the_alpha_is_read() {
    assert_eq!(colour("rgb(255 233 200 / 50%)"), Some(0x80FF_E9C8));
}

#[test]
fn percentages_for_the_channels_are_read() {
    assert_eq!(colour("rgb(100%, 0%, 50%)"), Some(0xFFFF_0080));
}

#[test]
fn hue_saturation_and_lightness_are_turned_into_red_green_and_blue() {
    assert_eq!(colour("hsl(120, 100%, 25%)"), Some(0xFF00_8000));
    assert_eq!(colour("hsla(0.5turn 100% 50% / 0.25)"), Some(0x4000_FFFF));
    assert_eq!(colour("hsl(-120deg, 100%, 50%)"), Some(0xFF00_00FF));
}

#[test]
fn named_colours_are_read_whatever_their_case() {
    assert_eq!(colour("White"), Some(0xFFFF_FFFF));
    assert_eq!(colour("rebeccapurple"), Some(0xFF66_3399));
    assert_eq!(colour("transparent"), Some(0x0000_0000));
}

#[test]
fn text_that_is_no_colour_is_not_read() {
    for text in [
        "",
        "context-fill",
        "#12345",
        "#ggg",
        "rgb(1, 2)",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(nan, 1, 2)",
        "rgb(inf, 1, 2)",
        "url(#a)",
        "var(--toolbar-color)",
        "rgb(1, 2, 3",
    ] {
        assert_eq!(colour(text), None, "{text:?}");
    }
}

proptest! {
    #[test]
    fn every_eight_digit_hexadecimal_colour_reads_back_as_written(value: u32) {
        let [red, green, blue, alpha] = value.to_be_bytes();
        let text = format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}");

        prop_assert_eq!(
            css_colour(&text),
            Some(ArgbColor(u32::from_be_bytes([alpha, red, green, blue])))
        );
    }

    #[test]
    fn every_opaque_rgb_colour_reads_back_as_written(red: u8, green: u8, blue: u8) {
        let text = format!("rgb({red}, {green}, {blue})");

        prop_assert_eq!(
            css_colour(&text),
            Some(ArgbColor(u32::from_be_bytes([0xFF, red, green, blue])))
        );
    }
}
