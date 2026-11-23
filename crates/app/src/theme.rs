#[cfg(test)]
mod tests;

use browser_launcher_core::settings::Theme;
use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Window, WindowAppearance};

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
