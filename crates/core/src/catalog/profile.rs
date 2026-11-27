use std::ffi::OsString;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::icon::Icon;
use crate::installed::Command;
use crate::limits::first_characters;
use crate::picture::Picture;
use crate::table::{Family, LaunchArguments};

pub const LONGEST_NAME: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProfileId {
    pub data_dir: PathBuf,
    pub selector: OsString,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: ProfileId,
    pub browser: String,
    pub family: Family,
    pub launch: LaunchArguments,
    pub command: Command,
    pub icon: Option<Icon>,
    pub name: String,
    pub account: Option<String>,
    pub account_name: Option<String>,
    pub picture: Picture,
    pub last_used: Option<SystemTime>,
    pub is_managed: bool,
    pub local_name: Option<String>,
}

impl Profile {
    #[must_use]
    pub fn shown_name(&self) -> &str {
        self.local_name.as_deref().unwrap_or(&self.name)
    }
}

#[must_use]
pub fn cut_name(name: &str) -> &str {
    first_characters(name, LONGEST_NAME)
}
