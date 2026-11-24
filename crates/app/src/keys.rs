#[cfg(test)]
mod tests;

use browser_launcher_core::session::{QUICK_ROW, Step};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{App, Keystroke, Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub key: &'static str,
    pub lead: Lead,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    Bare,
    Primary,
    Alt,
    Other,
}

pub const MENU: Shortcut = Shortcut {
    key: "k",
    lead: Lead::Primary,
    shift: false,
};
pub const PIN: Shortcut = Shortcut {
    key: "p",
    lead: Lead::Primary,
    shift: false,
};
pub const MOVE: Shortcut = Shortcut {
    key: "m",
    lead: Lead::Primary,
    shift: false,
};
pub const SETTINGS: Shortcut = Shortcut {
    key: ",",
    lead: Lead::Primary,
    shift: false,
};
pub const FOLDERS: Shortcut = Shortcut {
    key: "f",
    lead: Lead::Primary,
    shift: true,
};

pub const ALWAYS: Shortcut = Shortcut {
    key: "a",
    lead: Lead::Alt,
    shift: false,
};

const MENU_KEY: &str = "menu";
const MENU_KEY_WITH_SHIFT: &str = "f10";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press<'a> {
    pub key: &'a str,
    pub lead: Lead,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub blank: bool,
    pub menu: bool,
    pub quick: usize,
    pub link: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Step(Step),
    Open { private: bool },
    Quick(usize),
    Always,
    Menu,
    Pin,
    Move,
    Clear,
    Close,
    Settings,
    Folders,
    MenuStep(Step),
    MenuChoose,
    MenuBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    Field,
    Run(Command),
    Drop,
}

#[must_use]
pub fn route(press: Press<'_>, state: State) -> Routing {
    let shortcut = |shortcut: Shortcut| {
        press.lead == shortcut.lead && press.shift == shortcut.shift && press.key == shortcut.key
    };
    if state.link && shortcut(ALWAYS) {
        return Routing::Run(Command::Always);
    }
    if matches!(press.lead, Lead::Alt | Lead::Other) {
        return if state.menu {
            Routing::Drop
        } else {
            Routing::Field
        };
    }
    let primary = press.lead == Lead::Primary;
    let plain = !primary && !press.shift;
    let step = match press.key {
        "up" => Some(Step::Up),
        "down" => Some(Step::Down),
        "left" => Some(Step::Left),
        "right" => Some(Step::Right),
        _ => None,
    };
    let command = if shortcut(MENU)
        || (plain && press.key == MENU_KEY)
        || (!primary && press.shift && press.key == MENU_KEY_WITH_SHIFT)
    {
        Some(Command::Menu)
    } else if shortcut(PIN) {
        Some(Command::Pin)
    } else if shortcut(MOVE) {
        Some(Command::Move)
    } else if shortcut(SETTINGS) {
        Some(Command::Settings)
    } else if shortcut(FOLDERS) {
        Some(Command::Folders)
    } else if !plain {
        (press.shift && !primary && press.key == "enter" && !state.menu)
            .then_some(Command::Open { private: true })
    } else if state.menu {
        match (step, press.key) {
            (Some(step), _) => Some(Command::MenuStep(step)),
            (None, "enter") => Some(Command::MenuChoose),
            (None, "escape") => Some(Command::MenuBack),
            _ => None,
        }
    } else {
        match (step, press.key) {
            (Some(step), _) => Some(Command::Step(step)),
            (None, "enter") => Some(Command::Open { private: false }),
            (None, "escape") if state.blank => Some(Command::Close),
            (None, "escape") => Some(Command::Clear),
            (None, digit) => quick(digit)
                .filter(|position| *position <= state.quick)
                .map(Command::Quick),
        }
    };
    match (command, state.menu) {
        (Some(command), _) => Routing::Run(command),
        (None, true) => Routing::Drop,
        (None, false) => Routing::Field,
    }
}

fn quick(key: &str) -> Option<usize> {
    key.parse::<usize>()
        .ok()
        .filter(|digit| (1..=QUICK_ROW).contains(digit) && key.len() == 1)
}

#[must_use]
pub fn press<'a>(keystroke: &'a Keystroke, cx: &App) -> Press<'a> {
    let modifiers = keystroke.modifiers;
    let primary = modifiers.secondary(cx);
    let counted = u8::from(primary) + u8::from(modifiers.shift) + u8::from(modifiers.alt);
    let lead = match (primary, modifiers.alt) {
        _ if modifiers.number_of_modifiers() > counted => Lead::Other,
        (true, true) => Lead::Other,
        (true, false) => Lead::Primary,
        (false, true) => Lead::Alt,
        (false, false) => Lead::Bare,
    };
    Press {
        key: keystroke.key.as_str(),
        lead,
        shift: modifiers.shift,
    }
}

#[must_use]
pub fn cap(shortcut: Shortcut, cx: &App) -> String {
    let lead = if shortcut.lead == Lead::Alt {
        Modifiers::alt()
    } else {
        Modifiers::secondary_key(cx)
    };
    let modifiers = Modifiers {
        shift: shortcut.shift,
        ..lead
    };
    Kbd::format(&Keystroke {
        modifiers,
        key: shortcut.key.to_owned(),
        key_char: None,
    })
    .replace('+', " ")
}
