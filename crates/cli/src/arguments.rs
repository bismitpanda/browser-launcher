use std::path::PathBuf;

use browser_launcher_core::launch::{Host, Link};
use browser_launcher_core::layout::FolderIcon;
use browser_launcher_core::settings::{SettingsEdit, SortBy, Spacing, Theme, WorkMark};
use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "blauncher", version, propagate_version = true)]
#[doc = "Reads and changes Browser Launcher's arrangement and settings, and opens profiles."]
pub struct Arguments {
    #[arg(long, global = true)]
    #[doc = "Print lists and settings as JSON"]
    pub json: bool,
    #[command(subcommand)]
    pub noun: Noun,
}

#[derive(Debug, Subcommand)]
pub enum Noun {
    #[command(subcommand)]
    #[doc = "List, open and change profiles"]
    Profile(ProfileVerb),
    #[command(subcommand)]
    #[doc = "List, add, change and remove folders"]
    Folder(FolderVerb),
    #[command(subcommand)]
    #[doc = "List, set and remove the rules that open a site in one profile"]
    Rule(RuleVerb),
    #[command(subcommand)]
    #[doc = "List the browsers, and add, change and remove the ones added by hand"]
    Browser(BrowserVerb),
    #[doc = "Read or change the settings"]
    Settings(SettingsArgs),
}

#[derive(Debug, Subcommand)]
pub enum ProfileVerb {
    #[doc = "List the profiles, by name or matching a search"]
    List(ProfileList),
    #[doc = "Start a profile's browser in it"]
    Open(ProfileOpen),
    #[doc = "Change a profile's name of your own, its pin or its folder"]
    Edit(ProfileEdit),
}

#[derive(Debug, Args)]
pub struct ProfileList {
    #[doc = "Show only the profiles that match this search"]
    pub search: Option<String>,
    #[arg(long, value_name = "BROWSER")]
    #[doc = "Show only this browser's profiles"]
    pub browser: Option<String>,
    #[arg(long, value_name = "FOLDER")]
    #[doc = "Show only the profiles in this folder"]
    pub folder: Option<String>,
    #[arg(long)]
    #[doc = "Show only the pinned profiles"]
    pub pinned: bool,
}

#[derive(Debug, Args)]
pub struct ProfileOpen {
    #[doc = "The profile, as browser/profile or a name only one profile has"]
    pub profile: String,
    #[arg(long, value_name = "URL")]
    #[doc = "A web address, starting with http:// or https://, to open in the profile"]
    pub url: Option<Link>,
    #[arg(long)]
    #[doc = "Open a private window"]
    pub private: bool,
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("change")
        .required(true)
        .multiple(true)
        .args(["name", "no_name", "pin", "unpin", "folder", "no_folder"])
))]
pub struct ProfileEdit {
    #[doc = "The profile, as browser/profile or a name only one profile has"]
    pub profile: String,
    #[command(flatten)]
    pub naming: Naming,
    #[command(flatten)]
    pub pinning: Pinning,
    #[command(flatten)]
    pub filing: Filing,
}

#[derive(Debug, Args)]
pub struct Naming {
    #[arg(long, value_name = "NAME", conflicts_with = "no_name")]
    #[doc = "Give the profile a name of your own, which the browser never sees"]
    pub name: Option<String>,
    #[arg(long)]
    #[doc = "Drop the profile's name of your own"]
    pub no_name: bool,
}

#[derive(Debug, Args)]
pub struct Pinning {
    #[arg(long, conflicts_with = "unpin")]
    #[doc = "Pin the profile"]
    pub pin: bool,
    #[arg(long)]
    #[doc = "Unpin the profile"]
    pub unpin: bool,
}

#[derive(Debug, Args)]
pub struct Filing {
    #[arg(long, value_name = "FOLDER", conflicts_with = "no_folder")]
    #[doc = "Put the profile in this folder"]
    pub folder: Option<String>,
    #[arg(long)]
    #[doc = "Take the profile out of its folder"]
    pub no_folder: bool,
}

impl Naming {
    #[must_use]
    pub fn wanted(&self) -> Option<&str> {
        self.name.as_deref().or_else(|| self.no_name.then_some(""))
    }
}

impl Pinning {
    #[must_use]
    pub const fn wanted(&self) -> Option<bool> {
        match (self.pin, self.unpin) {
            (true, _) => Some(true),
            (false, true) => Some(false),
            (false, false) => None,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum FolderVerb {
    #[doc = "List the folders"]
    List,
    #[doc = "Make a folder"]
    Add(FolderAdd),
    #[doc = "Rename a folder or change its icon"]
    Edit(FolderEdit),
    #[doc = "Remove a folder; its profiles stay"]
    Remove(FolderRemove),
}

#[derive(Debug, Args)]
pub struct FolderAdd {
    #[arg(long, value_name = "NAME")]
    #[doc = "The folder's name"]
    pub name: String,
    #[arg(long, value_name = "ICON", value_parser = icon())]
    #[doc = "The folder's icon"]
    pub icon: Option<FolderIcon>,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("change").required(true).multiple(true).args(["name", "icon"])))]
pub struct FolderEdit {
    #[doc = "The folder's name"]
    pub folder: String,
    #[arg(long, value_name = "NAME")]
    #[doc = "The folder's new name"]
    pub name: Option<String>,
    #[arg(long, value_name = "ICON", value_parser = icon())]
    #[doc = "The folder's new icon"]
    pub icon: Option<FolderIcon>,
}

#[derive(Debug, Args)]
pub struct FolderRemove {
    #[doc = "The folder's name"]
    pub folder: String,
}

#[derive(Debug, Subcommand)]
pub enum RuleVerb {
    #[doc = "List the site rules"]
    List,
    #[doc = "Open every link to a site in one profile"]
    Set(RuleSet),
    #[doc = "Remove a site's rule"]
    Remove(RuleRemove),
}

#[derive(Debug, Args)]
pub struct RuleSet {
    #[doc = "The site, such as github.com"]
    pub site: Host,
    #[arg(long, value_name = "PROFILE")]
    #[doc = "The profile, as browser/profile or a name only one profile has"]
    pub profile: String,
}

#[derive(Debug, Args)]
pub struct RuleRemove {
    #[doc = "The site, such as github.com"]
    pub site: Host,
}

#[derive(Debug, Subcommand)]
pub enum BrowserVerb {
    #[doc = "List the browsers, each data folder once"]
    List,
    #[doc = "Add a browser the launcher does not find"]
    Add(BrowserAdd),
    #[doc = "Change the program, the data folder or the picture of a browser added by hand"]
    Edit(BrowserEdit),
    #[command(subcommand)]
    #[doc = "Set or remove the picture of a browser added by hand"]
    Icon(IconVerb),
    #[doc = "Remove a browser added by hand"]
    Remove(HandAdded),
}

#[derive(Debug, Args)]
pub struct BrowserAdd {
    #[arg(long, value_name = "PATH")]
    #[doc = "The browser's program"]
    pub program: PathBuf,
    #[arg(long, value_name = "PATH")]
    #[doc = "The folder holding the browser's profiles"]
    pub data_dir: PathBuf,
    #[arg(long, value_name = "FILE")]
    #[doc = "A PNG, SVG or ICO picture to show for the browser"]
    pub icon: Option<PathBuf>,
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("change")
        .required(true)
        .multiple(true)
        .args(["program", "data_dir", "icon"])
))]
pub struct BrowserEdit {
    #[doc = "The browser added by hand, as browser list shows it"]
    pub browser: String,
    #[arg(long, value_name = "PATH")]
    #[doc = "The browser's new program"]
    pub program: Option<PathBuf>,
    #[arg(long, value_name = "PATH")]
    #[doc = "The new folder holding the browser's profiles"]
    pub data_dir: Option<PathBuf>,
    #[arg(long, value_name = "FILE")]
    #[doc = "A PNG, SVG or ICO picture to show for the browser"]
    pub icon: Option<PathBuf>,
    #[arg(long, value_name = "CHOICE", value_enum)]
    #[doc = "When the data folder changes, carry what the launcher keeps for each profile to the same profile in the new folder, or drop it all; asked at a terminal when not given"]
    pub stored: Option<StoredChoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum StoredChoice {
    Carry,
    Drop,
}

#[derive(Debug, Subcommand)]
pub enum IconVerb {
    #[doc = "Show a browser added by hand with the picture at a path"]
    Set(IconSet),
    #[doc = "Show a browser added by hand without a picture of its own"]
    Remove(HandAdded),
}

#[derive(Debug, Args)]
pub struct IconSet {
    #[doc = "The browser added by hand, as browser list shows it"]
    pub browser: String,
    #[arg(long, value_name = "PATH")]
    #[doc = "A PNG, SVG or ICO picture to show for the browser"]
    pub path: PathBuf,
}

#[derive(Debug, Args)]
pub struct HandAdded {
    #[doc = "The browser added by hand, as browser list shows it"]
    pub browser: String,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("action").required(true).args(["get", "set"])))]
pub struct SettingsArgs {
    #[arg(long)]
    #[doc = "Print every setting, or the one named"]
    pub get: bool,
    #[arg(value_name = "KEY", requires = "get")]
    #[doc = "The setting to print"]
    pub key: Option<Key>,
    #[arg(long, value_name = "KEY=VALUE", num_args = 1.., value_parser = choice)]
    #[doc = "Change settings: theme=system|light|dark, spacing=compact|comfortable|spacious, sort-by=name|recently-used, close-after-open=on|off, work-mark=badge|before-name|none"]
    pub set: Option<Vec<SettingsEdit>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Key {
    Theme,
    Spacing,
    SortBy,
    CloseAfterOpen,
    WorkMark,
}

impl Key {
    pub const ALL: [Self; 5] = [
        Self::Theme,
        Self::Spacing,
        Self::SortBy,
        Self::CloseAfterOpen,
        Self::WorkMark,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Spacing => "spacing",
            Self::SortBy => "sort-by",
            Self::CloseAfterOpen => "close-after-open",
            Self::WorkMark => "work-mark",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChoiceError {
    #[error("a setting is written as key=value, such as theme=dark")]
    NoValue,
    #[error(
        "{0} is not a setting; the settings are theme, spacing, sort-by, close-after-open and work-mark"
    )]
    UnknownKey(String),
    #[error("{key} is one of {choices}, not {value}")]
    UnknownValue {
        key: &'static str,
        choices: &'static str,
        value: String,
    },
}

pub const THEMES: [(&str, Theme); 3] = [
    ("system", Theme::System),
    ("light", Theme::Light),
    ("dark", Theme::Dark),
];

pub const SPACINGS: [(&str, Spacing); 3] = [
    ("compact", Spacing::Compact),
    ("comfortable", Spacing::Comfortable),
    ("spacious", Spacing::Spacious),
];

pub const ORDERS: [(&str, SortBy); 2] = [
    ("name", SortBy::Name),
    ("recently-used", SortBy::RecentlyUsed),
];

pub const SWITCHES: [(&str, bool); 2] = [("on", true), ("off", false)];

pub const MARKS: [(&str, WorkMark); 3] = [
    ("badge", WorkMark::Badge),
    ("before-name", WorkMark::BeforeName),
    ("none", WorkMark::Unmarked),
];

pub fn choice(text: &str) -> Result<SettingsEdit, ChoiceError> {
    let (key, value) = text.split_once('=').ok_or(ChoiceError::NoValue)?;
    let key = Key::ALL
        .into_iter()
        .find(|known| known.name() == key)
        .ok_or_else(|| ChoiceError::UnknownKey(key.to_owned()))?;
    let unknown = |choices| ChoiceError::UnknownValue {
        key: key.name(),
        choices,
        value: value.to_owned(),
    };
    match key {
        Key::Theme => named(&THEMES, value)
            .map(SettingsEdit::ChooseTheme)
            .ok_or_else(|| unknown("system, light or dark")),
        Key::Spacing => named(&SPACINGS, value)
            .map(SettingsEdit::ChooseSpacing)
            .ok_or_else(|| unknown("compact, comfortable or spacious")),
        Key::SortBy => named(&ORDERS, value)
            .map(SettingsEdit::ChooseSortBy)
            .ok_or_else(|| unknown("name or recently-used")),
        Key::CloseAfterOpen => named(&SWITCHES, value)
            .map(SettingsEdit::SetCloseAfterLaunch)
            .ok_or_else(|| unknown("on or off")),
        Key::WorkMark => named(&MARKS, value)
            .map(SettingsEdit::ChooseWorkMark)
            .ok_or_else(|| unknown("badge, before-name or none")),
    }
}

pub fn named<T: Copy>(names: &[(&str, T)], value: &str) -> Option<T> {
    names
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, held)| *held)
}

pub fn name_of<T: PartialEq>(names: &[(&'static str, T)], held: &T) -> &'static str {
    names
        .iter()
        .find(|(_, each)| each == held)
        .map_or("", |(name, _)| name)
}

fn icon() -> impl TypedValueParser<Value = FolderIcon> {
    PossibleValuesParser::new(FolderIcon::ALL.map(FolderIcon::name)).map(|name: String| {
        FolderIcon::ALL
            .into_iter()
            .find(|icon| icon.name() == name)
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests;
