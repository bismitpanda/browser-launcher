use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use proptest::prelude::*;
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use crate::catalog::ProfileId;
use crate::installed::Identifier;
use crate::locate::Directories;
use crate::settings::{BrowserId, Position, SettingsEdit, Theme};
use crate::table::BrowserEntry;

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

pub fn read_whole(data_dirs: &[&str]) -> BTreeSet<PathBuf> {
    data_dirs.iter().map(PathBuf::from).collect()
}

pub fn catalog(selectors: &[&str]) -> BTreeSet<ProfileId> {
    selectors.iter().map(|selector| profile(selector)).collect()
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

pub struct Machine {
    pub root: TempDir,
    pub heronwick: PathBuf,
    pub ospreyton: PathBuf,
    pub tidewater: PathBuf,
    pub kiln: PathBuf,
}

pub fn machine() -> Machine {
    let root = tempfile::tempdir().unwrap();
    Machine {
        heronwick: executable(root.path(), "heronwick.AppImage"),
        ospreyton: executable(root.path(), "ospreyton"),
        tidewater: chromium_dir(root.path(), "Tidewater"),
        kiln: firefox_dir(root.path(), "Kiln"),
        root,
    }
}

pub fn add(executable: &Path, data_dir: &Path) -> SettingsEdit {
    SettingsEdit::AddBrowser {
        executable: executable.to_path_buf(),
        data_dir: data_dir.to_path_buf(),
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
        })
        .collect()
}
