use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use proptest::prelude::*;
use tempfile::TempDir;

use crate::catalog::ProfileId;
use crate::settings::{BrowserId, Position, SettingsEdit, Theme};

pub fn profile(selector: &str) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.quillmere"),
        selector: selector.into(),
    }
}

pub fn catalog(selectors: &[&str]) -> BTreeSet<ProfileId> {
    selectors.iter().map(|selector| profile(selector)).collect()
}

pub fn chromium_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("Local State"),
        r#"{ "profile": { "info_cache": { "Profile 4": { "name": "Brackenfold" } } } }"#,
    )
    .unwrap();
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
