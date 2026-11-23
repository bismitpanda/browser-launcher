#[cfg(test)]
mod tests;

use browser_launcher_core::settings::Theme;
use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Window, WindowAppearance};

pub const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

#[must_use]
pub const fn label(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "Same as the system",
        Theme::Light => "Light",
        Theme::Dark => "Dark",
    }
}

#[must_use]
pub fn mode(theme: Theme, appearance: WindowAppearance) -> ThemeMode {
    match theme {
        Theme::System => appearance.into(),
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
    }
}

pub fn apply(theme: Theme, window: &mut Window, cx: &mut App) {
    KitTheme::change(mode(theme, window.appearance()), Some(window), cx);
}
