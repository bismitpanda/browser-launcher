#[cfg(test)]
mod tests;

use browser_launcher_core::picture::{ArgbColor, Drawing, Paint};

const ACCOUNT_CIRCLE: &str = include_str!("../../../brand/avatars/chromium/account_circle.icon");
pub const CHROMIUM_LOGO: &str = include_str!("../../../brand/avatars/chromium/product_logo.svg");
const ICON_TO_DISC: f32 = 0.5;
const CONTEXT_FILL: &str = "\"context-fill\"";
const CONTEXT_STROKE: &str = "\"context-stroke\"";
const FIREFOX_SIDES: (f32, f32) = (20.0, 48.0);

macro_rules! firefox_avatars {
    ($($name:literal),* $(,)?) => {
        [$((
            $name,
            include_str!(concat!("../../../brand/avatars/firefox/20_", $name, ".svg")),
            include_str!(concat!("../../../brand/avatars/firefox/48_", $name, ".svg")),
        )),*]
    };
}

pub const FIREFOX_AVATARS: [(&str, &str, &str); 28] = firefox_avatars!(
    "barbell",
    "bike",
    "book",
    "briefcase",
    "canvas",
    "craft",
    "default-favicon",
    "diamond",
    "flower",
    "folder",
    "hammer",
    "heart",
    "heart-rate",
    "history",
    "leaf",
    "lightbulb",
    "makeup",
    "message",
    "musical-note",
    "palette",
    "paw-print",
    "plane",
    "present",
    "shopping",
    "soccer",
    "sparkle-single",
    "star",
    "video-game-controller",
);

const COMMANDS: [(&str, char, usize); 13] = [
    ("MOVE_TO", 'M', 2),
    ("R_MOVE_TO", 'm', 2),
    ("LINE_TO", 'L', 2),
    ("R_LINE_TO", 'l', 2),
    ("H_LINE_TO", 'H', 1),
    ("R_H_LINE_TO", 'h', 1),
    ("V_LINE_TO", 'V', 1),
    ("R_V_LINE_TO", 'v', 1),
    ("CUBIC_TO", 'C', 6),
    ("R_CUBIC_TO", 'c', 6),
    ("ARC_TO", 'A', 7),
    ("R_ARC_TO", 'a', 7),
    ("CLOSE", 'Z', 0),
];
const CANVAS_DIMENSIONS: &str = "CANVAS_DIMENSIONS";
const FILL_RULE_NONZERO: &str = "FILL_RULE_NONZERO";

#[must_use]
pub fn svg(drawing: Drawing, paint: Paint, drawn: f32) -> Option<String> {
    match drawing {
        Drawing::ChromiumPlaceholder => placeholder(paint),
        Drawing::Firefox(name) => {
            let (_, twenty, forty_eight) =
                FIREFOX_AVATARS.iter().find(|(known, ..)| *known == name)?;
            let (small, large) = FIREFOX_SIDES;
            let nearest = if (drawn - small).abs() <= (drawn - large).abs() {
                twenty
            } else {
                forty_eight
            };
            Some(
                nearest
                    .replace(CONTEXT_FILL, &painted(paint.fill))
                    .replace(CONTEXT_STROKE, &painted(paint.ink)),
            )
        }
    }
}

fn placeholder(paint: Paint) -> Option<String> {
    let (canvas, path) = icon_path(ACCOUNT_CIRCLE)?;
    let side = canvas / ICON_TO_DISC;
    let (centre, inset) = (side / 2.0, (side - canvas) / 2.0);
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="0 0 {side} {side}"><circle cx="{centre}" cy="{centre}" r="{centre}" fill={}/><path transform="translate({inset} {inset})" d="{path}" fill={}/></svg>"#,
        painted(paint.fill),
        painted(paint.ink),
    ))
}

fn painted(colour: ArgbColor) -> String {
    let [alpha, red, green, blue] = colour.0.to_be_bytes();
    format!(
        "\"#{red:02X}{green:02X}{blue:02X}\" fill-opacity=\"{:.3}\"",
        f32::from(alpha) / 255.0
    )
}

#[must_use]
pub fn icon_path(icon: &str) -> Option<(f32, String)> {
    let mut tokens = icon
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|token| !token.is_empty());
    let mut canvas = None;
    let mut path = String::new();
    while let Some(token) = tokens.next() {
        match token {
            CANVAS_DIMENSIONS if canvas.is_none() => canvas = Some(number(tokens.next()?)?.0),
            FILL_RULE_NONZERO => {}
            _ => {
                let (_, letter, count) = COMMANDS.iter().find(|(name, ..)| *name == token)?;
                path.push(*letter);
                for _ in 0..*count {
                    path.push(' ');
                    path.push_str(number(tokens.next()?)?.1);
                }
                path.push(' ');
            }
        }
    }
    Some((canvas?, path.trim_end().to_owned()))
}

fn number(token: &str) -> Option<(f32, &str)> {
    let digits = token.strip_suffix('f').unwrap_or(token);
    let value: f32 = digits.parse().ok()?;
    value.is_finite().then_some((value, digits))
}
