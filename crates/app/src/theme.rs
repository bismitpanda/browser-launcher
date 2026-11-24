use browser_launcher_core::settings::Theme;
use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Window, WindowAppearance, transparent_black};

use crate::metrics::{POPOVER_RADIUS, RADIUS};
use crate::palette::{self, Palette};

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

pub fn apply(theme: Theme, family: Option<&'static str>, window: &mut Window, cx: &mut App) {
    let mode = mode(theme, window.appearance());
    KitTheme::change(mode, Some(window), cx);
    let palette = palette::of(mode.is_dark());
    KitTheme::update(cx, |kit| {
        if let Some(family) = family {
            kit.font_family = family.into();
        }
        paint(kit, &palette);
    });
}

fn paint(kit: &mut KitTheme, palette: &Palette) {
    let Palette {
        window,
        raised,
        track,
        thumb,
        hover,
        hover_popover,
        line,
        edge,
        edge_soft,
        text,
        secondary,
        accent,
        on_accent,
        error,
        selected,
        toasts,
        ..
    } = *palette;
    kit.radius = RADIUS;
    kit.radius_lg = POPOVER_RADIUS;
    let colours = &mut kit.colors;
    colours.background = window;
    colours.foreground = text;
    colours.border = line;
    colours.input = edge;
    colours.ring = accent;
    colours.caret = text;
    colours.selection = accent.alpha(0.28);
    colours.popover = raised;
    colours.popover_foreground = text;
    colours.primary = accent;
    colours.primary_hover = accent.opacity(0.9);
    colours.primary_active = accent.opacity(0.8);
    colours.primary_foreground = on_accent;
    colours.button_primary = toasts.info.colour;
    colours.button_primary_hover = toasts.info.pressed;
    colours.button_primary_active = toasts.info.pressed;
    colours.button_primary_foreground = toasts.info.on;
    colours.success = toasts.success.colour;
    colours.button_success = toasts.success.colour;
    colours.button_success_hover = toasts.success.pressed;
    colours.button_success_active = toasts.success.pressed;
    colours.button_success_foreground = toasts.success.on;
    colours.secondary = track;
    colours.secondary_hover = hover;
    colours.secondary_active = hover_popover;
    colours.secondary_foreground = text;
    colours.button = raised;
    colours.button_hover = hover;
    colours.button_active = hover_popover;
    colours.button_foreground = text;
    colours.muted = track;
    colours.muted_foreground = secondary;
    colours.accent = hover_popover;
    colours.accent_foreground = text;
    colours.danger = error;
    colours.danger_hover = error.opacity(0.9);
    colours.danger_active = error.opacity(0.8);
    colours.danger_foreground = on_accent;
    colours.button_danger = toasts.error.colour;
    colours.button_danger_hover = toasts.error.pressed;
    colours.button_danger_active = toasts.error.pressed;
    colours.button_danger_foreground = toasts.error.on;
    colours.link = accent;
    colours.link_hover = accent;
    colours.link_active = accent;
    colours.list = window;
    colours.list_even = window;
    colours.list_head = window;
    colours.list_hover = hover;
    colours.list_active = selected;
    colours.list_active_border = accent;
    colours.switch = edge;
    colours.switch_thumb = raised;
    colours.slider_bar = accent;
    colours.slider_thumb = raised;
    colours.tab = transparent_black();
    colours.tab_active = thumb;
    colours.tab_active_foreground = text;
    colours.tab_bar = track;
    colours.tab_bar_segmented = track;
    colours.tab_foreground = secondary;
    colours.title_bar = window;
    colours.title_bar_border = line;
    colours.scrollbar = transparent_black();
    colours.scrollbar_thumb = secondary.alpha(0.45);
    colours.scrollbar_thumb_hover = secondary.alpha(0.7);
    colours.group_box = raised;
    colours.group_box_foreground = text;
    colours.description_list_label = track;
    colours.description_list_label_foreground = secondary;
    colours.drag_border = accent;
    colours.drop_target = accent.alpha(0.2);
    colours.skeleton = track;
    colours.accordion = raised;
    colours.sidebar = window;
    colours.sidebar_foreground = text;
    colours.sidebar_border = line;
    colours.sidebar_accent = hover;
    colours.sidebar_accent_foreground = text;
    colours.sidebar_primary = accent;
    colours.sidebar_primary_foreground = on_accent;
    colours.status_bar = window;
    colours.status_bar_border = line;
    colours.table = window;
    colours.table_even = window;
    colours.table_head = window;
    colours.table_head_foreground = secondary;
    colours.table_hover = hover;
    colours.table_active = selected;
    colours.table_active_border = accent;
    colours.table_row_border = edge_soft;
}
