use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use crate::catalog::{Profile, ProfileId};
use crate::installed::{Command, Identifier};
use crate::launch::{Host, Link};
use crate::layout::{Edit, FolderIcon, FolderId, Site};
use crate::limits::Limits;
use crate::locate::{Directories, Privacy};
use crate::picture::{ArgbColor, Drawing, Paint, Picture};
use crate::settings::{BrowserId, Position, SettingsEdit, SortBy, Spacing, Theme, WorkMark};
use crate::table::{BrowserEntry, Family};

pub const QUILLMERE: &str = "/srv/wren/.quillmere";

pub const KESTREL: &str = "/srv/wren/.config/kestrel";

pub fn profile_in(data_dir: &str, selector: &str) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from(data_dir),
        selector: selector.into(),
    }
}

pub fn profile(selector: &str) -> ProfileId {
    profile_in(QUILLMERE, selector)
}

pub fn listed(selector: &str, name: &str) -> Profile {
    Profile {
        id: profile(selector),
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch: Family::Firefox.launch_arguments(),
        command: Command {
            program: PathBuf::from("/opt/quillmere/quillmere"),
            leading_arguments: vec!["--class=Quill".to_owned()],
        },
        name: name.to_owned(),
        account: Some("ossian.vale@larchmere.example".to_owned()),
        account_name: Some("Ossian Vale".to_owned()),
        picture: Picture::Drawing {
            drawing: Drawing::Firefox("briefcase"),
            paint: Some(Paint {
                fill: ArgbColor(0xFF42_414D),
                ink: ArgbColor(0xFFFB_FBFE),
            }),
        },
        last_used: Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
        is_managed: true,
        local_name: None,
        icon: None,
    }
}

pub fn host(name: &str) -> Host {
    format!("https://{name}/ledger")
        .parse::<Link>()
        .unwrap()
        .host()
}

pub fn site(name: &str, profile: ProfileId) -> Site {
    Site {
        host: host(name),
        profile,
    }
}

pub fn at(seconds: u64, nanoseconds: u32) -> SystemTime {
    UNIX_EPOCH + Duration::new(seconds, nanoseconds)
}

pub fn read_whole(data_dirs: &[&str]) -> BTreeSet<PathBuf> {
    data_dirs.iter().map(PathBuf::from).collect()
}

pub fn catalog(selectors: &[&str]) -> BTreeSet<ProfileId> {
    selectors.iter().map(|selector| profile(selector)).collect()
}

pub const ROOMY: Limits = Limits {
    name: 255,
    path: 4_096,
};

pub fn bytes_of(text: &OsStr) -> usize {
    text.as_encoded_bytes().len()
}

pub struct Folders {
    pub launcher_dir: PathBuf,
    pub data_dirs: Vec<(&'static str, PathBuf)>,
}

impl Directories for Folders {
    type LauncherDirError = io::Error;

    fn data_dirs(&self, entry: &BrowserEntry, _: Identifier) -> Vec<PathBuf> {
        self.data_dirs
            .iter()
            .filter(|(id, data_dir)| *id == entry.id && data_dir.is_dir())
            .map(|(_, data_dir)| data_dir.clone())
            .collect()
    }

    fn launcher_dir(&self) -> Result<PathBuf, io::Error> {
        Ok(self.launcher_dir.clone())
    }
}

pub struct Unguarded;

impl Privacy for Unguarded {
    fn keep_dir_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn keep_file_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

pub fn launcher_at(launcher_dir: &Path) -> Folders {
    Folders {
        launcher_dir: launcher_dir.to_path_buf(),
        data_dirs: Vec::new(),
    }
}

pub fn write_local_state(dir: &Path, profiles: &[(&str, &str)]) {
    let info_cache: Map<String, Value> = profiles
        .iter()
        .map(|(key, name)| ((*key).to_owned(), json!({ "name": name })))
        .collect();
    let document = json!({ "profile": { "info_cache": info_cache } });
    fs::write(dir.join("Local State"), document.to_string()).unwrap();
}

pub fn chromium_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    write_local_state(&dir, &[("Profile 4", "Brackenfold")]);
    dir
}

pub fn firefox_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("profiles.ini"),
        "[Profile0]\nName=Gullhaven\nPath=q3m8.gullhaven\n",
    )
    .unwrap();
    dir
}

pub fn executable(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, "").unwrap();
    path
}

pub fn picture(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, b"\x89PNG\r\n\x1a\nKestrel").unwrap();
    path
}

pub struct Machine {
    pub root: TempDir,
    pub heronwick: PathBuf,
    pub ospreyton: PathBuf,
    pub tidewater: PathBuf,
    pub kiln: PathBuf,
    pub saltmarsh: PathBuf,
    pub picture: PathBuf,
}

pub fn machine() -> Machine {
    let root = tempfile::tempdir().unwrap();
    Machine {
        heronwick: executable(root.path(), "heronwick.AppImage"),
        ospreyton: executable(root.path(), "ospreyton"),
        tidewater: chromium_dir(root.path(), "Tidewater"),
        kiln: firefox_dir(root.path(), "Kiln"),
        saltmarsh: chromium_dir(root.path(), "Saltmarsh"),
        picture: picture(root.path(), "Kestrel Mark.png"),
        root,
    }
}

pub fn add(executable: &Path, data_dir: &Path) -> SettingsEdit {
    SettingsEdit::AddBrowser {
        executable: executable.to_path_buf(),
        data_dir: data_dir.to_path_buf(),
        icon: None,
    }
}

pub fn record(x: i32, y: i32, width: i32, height: i32) -> SettingsEdit {
    SettingsEdit::RecordGeometry {
        position: Position { x, y },
        width,
        height,
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SettingsStep {
    Theme(Theme),
    Close(bool),
    Record(i32, i32, i32, i32),
    Add(usize, usize),
    Remove(u64),
    Mark(WorkMark),
    Spacing(Spacing),
    SortBy(SortBy),
}

fn any_step() -> impl Strategy<Value = SettingsStep> {
    prop_oneof![
        prop_oneof![Just(Theme::System), Just(Theme::Light), Just(Theme::Dark)]
            .prop_map(SettingsStep::Theme),
        any::<bool>().prop_map(SettingsStep::Close),
        (-50_i32..50, -50_i32..50, -2_i32..3, -2_i32..3)
            .prop_map(|(x, y, width, height)| SettingsStep::Record(x, y, width, height)),
        (0_usize..4, 0_usize..4)
            .prop_map(|(executable, data_dir)| SettingsStep::Add(executable, data_dir)),
        (0_u64..6).prop_map(SettingsStep::Remove),
        prop_oneof![
            Just(WorkMark::Badge),
            Just(WorkMark::BeforeName),
            Just(WorkMark::Unmarked)
        ]
        .prop_map(SettingsStep::Mark),
        prop_oneof![
            Just(Spacing::Compact),
            Just(Spacing::Comfortable),
            Just(Spacing::Spacious)
        ]
        .prop_map(SettingsStep::Spacing),
        prop_oneof![Just(SortBy::Name), Just(SortBy::RecentlyUsed)].prop_map(SettingsStep::SortBy),
    ]
}

pub fn any_settings_edits() -> impl Strategy<Value = Vec<SettingsStep>> {
    prop::collection::vec(any_step(), 0..30)
}

pub fn settings_edits(machine: &Machine, steps: &[SettingsStep]) -> Vec<SettingsEdit> {
    let executables = [
        machine.heronwick.clone(),
        machine.ospreyton.clone(),
        machine.root.path().join("marrowby"),
        machine.kiln.clone(),
    ];
    let data_dirs = [
        machine.tidewater.clone(),
        machine.kiln.clone(),
        machine.root.path().join("Harbour"),
        machine.ospreyton.clone(),
    ];
    steps
        .iter()
        .map(|step| match *step {
            SettingsStep::Theme(theme) => SettingsEdit::ChooseTheme(theme),
            SettingsStep::Close(close) => SettingsEdit::SetCloseAfterLaunch(close),
            SettingsStep::Record(x, y, width, height) => record(x, y, width, height),
            SettingsStep::Add(executable, data_dir) => {
                add(&executables[executable], &data_dirs[data_dir])
            }
            SettingsStep::Remove(id) => SettingsEdit::RemoveBrowser(BrowserId(id)),
            SettingsStep::Mark(mark) => SettingsEdit::ChooseWorkMark(mark),
            SettingsStep::Spacing(spacing) => SettingsEdit::ChooseSpacing(spacing),
            SettingsStep::SortBy(order) => SettingsEdit::ChooseSortBy(order),
        })
        .collect()
}

pub const SELECTORS: [&str; 4] = ["p1", "p2", "p3", "p4"];

pub fn any_selector() -> impl Strategy<Value = &'static str> {
    prop::sample::select(SELECTORS.as_slice())
}

pub fn any_name() -> impl Strategy<Value = String> {
    prop::sample::select(
        [
            "Tidewater",
            " tidewater",
            "TIDEWATER ",
            "Kiln",
            "kILN",
            "Harbour",
            "",
            " \t ",
        ]
        .as_slice(),
    )
    .prop_map(str::to_owned)
}

pub fn any_folder_id() -> impl Strategy<Value = FolderId> {
    (1_u64..=5).prop_map(FolderId)
}

pub fn any_icon() -> impl Strategy<Value = FolderIcon> {
    prop::sample::select(FolderIcon::ALL.as_slice())
}

pub const HOSTS: [&str; 4] = [
    "mail.larchmere.example",
    "docs.larchmere.example",
    "larchmere.example",
    "tide.birchgate.example",
];

pub fn any_host() -> impl Strategy<Value = Host> {
    prop::sample::select(HOSTS.as_slice()).prop_map(host)
}

pub fn any_time() -> impl Strategy<Value = SystemTime> {
    (0_u64..4_000_000_000, 0_u32..1_000_000_000)
        .prop_map(|(seconds, nanoseconds)| at(seconds, nanoseconds))
}

pub fn any_edit_of(any_profile: fn() -> BoxedStrategy<ProfileId>) -> impl Strategy<Value = Edit> {
    prop_oneof![
        any_profile().prop_map(Edit::Pin),
        any_profile().prop_map(Edit::Unpin),
        (any_profile(), any_folder_id())
            .prop_map(|(profile, folder)| Edit::File { profile, folder }),
        any_profile().prop_map(Edit::Unfile),
        (any_name(), any_icon()).prop_map(|(name, icon)| Edit::CreateFolder { name, icon }),
        (any_folder_id(), any_name())
            .prop_map(|(folder, name)| Edit::RenameFolder { folder, name }),
        (any_folder_id(), any_icon())
            .prop_map(|(folder, icon)| Edit::SetFolderIcon { folder, icon }),
        any_folder_id().prop_map(Edit::DeleteFolder),
        (any_host(), any_profile())
            .prop_map(|(host, profile)| Edit::SetRule(Site { host, profile })),
        any_host().prop_map(Edit::RemoveRule),
        (
            any_profile(),
            any_time(),
            prop::option::of(any_host()),
            any::<bool>()
        )
            .prop_map(|(profile, at, host, always)| Edit::RecordLaunch {
                profile,
                at,
                host,
                always,
            }),
    ]
}

pub fn any_edit() -> impl Strategy<Value = Edit> {
    any_edit_of(|| any_selector().prop_map(profile).boxed())
}
