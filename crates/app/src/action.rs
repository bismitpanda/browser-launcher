#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::layout::{Edit, Folder, FolderId};

const OPEN: &str = "Open";
const OPEN_PRIVATE: &str = "Open in a private window";
const PIN: &str = "Pin";
const UNPIN: &str = "Unpin";
const MOVE_TO_FOLDER: &str = "Move to folder";
const REMOVE_FROM_FOLDER: &str = "Remove from folder";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Open,
    OpenPrivate,
    Pin,
    Unpin,
    File(FolderId),
    Unfile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Launch(LaunchRequest),
    Edit(Edit),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub action: CardAction,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item(Item),
    Submenu { label: String, items: Vec<Item> },
}

impl CardAction {
    #[must_use]
    pub fn choice(self, profile: &ProfileId, pending: Option<&Link>) -> Choice {
        match self {
            Self::Open => Choice::Launch(LaunchRequest {
                private_window: false,
                link: pending.cloned(),
            }),
            Self::OpenPrivate => Choice::Launch(LaunchRequest {
                private_window: true,
                link: pending.cloned(),
            }),
            Self::Pin => Choice::Edit(Edit::Pin(profile.clone())),
            Self::Unpin => Choice::Edit(Edit::Unpin(profile.clone())),
            Self::File(folder) => Choice::Edit(Edit::File {
                profile: profile.clone(),
                folder,
            }),
            Self::Unfile => Choice::Edit(Edit::Unfile(profile.clone())),
        }
    }
}

impl Item {
    fn new(label: &str, action: CardAction) -> Self {
        Self {
            label: label.to_owned(),
            action,
            checked: false,
        }
    }
}

#[must_use]
pub fn pin_toggle(pinned: bool) -> Item {
    if pinned {
        Item::new(UNPIN, CardAction::Unpin)
    } else {
        Item::new(PIN, CardAction::Pin)
    }
}

#[must_use]
pub fn menu(pinned: bool, filed: Option<FolderId>, folders: &[Folder]) -> Vec<MenuEntry> {
    let mut entries = vec![
        MenuEntry::Item(Item::new(OPEN, CardAction::Open)),
        MenuEntry::Item(Item::new(OPEN_PRIVATE, CardAction::OpenPrivate)),
        MenuEntry::Item(pin_toggle(pinned)),
    ];
    if !folders.is_empty() {
        entries.push(MenuEntry::Submenu {
            label: MOVE_TO_FOLDER.to_owned(),
            items: folders
                .iter()
                .map(|folder| Item {
                    label: folder.name.clone(),
                    action: CardAction::File(folder.id),
                    checked: filed == Some(folder.id),
                })
                .collect(),
        });
    }
    if filed.is_some() {
        entries.push(MenuEntry::Item(Item::new(
            REMOVE_FROM_FOLDER,
            CardAction::Unfile,
        )));
    }
    entries
}
