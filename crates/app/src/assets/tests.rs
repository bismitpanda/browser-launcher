use browser_launcher_core::layout::FolderIcon;
use gpui_kit::AssetSource;
use gpui_kit::assets::IconName;

use super::{AppAssets, folder_icon};
use crate::settings_view::{SORT_CHOICES, SPACING_CHOICES};

#[test]
fn every_folder_icon_is_a_file_the_window_can_draw() {
    for icon in FolderIcon::ALL {
        let path = folder_icon(icon).path();
        assert!(
            matches!(AppAssets.load(&path), Ok(Some(bytes)) if !bytes.is_empty()),
            "{icon:?} names {path}, which the window's icons do not hold"
        );
    }
}

#[test]
fn every_window_button_glyph_is_a_file_the_window_can_draw() {
    for icon in [
        IconName::WindowMinimize,
        IconName::WindowMaximize,
        IconName::WindowRestore,
        IconName::WindowClose,
    ] {
        let path = icon.path();
        assert!(
            matches!(AppAssets.load(&path), Ok(Some(bytes)) if !bytes.is_empty()),
            "{icon:?} names {path}, which the window's icons do not hold"
        );
    }
}

#[test]
fn every_icon_of_the_grid_settings_is_a_file_the_window_can_draw() {
    let icons = SPACING_CHOICES
        .map(|(_, _, icon, _)| icon)
        .into_iter()
        .chain(SORT_CHOICES.map(|(_, _, icon, _)| icon));
    for icon in icons {
        let path = icon.path();
        assert!(
            matches!(AppAssets.load(&path), Ok(Some(bytes)) if !bytes.is_empty()),
            "{icon:?} names {path}, which the window's icons do not hold"
        );
    }
}
