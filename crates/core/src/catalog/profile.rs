use std::ffi::OsString;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::chromium::ProfilePicture;
use crate::icon::Icon;
use crate::installed::Command;
use crate::table::{Family, LaunchArguments};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProfileId {
    pub data_dir: PathBuf,
    pub selector: OsString,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirefoxPicture {
    pub avatar: Option<String>,
    pub theme_foreground: Option<String>,
    pub theme_background: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    Chromium(ProfilePicture),
    Firefox(FirefoxPicture),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: ProfileId,
    pub source: usize,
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
    pub browser_order: usize,
    pub is_managed: bool,
}
