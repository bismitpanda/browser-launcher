use browser_launcher_core::settings::Theme;
use gpui_kit::WindowAppearance;
use gpui_kit::component::ThemeMode;

use super::{THEMES, label, mode};

#[test]
fn the_system_theme_follows_a_dark_system_appearance() {
    assert_eq!(mode(Theme::System, WindowAppearance::Dark), ThemeMode::Dark);
}

#[test]
fn the_system_theme_follows_a_light_system_appearance() {
    assert_eq!(
        mode(Theme::System, WindowAppearance::Light),
        ThemeMode::Light
    );
}

#[test]
fn the_light_theme_stays_light_under_a_dark_system_appearance() {
    assert_eq!(mode(Theme::Light, WindowAppearance::Dark), ThemeMode::Light);
}

#[test]
fn the_dark_theme_stays_dark_under_a_light_system_appearance() {
    assert_eq!(mode(Theme::Dark, WindowAppearance::Light), ThemeMode::Dark);
}

#[test]
fn the_theme_control_offers_the_system_theme_then_light_then_dark() {
    assert_eq!(THEMES.map(label), ["Same as the system", "Light", "Dark"]);
}
