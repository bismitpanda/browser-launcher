use crate::picture::ArgbColor;

const TRANSPARENT: &str = "transparent";
const DEGREES_PER_TURN: f64 = 360.0;

const NAMED: [(&str, u32); 148] = [
    ("aliceblue", 0xFFF0_F8FF),
    ("antiquewhite", 0xFFFA_EBD7),
    ("aqua", 0xFF00_FFFF),
    ("aquamarine", 0xFF7F_FFD4),
    ("azure", 0xFFF0_FFFF),
    ("beige", 0xFFF5_F5DC),
    ("bisque", 0xFFFF_E4C4),
    ("black", 0xFF00_0000),
    ("blanchedalmond", 0xFFFF_EBCD),
    ("blue", 0xFF00_00FF),
    ("blueviolet", 0xFF8A_2BE2),
    ("brown", 0xFFA5_2A2A),
    ("burlywood", 0xFFDE_B887),
    ("cadetblue", 0xFF5F_9EA0),
    ("chartreuse", 0xFF7F_FF00),
    ("chocolate", 0xFFD2_691E),
    ("coral", 0xFFFF_7F50),
    ("cornflowerblue", 0xFF64_95ED),
    ("cornsilk", 0xFFFF_F8DC),
    ("crimson", 0xFFDC_143C),
    ("cyan", 0xFF00_FFFF),
    ("darkblue", 0xFF00_008B),
    ("darkcyan", 0xFF00_8B8B),
    ("darkgoldenrod", 0xFFB8_860B),
    ("darkgray", 0xFFA9_A9A9),
    ("darkgreen", 0xFF00_6400),
    ("darkgrey", 0xFFA9_A9A9),
    ("darkkhaki", 0xFFBD_B76B),
    ("darkmagenta", 0xFF8B_008B),
    ("darkolivegreen", 0xFF55_6B2F),
    ("darkorange", 0xFFFF_8C00),
    ("darkorchid", 0xFF99_32CC),
    ("darkred", 0xFF8B_0000),
    ("darksalmon", 0xFFE9_967A),
    ("darkseagreen", 0xFF8F_BC8F),
    ("darkslateblue", 0xFF48_3D8B),
    ("darkslategray", 0xFF2F_4F4F),
    ("darkslategrey", 0xFF2F_4F4F),
    ("darkturquoise", 0xFF00_CED1),
    ("darkviolet", 0xFF94_00D3),
    ("deeppink", 0xFFFF_1493),
    ("deepskyblue", 0xFF00_BFFF),
    ("dimgray", 0xFF69_6969),
    ("dimgrey", 0xFF69_6969),
    ("dodgerblue", 0xFF1E_90FF),
    ("firebrick", 0xFFB2_2222),
    ("floralwhite", 0xFFFF_FAF0),
    ("forestgreen", 0xFF22_8B22),
    ("fuchsia", 0xFFFF_00FF),
    ("gainsboro", 0xFFDC_DCDC),
    ("ghostwhite", 0xFFF8_F8FF),
    ("gold", 0xFFFF_D700),
    ("goldenrod", 0xFFDA_A520),
    ("gray", 0xFF80_8080),
    ("green", 0xFF00_8000),
    ("greenyellow", 0xFFAD_FF2F),
    ("grey", 0xFF80_8080),
    ("honeydew", 0xFFF0_FFF0),
    ("hotpink", 0xFFFF_69B4),
    ("indianred", 0xFFCD_5C5C),
    ("indigo", 0xFF4B_0082),
    ("ivory", 0xFFFF_FFF0),
    ("khaki", 0xFFF0_E68C),
    ("lavender", 0xFFE6_E6FA),
    ("lavenderblush", 0xFFFF_F0F5),
    ("lawngreen", 0xFF7C_FC00),
    ("lemonchiffon", 0xFFFF_FACD),
    ("lightblue", 0xFFAD_D8E6),
    ("lightcoral", 0xFFF0_8080),
    ("lightcyan", 0xFFE0_FFFF),
    ("lightgoldenrodyellow", 0xFFFA_FAD2),
    ("lightgray", 0xFFD3_D3D3),
    ("lightgreen", 0xFF90_EE90),
    ("lightgrey", 0xFFD3_D3D3),
    ("lightpink", 0xFFFF_B6C1),
    ("lightsalmon", 0xFFFF_A07A),
    ("lightseagreen", 0xFF20_B2AA),
    ("lightskyblue", 0xFF87_CEFA),
    ("lightslategray", 0xFF77_8899),
    ("lightslategrey", 0xFF77_8899),
    ("lightsteelblue", 0xFFB0_C4DE),
    ("lightyellow", 0xFFFF_FFE0),
    ("lime", 0xFF00_FF00),
    ("limegreen", 0xFF32_CD32),
    ("linen", 0xFFFA_F0E6),
    ("magenta", 0xFFFF_00FF),
    ("maroon", 0xFF80_0000),
    ("mediumaquamarine", 0xFF66_CDAA),
    ("mediumblue", 0xFF00_00CD),
    ("mediumorchid", 0xFFBA_55D3),
    ("mediumpurple", 0xFF93_70DB),
    ("mediumseagreen", 0xFF3C_B371),
    ("mediumslateblue", 0xFF7B_68EE),
    ("mediumspringgreen", 0xFF00_FA9A),
    ("mediumturquoise", 0xFF48_D1CC),
    ("mediumvioletred", 0xFFC7_1585),
    ("midnightblue", 0xFF19_1970),
    ("mintcream", 0xFFF5_FFFA),
    ("mistyrose", 0xFFFF_E4E1),
    ("moccasin", 0xFFFF_E4B5),
    ("navajowhite", 0xFFFF_DEAD),
    ("navy", 0xFF00_0080),
    ("oldlace", 0xFFFD_F5E6),
    ("olive", 0xFF80_8000),
    ("olivedrab", 0xFF6B_8E23),
    ("orange", 0xFFFF_A500),
    ("orangered", 0xFFFF_4500),
    ("orchid", 0xFFDA_70D6),
    ("palegoldenrod", 0xFFEE_E8AA),
    ("palegreen", 0xFF98_FB98),
    ("paleturquoise", 0xFFAF_EEEE),
    ("palevioletred", 0xFFDB_7093),
    ("papayawhip", 0xFFFF_EFD5),
    ("peachpuff", 0xFFFF_DAB9),
    ("peru", 0xFFCD_853F),
    ("pink", 0xFFFF_C0CB),
    ("plum", 0xFFDD_A0DD),
    ("powderblue", 0xFFB0_E0E6),
    ("purple", 0xFF80_0080),
    ("rebeccapurple", 0xFF66_3399),
    ("red", 0xFFFF_0000),
    ("rosybrown", 0xFFBC_8F8F),
    ("royalblue", 0xFF41_69E1),
    ("saddlebrown", 0xFF8B_4513),
    ("salmon", 0xFFFA_8072),
    ("sandybrown", 0xFFF4_A460),
    ("seagreen", 0xFF2E_8B57),
    ("seashell", 0xFFFF_F5EE),
    ("sienna", 0xFFA0_522D),
    ("silver", 0xFFC0_C0C0),
    ("skyblue", 0xFF87_CEEB),
    ("slateblue", 0xFF6A_5ACD),
    ("slategray", 0xFF70_8090),
    ("slategrey", 0xFF70_8090),
    ("snow", 0xFFFF_FAFA),
    ("springgreen", 0xFF00_FF7F),
    ("steelblue", 0xFF46_82B4),
    ("tan", 0xFFD2_B48C),
    ("teal", 0xFF00_8080),
    ("thistle", 0xFFD8_BFD8),
    ("tomato", 0xFFFF_6347),
    ("turquoise", 0xFF40_E0D0),
    ("violet", 0xFFEE_82EE),
    ("wheat", 0xFFF5_DEB3),
    ("white", 0xFFFF_FFFF),
    ("whitesmoke", 0xFFF5_F5F5),
    ("yellow", 0xFFFF_FF00),
    ("yellowgreen", 0xFF9A_CD32),
];

#[must_use]
pub fn css_colour(text: &str) -> Option<ArgbColor> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(digits) = text.strip_prefix('#') {
        return hex(digits);
    }
    if let Some((function, rest)) = text.split_once('(') {
        let arguments = rest.strip_suffix(')')?;
        return match function.trim_end() {
            "rgb" | "rgba" => rgb(arguments),
            "hsl" | "hsla" => hsl(arguments),
            _ => None,
        };
    }
    if text == TRANSPARENT {
        return Some(ArgbColor(0));
    }
    NAMED
        .binary_search_by(|(name, _)| name.cmp(&text.as_str()))
        .ok()
        .map(|at| ArgbColor(NAMED[at].1))
}

fn hex(digits: &str) -> Option<ArgbColor> {
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let doubled = |nibble: u32| (nibble & 0xF) * 0x11;
    let (red, green, blue, alpha) = match digits.len() {
        3 => (
            doubled(value >> 8),
            doubled(value >> 4),
            doubled(value),
            0xFF,
        ),
        4 => (
            doubled(value >> 12),
            doubled(value >> 8),
            doubled(value >> 4),
            doubled(value),
        ),
        6 => (value >> 16, (value >> 8) & 0xFF, value & 0xFF, 0xFF),
        8 => (
            value >> 24,
            (value >> 16) & 0xFF,
            (value >> 8) & 0xFF,
            value & 0xFF,
        ),
        _ => return None,
    };
    Some(ArgbColor((alpha << 24) | (red << 16) | (green << 8) | blue))
}

fn rgb(arguments: &str) -> Option<ArgbColor> {
    let (channels, alpha) = split(arguments)?;
    let [red, green, blue] = channels;
    let channel = |text: &str| {
        text.strip_suffix('%').map_or_else(
            || number(text),
            |percent| Some(number(percent)? * 255.0 / 100.0),
        )
    };
    argb([channel(red)?, channel(green)?, channel(blue)?], alpha)
}

fn hsl(arguments: &str) -> Option<ArgbColor> {
    let (channels, alpha) = split(arguments)?;
    let [hue, saturation, lightness] = channels;
    let fraction = |text: &str| Some(number(text.strip_suffix('%').unwrap_or(text))? / 100.0);
    let (saturation, lightness) = (
        fraction(saturation)?.clamp(0.0, 1.0),
        fraction(lightness)?.clamp(0.0, 1.0),
    );
    let turns = angle(hue)?.rem_euclid(DEGREES_PER_TURN) / 30.0;
    let reach = saturation * lightness.min(1.0 - lightness);
    let part = |offset: f64| {
        let step = (offset + turns).rem_euclid(12.0);
        255.0 * reach.mul_add(-(step - 3.0).min(9.0 - step).clamp(-1.0, 1.0), lightness)
    };
    argb([part(0.0), part(8.0), part(4.0)], alpha)
}

fn split(arguments: &str) -> Option<([&str; 3], Option<&str>)> {
    let (channels, alpha): (Vec<&str>, Option<&str>) = if arguments.contains(',') {
        let mut parts: Vec<&str> = arguments.split(',').map(str::trim).collect();
        let alpha = (parts.len() == 4).then(|| parts.pop()).flatten();
        (parts, alpha)
    } else {
        let (channels, alpha) = arguments
            .split_once('/')
            .map_or((arguments, None), |(channels, alpha)| {
                (channels, Some(alpha.trim()))
            });
        (channels.split_whitespace().collect(), alpha)
    };
    Some((channels.try_into().ok()?, alpha))
}

fn angle(text: &str) -> Option<f64> {
    let units = [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", DEGREES_PER_TURN / std::f64::consts::TAU),
        ("turn", DEGREES_PER_TURN),
    ];
    units
        .iter()
        .find_map(|(unit, degrees)| Some(number(text.strip_suffix(unit)?)? * degrees))
        .or_else(|| number(text))
}

fn argb(channels: [f64; 3], alpha: Option<&str>) -> Option<ArgbColor> {
    let alpha = match alpha {
        None => 1.0,
        Some(text) => text
            .strip_suffix('%')
            .map_or_else(|| number(text), |percent| Some(number(percent)? / 100.0))?,
    };
    let channel = |value: f64| u32::from(byte(value));
    let [red, green, blue] = channels.map(channel);
    Some(ArgbColor(
        (channel(alpha * 255.0) << 24) | (red << 16) | (green << 8) | blue,
    ))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to the range of a byte and rounded before the cast"
)]
const fn byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round() as u8
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let starts_numeric = text
        .trim_start_matches(['+', '-'])
        .starts_with(|first: char| first.is_ascii_digit() || first == '.');
    text.parse::<f64>()
        .ok()
        .filter(|value| starts_numeric && value.is_finite())
}
