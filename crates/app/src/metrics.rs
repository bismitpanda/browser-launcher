#[cfg(test)]
mod tests;

use browser_launcher_core::settings::Spacing;
use gpui_kit::{Pixels, px};

pub const SPACE_2XS: Pixels = px(2.);
pub const SPACE_XS: Pixels = px(4.);
pub const SPACE_S: Pixels = px(6.);
pub const SPACE_M: Pixels = px(8.);
pub const SPACE_L: Pixels = px(10.);
pub const SPACE_XL: Pixels = px(12.);
pub const SPACE_2XL: Pixels = px(16.);
pub const SPACE_3XL: Pixels = px(20.);
pub const HAIRLINE: Pixels = px(1.);

pub const RADIUS_XS: Pixels = px(4.);
pub const RADIUS_S: Pixels = px(5.);
pub const RADIUS_M: Pixels = px(6.);
pub const RADIUS: Pixels = px(8.);
pub const TILE_RADIUS: Pixels = px(10.);
pub const POPOVER_RADIUS: Pixels = px(12.);
pub const CARD_RADIUS: Pixels = TILE_RADIUS;

pub const OPENING_WIDTH: Pixels = px(796.);
pub const OPENING_HEIGHT: Pixels = px(580.);
pub const LOWEST_HEIGHT: Pixels = px(400.);
pub const GUTTER: Pixels = SPACE_3XL;

pub const TILE_WIDTH: Pixels = px(108.);
pub const RING: Pixels = SPACE_2XS;
pub const AVATAR_TOP: Pixels = SPACE_M;
pub const BADGE_OUT: Pixels = SPACE_XS;
pub const NAME_GAP: Pixels = px(15.);
pub const NAME_LINE: Pixels = px(15.);
pub const DIGIT: Pixels = px(16.);

pub const TEXT: Pixels = px(13.);
pub const SMALL: Pixels = px(12.);
pub const SEARCH_TEXT: Pixels = px(14.);
pub const LINE: Pixels = px(16.);
pub const INITIALS_LINE: Pixels = px(20.);

pub const BAR: Pixels = px(44.);
pub const SEARCH_BAR: Pixels = px(560.);
pub const EDGE_GAP: Pixels = SPACE_XS;
pub const EDGE_FADE: Pixels = SPACE_XL;
pub const SEGMENT: Pixels = px(28.);
pub const SMALL_SEGMENT: Pixels = px(24.);
pub const SMALL_ICON: Pixels = px(14.);
pub const ICON: Pixels = px(16.);
pub const ICON_BUTTON: Pixels = px(28.);
pub const CAP: Pixels = px(20.);
pub const CAP_ICON: Pixels = px(12.);
pub const FOOTER: Pixels = px(44.);
pub const CARD: Pixels = px(40.);
pub const CARD_INSET: Pixels = SPACE_XL;
pub const CARD_INSET_BESIDE_BUTTON: Pixels = SPACE_S;
pub const CARD_GAP: Pixels = SPACE_XL;
pub const CHECK_INSET: Pixels = SPACE_M;
pub const CHECK_GAP: Pixels = SPACE_M;
pub const CHECK_MARK: Pixels = px(12.);
pub const CHECK_EDGE: Pixels = px(1.5);

pub const MENU_WIDTH: Pixels = px(280.);
pub const SUBMENU_WIDTH: Pixels = px(200.);
pub const SUBMENU_WIDEST: Pixels = px(248.);
pub const MENU_ROW: Pixels = px(32.);
pub const TIP_GAP: Pixels = SPACE_S;
pub const TIP_MARGIN: Pixels = SPACE_XL;
pub const TIP_WIDE: Pixels = px(480.);
pub const TIP_SKIPPED: Pixels = px(400.);
pub const TIP_REASON: Pixels = px(340.);
pub const TIP_MOST: Pixels = px(360.);
pub const TIP_PATH: Pixels = px(560.);
pub const NAME_TILE_LIFT: Pixels = px(-4.);
pub const FOCUS_RING: Pixels = SPACE_2XS;
pub const SWITCH_RADIUS: Pixels = px(10.);
pub const REVEAL_MARGIN: Pixels = SPACE_2XL;

pub const HEADING: Pixels = px(16.);
pub const HEADING_LINE: Pixels = px(20.);
pub const VIEW_COLUMN: Pixels = px(584.);
pub const BOX_RADIUS: Pixels = TILE_RADIUS;
pub const ROW: Pixels = px(40.);
pub const GROUP_LABEL: Pixels = px(20.);
pub const FIELD: Pixels = px(28.);
pub const FORM_LABEL: Pixels = px(84.);
pub const FORM_ROW: Pixels = px(36.);
pub const PRIMARY: Pixels = px(32.);
pub const ICON_SEGMENTS: Pixels = px(32.);
pub const DOMAIN: Pixels = px(160.);
pub const SAMPLE_WIDTH: Pixels = px(176.);
pub const SAMPLE_HEIGHT: Pixels = px(136.);
pub const RADIO: Pixels = px(16.);
pub const RADIO_DOT: Pixels = px(8.);
pub const MARK: Pixels = px(14.);
pub const FIELD_ICON: Pixels = px(16.);
pub const CLEAR: Pixels = px(20.);
pub const ICON_MENU_WIDTH: Pixels = px(232.);
pub const FILTER_ON_LINE_MOST: Pixels = px(600.);
pub const FILTER_LABEL: Pixels = px(100.);
pub const PATH_NAME_LEAST: Pixels = px(60.);
pub const MORE_MENU_WIDTH: Pixels = px(264.);
pub const FOOTER_BROWSER: Pixels = px(200.);
pub const FOOTER_PROFILE: Pixels = px(160.);
pub const NAME_FIELD: Pixels = px(240.);
pub const NAME_FIELD_LIFT: Pixels = HAIRLINE;
pub const NAME_FIELD_MARGIN: Pixels = SPACE_XL;
pub const LOCAL_NAME: Pixels = px(180.);
pub const MINI_BADGE: Pixels = SPACE_XL;
pub const MINI_AVATAR: Pixels = px(24.);
pub const GLYPH: Pixels = px(56.);
pub const GLYPH_ICON: Pixels = px(24.);
pub const SENTENCE_MOST: Pixels = px(480.);
pub const UNDER_SENTENCE: Pixels = px(480.);
pub const REASONS: Pixels = px(440.);
pub const REASON_ICON: Pixels = px(20.);
pub const CHOOSER_WIDTH: Pixels = px(228.);
pub const CHOOSER_CELL: Pixels = px(32.);
pub const CHOOSER_COLUMNS: usize = 6;
// NOTE: the kit's `SHADOW_SIZE` on Linux, kept private; the window's minimum is set before it exists.
pub const WINDOW_SHADOW: Pixels = px(20.);
pub const SHADOW_FAR: (Pixels, Pixels) = (px(8.), px(24.));
pub const SHADOW_NEAR: (Pixels, Pixels) = (px(1.), px(3.));

// NOTE: X11 sizes a window in whole device pixels, so 796 at a fractional scale reads back as 795.84.
const ROUNDING: Pixels = px(1.);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tiles {
    pub per_row: u16,
    pub disc: Pixels,
    pub badge: Pixels,
    pub initials: Pixels,
    pub height: Pixels,
    pub mark: Pixels,
    pub mark_glyph: Pixels,
    pub person: Pixels,
}

impl Tiles {
    #[must_use]
    pub fn badge_offset(self) -> Pixels {
        self.disc - self.badge + BADGE_OUT
    }

    #[must_use]
    pub fn name_top(self) -> Pixels {
        self.disc + NAME_GAP
    }
}

#[must_use]
pub const fn tiles(spacing: Spacing) -> Tiles {
    match spacing {
        Spacing::Compact => Tiles {
            per_row: 7,
            disc: px(48.),
            badge: px(18.),
            initials: px(16.),
            height: px(96.),
            mark: px(14.),
            mark_glyph: px(12.),
            person: px(46.),
        },
        Spacing::Comfortable => Tiles {
            per_row: 6,
            disc: px(56.),
            badge: px(21.),
            initials: px(19.),
            height: px(112.),
            mark: px(16.),
            mark_glyph: px(14.),
            person: px(54.),
        },
        Spacing::Spacious => Tiles {
            per_row: 5,
            disc: px(67.),
            badge: px(25.),
            initials: px(22.),
            height: px(134.),
            mark: px(20.),
            mark_glyph: px(17.),
            person: px(64.),
        },
    }
}

#[must_use]
pub fn columns(width: Pixels, tiles: Tiles) -> usize {
    let row = OPENING_WIDTH - GUTTER * 2.;
    let room = (width - GUTTER * 2. + ROUNDING) * f32::from(tiles.per_row);
    let mut columns = 0;
    let mut needed = row;
    while needed <= room {
        columns += 1;
        needed += row;
    }
    columns.max(1)
}

#[must_use]
pub fn cell(width: Pixels, columns: usize) -> Pixels {
    (width - GUTTER * 2.) / f32::from(u16::try_from(columns.max(1)).unwrap_or(u16::MAX))
}

#[must_use]
pub fn name_field_left(column: usize, cell: Pixels, width: Pixels) -> Pixels {
    let tile_left = GUTTER + cell * f32::from(u16::try_from(column).unwrap_or(u16::MAX));
    let centred = tile_left + (cell - NAME_FIELD) / 2.;
    let last = (width - NAME_FIELD_MARGIN - NAME_FIELD).max(NAME_FIELD_MARGIN);
    centred.clamp(NAME_FIELD_MARGIN, last) - tile_left
}

#[must_use]
pub fn submenu_width(widest_row: Pixels) -> Pixels {
    widest_row.clamp(SUBMENU_WIDTH, SUBMENU_WIDEST)
}
