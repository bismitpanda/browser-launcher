#[cfg(test)]
mod tests;

use gpui_kit::component::ActiveTheme;
use gpui_kit::{App, BoxShadow, Hsla, Pixels, point, rgb};

use crate::metrics::{HAIRLINE, SHADOW_FAR, SHADOW_NEAR};

pub const SWATCHES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    pub fill: Hsla,
    pub ink: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub window: Hsla,
    pub raised: Hsla,
    pub thumb: Hsla,
    pub track: Hsla,
    pub cap: Hsla,
    pub hover: Hsla,
    pub hover_popover: Hsla,
    pub band: Hsla,
    pub error_band: Hsla,
    pub line: Hsla,
    pub line_popover: Hsla,
    pub line_box: Hsla,
    pub edge: Hsla,
    pub edge_soft: Hsla,
    pub text: Hsla,
    pub secondary: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub error: Hsla,
    pub tip: Hsla,
    pub tip_text: Hsla,
    pub tip_cap: Hsla,
    pub selected: Hsla,
    pub cap_selected: Hsla,
    pub shadow_far: Hsla,
    pub shadow_near: Hsla,
    pub swatches: [Swatch; SWATCHES],
    pub toasts: Toasts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toned {
    pub colour: Hsla,
    pub tint: Hsla,
    pub line: Hsla,
    pub pressed: Hsla,
    pub on: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toasts {
    pub info: Toned,
    pub success: Toned,
    pub error: Toned,
}

fn toned(colour: u32, tint: u32, line: u32, pressed: u32, on: u32) -> Toned {
    Toned {
        colour: hex(colour),
        tint: hex(tint),
        line: hex(line),
        pressed: hex(pressed),
        on: hex(on),
    }
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn swatches(pairs: [(u32, u32); SWATCHES]) -> [Swatch; SWATCHES] {
    pairs.map(|(fill, ink)| Swatch {
        fill: hex(fill),
        ink: hex(ink),
    })
}

#[must_use]
pub fn light() -> Palette {
    Palette {
        window: hex(0x00F7_F7F9),
        raised: hex(0x00FD_FDFE),
        thumb: hex(0x00FD_FDFE),
        track: hex(0x00EC_EDF0),
        cap: hex(0x00E8_E9EC),
        hover: hex(0x00ED_EEF1),
        hover_popover: hex(0x00EE_EFF2),
        band: hex(0x00EE_EFF2),
        error_band: hex(0x00F3_E7E9),
        line: hex(0x00E2_E3E7),
        line_popover: hex(0x00E8_E9EC),
        line_box: hex(0x00EC_EDF0),
        edge: hex(0x00D0_D2D8),
        edge_soft: hex(0x00E0_E1E5),
        text: hex(0x001C_1E23),
        secondary: hex(0x005A_5E67),
        accent: hex(0x0026_62C9),
        on_accent: hex(0x00FD_FDFE),
        error: hex(0x00BF_2A2F),
        tip: hex(0x002B_2D32),
        tip_text: hex(0x00F1_F2F4),
        tip_cap: hex(0x0041_444B),
        selected: hex(0x00E0_E7F4),
        cap_selected: hex(0x00CF_DBF0),
        shadow_far: hex(0x0014_161C).alpha(0.14),
        shadow_near: hex(0x0014_161C).alpha(0.08),
        swatches: swatches([
            (0x00FC_CCC7, 0x007A_3430),
            (0x00F3_D2B4, 0x0071_3F00),
            (0x00DE_DCB2, 0x0056_4F00),
            (0x00C0_E4C6, 0x0019_5C2E),
            (0x00AF_E5E4, 0x0000_5D5E),
            (0x00B7_E0F9, 0x0000_547B),
            (0x00CE_D7FE, 0x003E_4783),
            (0x00EA_CEF0, 0x0065_396F),
        ]),
        toasts: Toasts {
            info: toned(
                0x0026_62C9,
                0x00E8_EEF9,
                0x0055_84D5,
                0x0022_55AC,
                0x00FD_FDFE,
            ),
            success: toned(
                0x001D_7A46,
                0x00E7_F0EC,
                0x004E_976E,
                0x001B_693E,
                0x00FD_FDFE,
            ),
            error: toned(
                0x00BF_2A2F,
                0x00F7_E8E9,
                0x00CD_585D,
                0x00A3_262A,
                0x00FD_FDFE,
            ),
        },
    }
}

#[must_use]
pub fn dark() -> Palette {
    Palette {
        window: hex(0x0026_272B),
        raised: hex(0x002E_2F34),
        thumb: hex(0x003E_3F45),
        track: hex(0x002F_3035),
        cap: hex(0x0034_353A),
        hover: hex(0x0030_3136),
        hover_popover: hex(0x0039_3A40),
        band: hex(0x002C_2D31),
        error_band: hex(0x003C_3134),
        line: hex(0x0036_373C),
        line_popover: hex(0x003C_3D43),
        line_box: hex(0x0038_393E),
        edge: hex(0x0046_484E),
        edge_soft: hex(0x003B_3C42),
        text: hex(0x00E8_E9EC),
        secondary: hex(0x00A7_ABB3),
        accent: hex(0x006E_A4F5),
        on_accent: hex(0x0016_181C),
        error: hex(0x00FF_8F8A),
        tip: hex(0x0045_464D),
        tip_text: hex(0x00F1_F2F4),
        tip_cap: hex(0x005A_5B63),
        selected: hex(0x0034_4053),
        cap_selected: hex(0x003C_4C68),
        shadow_far: hex(0x0000_0000).alpha(0.45),
        shadow_near: hex(0x0000_0000).alpha(0.3),
        swatches: swatches([
            (0x0087_534F, 0x00FF_E7E4),
            (0x007F_5B37, 0x00FD_EBDA),
            (0x0069_6634, 0x00F1_F0D9),
            (0x0045_6F4E, 0x00E1_F5E4),
            (0x0028_7070, 0x00D8_F5F5),
            (0x0038_6A86, 0x00DC_F2FF),
            (0x0057_608B, 0x00E8_EDFF),
            (0x0075_567C, 0x00F8_E8FB),
        ]),
        toasts: Toasts {
            info: toned(
                0x006E_A4F5,
                0x0034_3B47,
                0x0054_75A8,
                0x0085_B3F7,
                0x0016_181C,
            ),
            success: toned(
                0x005F_C98A,
                0x0033_3E3D,
                0x004B_8B68,
                0x0079_D29D,
                0x0016_181C,
            ),
            error: toned(
                0x00FF_8F8A,
                0x0043_393D,
                0x00AB_6968,
                0x00FF_A19D,
                0x0016_181C,
            ),
        },
    }
}

#[must_use]
pub fn of(dark_mode: bool) -> Palette {
    if dark_mode { dark() } else { light() }
}

#[must_use]
pub fn current(cx: &App) -> Palette {
    of(cx.theme().is_dark())
}

impl Palette {
    #[must_use]
    pub fn shadow(&self) -> Vec<BoxShadow> {
        let layer = |color, (lift, blur)| BoxShadow {
            color,
            offset: point(Pixels::ZERO, lift),
            blur_radius: blur,
            spread_radius: Pixels::ZERO,
            inset: false,
        };
        vec![
            layer(self.shadow_far, SHADOW_FAR),
            layer(self.shadow_near, SHADOW_NEAR),
        ]
    }

    #[must_use]
    pub const fn outline(&self) -> BoxShadow {
        BoxShadow {
            color: self.edge_soft,
            offset: point(Pixels::ZERO, Pixels::ZERO),
            blur_radius: Pixels::ZERO,
            spread_radius: HAIRLINE,
            inset: false,
        }
    }
}
