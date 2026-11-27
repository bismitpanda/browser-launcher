#[cfg(test)]
mod tests;

use browser_launcher_core::session::{NUMBERED, Step};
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

pub const RENAME: Shortcut = Shortcut {
    key: "f2",
    lead: Lead::Bare,
    shift: false,
};

pub const QUIT: Shortcut = Shortcut {
    key: "q",
    lead: Lead::Primary,
    shift: false,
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
pub enum Place {
    Search,
    Grid,
    Alone,
    View,
    Editing,
    Choosing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub place: Place,
    pub blank: bool,
    pub menu: bool,
    pub numbered: usize,
    pub link: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Step(Step),
    Open { private: bool },
    Numbered(usize),
    Always,
    Menu,
    Pin,
    Move,
    Rename,
    Clear,
    Close,
    Settings,
    Folders,
    MenuStep(Step),
    MenuChoose,
    MenuBack,
    Back,
    Cancel,
    IconStep(Step),
    IconChoose,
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
    if shortcut(QUIT) {
        return Routing::Run(Command::Close);
    }
    if shortcut(SETTINGS) {
        return Routing::Run(Command::Settings);
    }
    if shortcut(FOLDERS) {
        return Routing::Run(Command::Folders);
    }
    let plain = press.lead == Lead::Bare && !press.shift;
    let escape = plain && press.key == "escape";
    match state.place {
        Place::Search | Place::Grid => in_grid(press, state),
        Place::Alone if escape => Routing::Drop,
        Place::View if escape => Routing::Run(Command::Back),
        Place::Editing if escape => Routing::Run(Command::Cancel),
        Place::Alone | Place::View | Place::Editing => Routing::Field,
        Place::Choosing => match (plain, step(press.key), press.key) {
            (true, Some(step), _) => Routing::Run(Command::IconStep(step)),
            (true, None, "enter") => Routing::Run(Command::IconChoose),
            (true, None, "escape") => Routing::Run(Command::Cancel),
            _ => Routing::Drop,
        },
    }
}

fn step(key: &str) -> Option<Step> {
    match key {
        "up" => Some(Step::Up),
        "down" => Some(Step::Down),
        "left" => Some(Step::Left),
        "right" => Some(Step::Right),
        _ => None,
    }
}

fn in_grid(press: Press<'_>, state: State) -> Routing {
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
    let step = step(press.key);
    let command = if shortcut(MENU)
        || (plain && press.key == MENU_KEY)
        || (!primary && press.shift && press.key == MENU_KEY_WITH_SHIFT)
    {
        Some(Command::Menu)
    } else if shortcut(PIN) {
        Some(Command::Pin)
    } else if shortcut(MOVE) {
        Some(Command::Move)
    } else if shortcut(RENAME) {
        Some(Command::Rename)
    } else if primary && !press.shift {
        number(press.key)
            .filter(|number| *number <= state.numbered && !state.menu)
            .map(Command::Numbered)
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
            (None, "enter") if state.place == Place::Grid => None,
            (None, "enter") => Some(Command::Open { private: false }),
            (None, "escape") if state.blank => return Routing::Drop,
            (None, "escape") => Some(Command::Clear),
            _ => None,
        }
    };
    match (command, state.menu) {
        (Some(command), _) => Routing::Run(command),
        (None, true) => Routing::Drop,
        (None, false) => Routing::Field,
    }
}

fn number(key: &str) -> Option<usize> {
    key.parse::<usize>()
        .ok()
        .filter(|digit| (1..=NUMBERED).contains(digit) && key.len() == 1)
}

fn lead(modifiers: Modifiers, cx: &App) -> Lead {
    let primary = modifiers.secondary(cx);
    let counted = u8::from(primary) + u8::from(modifiers.shift) + u8::from(modifiers.alt);
    match (primary, modifiers.alt) {
        _ if modifiers.number_of_modifiers() > counted => Lead::Other,
        (true, true) => Lead::Other,
        (true, false) => Lead::Primary,
        (false, true) => Lead::Alt,
        (false, false) => Lead::Bare,
    }
}

#[must_use]
pub fn press<'a>(keystroke: &'a Keystroke, cx: &App) -> Press<'a> {
    Press {
        key: keystroke.key.as_str(),
        lead: lead(keystroke.modifiers, cx),
        shift: keystroke.modifiers.shift,
    }
}

#[must_use]
pub fn numbering(modifiers: Modifiers, cx: &App) -> bool {
    lead(modifiers, cx) == Lead::Primary && !modifiers.shift
}

#[must_use]
pub fn primary_cap(key: &str, cx: &App) -> String {
    Kbd::format(&Keystroke {
        modifiers: Modifiers::secondary_key(cx),
        key: key.to_owned(),
        key_char: None,
    })
    .replace('+', " ")
    .trim_end()
    .to_owned()
}

#[must_use]
pub fn cap(shortcut: Shortcut, cx: &App) -> String {
    let lead = match shortcut.lead {
        Lead::Alt => Modifiers::alt(),
        Lead::Bare => Modifiers::none(),
        Lead::Primary | Lead::Other => Modifiers::secondary_key(cx),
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
