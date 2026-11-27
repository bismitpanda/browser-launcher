#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::layout::{Edit, Folder, FolderId};
use browser_launcher_core::session::Step;
use gpui_kit::assets::IconName;

use crate::assets::folder_icon;
use crate::keys::{MOVE, PIN, RENAME, Shortcut};
use crate::text::{clipped, shown};

pub const OPEN: &str = "Open";
const OPEN_PRIVATE: &str = "Open in a private window";
const PIN_LABEL: &str = "Pin";
const UNPIN_LABEL: &str = "Unpin";
const MOVE_TO_FOLDER: &str = "Move to folder";
const NEW_FOLDER: &str = "New folder…";
const REMOVE_FROM_FOLDER: &str = "Remove from folder";
const RENAME_LABEL: &str = "Rename…";
const NAME_IN_A_MENU: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileAction {
    Open,
    OpenPrivate,
    Pin,
    Unpin,
    File(FolderId),
    Unfile,
    NewFolder,
    Rename,
    UseBrowsersName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Launch(LaunchRequest),
    Edit(Edit),
    Folders,
    Rename,
    UseBrowsersName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    Enter,
    ShiftEnter,
    Shortcut(Shortcut),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub icon: IconName,
    pub hint: Option<Hint>,
    pub action: TileAction,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Item(Item),
    Submenu {
        label: String,
        icon: IconName,
        hint: Option<Hint>,
        lines: Vec<Self>,
    },
    Separator,
}

impl TileAction {
    #[must_use]
    pub fn choice(self, profile: &ProfileId, pending: Option<&Link>) -> Choice {
        let launch = |private_window| {
            Choice::Launch(LaunchRequest {
                private_window,
                link: pending.cloned(),
            })
        };
        match self {
            Self::Open => launch(false),
            Self::OpenPrivate => launch(true),
            Self::Pin => Choice::Edit(Edit::Pin(profile.clone())),
            Self::Unpin => Choice::Edit(Edit::Unpin(profile.clone())),
            Self::File(folder) => Choice::Edit(Edit::File {
                profile: profile.clone(),
                folder,
            }),
            Self::Unfile => Choice::Edit(Edit::Unfile(profile.clone())),
            Self::NewFolder => Choice::Folders,
            Self::Rename => Choice::Rename,
            Self::UseBrowsersName => Choice::UseBrowsersName,
        }
    }
}

impl Line {
    fn item(label: &str, icon: IconName, hint: Option<Hint>, action: TileAction) -> Self {
        Self::Item(Item {
            label: label.to_owned(),
            icon,
            hint,
            action,
            checked: false,
        })
    }

    #[must_use]
    pub const fn is_separator(&self) -> bool {
        matches!(self, Self::Separator)
    }
}

#[must_use]
pub const fn pin_toggle(pinned: bool) -> TileAction {
    if pinned {
        TileAction::Unpin
    } else {
        TileAction::Pin
    }
}

#[must_use]
pub fn browsers_name_back(own: &str) -> String {
    format!("Use the browser’s name, “{}”", clipped(own, NAME_IN_A_MENU))
}

#[must_use]
pub fn menu(
    pinned: bool,
    filed: Option<FolderId>,
    folders: &[Folder],
    renamed_from: Option<&str>,
) -> Vec<Line> {
    let (pin_label, pin_icon) = if pinned {
        (UNPIN_LABEL, IconName::PinOff)
    } else {
        (PIN_LABEL, IconName::Pin)
    };
    let mut moves: Vec<Line> = folders
        .iter()
        .map(|folder| {
            Line::Item(Item {
                label: shown(&folder.name),
                icon: folder_icon(folder.icon),
                hint: None,
                action: TileAction::File(folder.id),
                checked: filed == Some(folder.id),
            })
        })
        .collect();
    if !moves.is_empty() {
        moves.push(Line::Separator);
    }
    moves.push(Line::item(
        NEW_FOLDER,
        IconName::Plus,
        None,
        TileAction::NewFolder,
    ));
    let mut lines = vec![
        Line::item(
            OPEN,
            IconName::ExternalLink,
            Some(Hint::Enter),
            TileAction::Open,
        ),
        Line::item(
            OPEN_PRIVATE,
            IconName::HatGlasses,
            Some(Hint::ShiftEnter),
            TileAction::OpenPrivate,
        ),
        Line::Separator,
        Line::item(
            pin_label,
            pin_icon,
            Some(Hint::Shortcut(PIN)),
            pin_toggle(pinned),
        ),
        Line::Submenu {
            label: MOVE_TO_FOLDER.to_owned(),
            icon: IconName::FolderInput,
            hint: Some(Hint::Shortcut(MOVE)),
            lines: moves,
        },
    ];
    if filed.is_some() {
        lines.push(Line::item(
            REMOVE_FROM_FOLDER,
            IconName::FolderMinus,
            None,
            TileAction::Unfile,
        ));
    }
    lines.push(Line::Separator);
    lines.push(Line::item(
        RENAME_LABEL,
        IconName::Pencil,
        Some(Hint::Shortcut(RENAME)),
        TileAction::Rename,
    ));
    if let Some(own) = renamed_from {
        lines.push(Line::Item(Item {
            label: browsers_name_back(own),
            icon: IconName::Undo2,
            hint: None,
            action: TileAction::UseBrowsersName,
            checked: false,
        }));
    }
    lines
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Main(usize),
    Sub(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cursor {
    pub row: usize,
    pub sub: Option<usize>,
}

impl Cursor {
    #[must_use]
    pub const fn spot(self) -> Spot {
        match self.sub {
            Some(sub) => Spot::Sub(sub),
            None => Spot::Main(self.row),
        }
    }
}

#[must_use]
pub fn sublines(lines: &[Line], row: usize) -> &[Line] {
    match lines.get(row) {
        Some(Line::Submenu { lines, .. }) => lines,
        _ => &[],
    }
}

#[must_use]
pub fn opened(lines: &[Line], cursor: Cursor) -> Cursor {
    let Some(row) = lines
        .iter()
        .position(|line| matches!(line, Line::Submenu { .. }))
    else {
        return cursor;
    };
    let entries = sublines(lines, row);
    let current = entries
        .iter()
        .position(|line| matches!(line, Line::Item(item) if item.checked));
    let first = entries.iter().position(|line| !line.is_separator());
    Cursor {
        row,
        sub: current.or(first),
    }
}

#[must_use]
pub fn stepped(lines: &[Line], cursor: Cursor, step: Step) -> Cursor {
    match (cursor.sub, step) {
        (Some(_), Step::Left) => Cursor {
            sub: None,
            ..cursor
        },
        (Some(sub), Step::Up | Step::Down) => Cursor {
            sub: Some(next(sublines(lines, cursor.row), sub, step)),
            ..cursor
        },
        (None, Step::Right) if matches!(lines.get(cursor.row), Some(Line::Submenu { .. })) => {
            opened(lines, cursor)
        }
        (None, Step::Up | Step::Down) => Cursor {
            row: next(lines, cursor.row, step),
            sub: None,
        },
        (Some(_), Step::Right) | (None, Step::Left | Step::Right) => cursor,
    }
}

#[must_use]
pub fn hovered(lines: &[Line], cursor: Cursor, spot: Spot) -> Cursor {
    match spot {
        Spot::Sub(sub) => Cursor {
            sub: Some(sub),
            ..cursor
        },
        Spot::Main(row) if row == cursor.row && cursor.sub.is_some() => cursor,
        Spot::Main(row) if matches!(lines.get(row), Some(Line::Submenu { .. })) => {
            opened(lines, cursor)
        }
        Spot::Main(row) => Cursor { row, sub: None },
    }
}

#[must_use]
pub fn action_at(lines: &[Line], cursor: Cursor, spot: Spot) -> Option<TileAction> {
    let line = match spot {
        Spot::Main(row) => lines.get(row),
        Spot::Sub(sub) => sublines(lines, cursor.row).get(sub),
    };
    match line {
        Some(Line::Item(item)) => Some(item.action),
        _ => None,
    }
}

fn next(lines: &[Line], from: usize, step: Step) -> usize {
    let count = lines.len();
    let forward = matches!(step, Step::Down | Step::Right);
    (1..=count)
        .map(|distance| {
            if forward {
                (from + distance) % count
            } else {
                (from + count - distance) % count
            }
        })
        .find(|index| !lines[*index].is_separator())
        .unwrap_or(from)
}
