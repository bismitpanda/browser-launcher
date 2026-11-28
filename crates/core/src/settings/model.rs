use std::path::PathBuf;

use crate::installed::Command;
use crate::order::Order;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkMark {
    Badge,
    #[default]
    BeforeName,
    Unmarked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spacing {
    #[default]
    Compact,
    Comfortable,
    Spacious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Name,
    RecentlyUsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    width: i32,
    height: i32,
}

impl Size {
    #[must_use]
    pub const fn new(width: i32, height: i32) -> Option<Self> {
        if width > 0 && height > 0 {
            Some(Self { width, height })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn width(self) -> i32 {
        self.width
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.height
    }

    #[must_use]
    pub fn within(self, bound: Self) -> Self {
        Self {
            width: self.width.min(bound.width),
            height: self.height.min(bound.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub position: Position,
    pub size: Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BrowserId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedBrowser {
    pub id: BrowserId,
    pub name: String,
    pub executable: PathBuf,
    pub data_dir: PathBuf,
    pub icon: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedBrowser {
    pub(crate) browser: AddedBrowser,
    pub(crate) place: Order<PathBuf>,
}

impl RemovedBrowser {
    #[must_use]
    pub const fn browser(&self) -> &AddedBrowser {
        &self.browser
    }

    #[must_use]
    pub const fn order(&self) -> &Order<PathBuf> {
        &self.place
    }
}

impl AddedBrowser {
    #[must_use]
    pub fn command(&self) -> Command {
        Command {
            program: self.executable.clone(),
            leading_arguments: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub theme: Theme,
    pub close_after_launch: bool,
    pub geometry: Option<Geometry>,
    pub added: Vec<AddedBrowser>,
    pub work_mark: WorkMark,
    pub spacing: Spacing,
    pub sort_by: SortBy,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            close_after_launch: true,
            geometry: None,
            added: Vec::new(),
            work_mark: WorkMark::default(),
            spacing: Spacing::default(),
            sort_by: SortBy::default(),
        }
    }
}
