use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, UNIX_EPOCH};
use std::{fs, thread};

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Listing, Match, Registration,
};
use browser_launcher_core::launch::{StartError, Starter};
use browser_launcher_core::layout::{Edit, FolderId, Layout, LayoutError, LocalName, Site, Use};
use browser_launcher_core::limits::{Limits, SystemLimits};
use browser_launcher_core::locate::{Directories, Privacy};
use browser_launcher_core::reference::ReferenceError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::{EditError, Store, StoreError};
use browser_launcher_core::table::{BrowserEntry, browser};
use clap::Parser;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::arguments::Arguments;
use crate::ask::Terminal;
use crate::run::{Done, Refusal, System, run};

const NATIVE: Identifier = Identifier::DesktopId("google-chrome.desktop");
const FLATPAK: Identifier = Identifier::DesktopId("com.google.Chrome.desktop");
const FIREFOX: Identifier = Identifier::DesktopId("firefox.desktop");
const TOKEN: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";
const REPLY: &str = "browser-launcher holds the window";

type Meddling = Box<dyn FnOnce() + Send>;

struct Folders {
    launcher_dir: PathBuf,
    data_dirs: Vec<(&'static str, Identifier, PathBuf)>,
    meddling: Mutex<Option<Meddling>>,
}

impl Directories for Folders {
    type LauncherDirError = io::Error;

    fn data_dirs(&self, entry: &BrowserEntry, through: Identifier) -> Vec<PathBuf> {
        let meddling = self.meddling.lock().unwrap().take();
        if let Some(meddle) = meddling {
            meddle();
        }
        self.data_dirs
            .iter()
            .filter(|(id, held, _)| *id == entry.id && *held == through)
            .map(|(_, _, data_dir)| data_dir.clone())
            .collect()
    }

    fn launcher_dir(&self) -> Result<PathBuf, io::Error> {
        Ok(self.launcher_dir.clone())
    }
}

struct Listed(Vec<Installation>, Arc<AtomicUsize>, Vec<Registration>);

impl InstalledBrowsers for Listed {
    fn list(&self) -> Vec<Installation> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.clone()
    }

    fn registrations(&self) -> Vec<Registration> {
        self.list()
            .into_iter()
            .filter_map(|installation| {
                let Listing::Known { id, through } = installation.listing else {
                    return None;
                };
                Some(Registration {
                    name: installation.name,
                    command: installation.command,
                    matched: Match::Entry {
                        entry: browser(id)?,
                        through,
                    },
                    icon: installation.icon,
                })
            })
            .chain(self.2.iter().cloned())
            .collect()
    }
}

type Started = Vec<(PathBuf, Vec<OsString>)>;

#[derive(Clone, Default)]
struct Recording(Arc<Mutex<Started>>);

impl SystemLimits for Recording {
    fn length(&self, text: &OsStr) -> usize {
        text.as_encoded_bytes().len()
    }

    fn limits(&self) -> Limits {
        Limits {
            name: 255,
            path: 4_096,
        }
    }
}

impl Starter for Recording {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        self.0
            .lock()
            .unwrap()
            .push((program.to_path_buf(), arguments.to_vec()));
        Ok(())
    }
}

struct Unguarded;

impl Privacy for Unguarded {
    fn keep_dir_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn keep_file_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

struct Desk {
    root: TempDir,
    started: Recording,
    listings: Arc<AtomicUsize>,
    more: Vec<Registration>,
}

#[derive(Clone, Default)]
struct Screen(Arc<Mutex<Vec<u8>>>);

impl Write for Screen {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn local_state(dir: &Path, profiles: &Value) {
    fs::create_dir_all(dir).unwrap();
    let document = json!({ "profile": { "info_cache": profiles } });
    fs::write(dir.join("Local State"), document.to_string()).unwrap();
}

fn desk() -> Desk {
    let root = tempfile::tempdir().unwrap();
    local_state(
        &root.path().join("chrome"),
        &json!({
            "Default": { "name": "Ledger" },
            "Profile 2": { "name": "Saltmarsh", "user_name": "ossian.vale@larchmere.example" },
        }),
    );
    local_state(
        &root.path().join("chrome-flatpak"),
        &json!({ "Default": { "name": "Tidewater" } }),
    );
    let firefox = root.path().join("firefox");
    for folder in ["q3m8.gullhaven", "z9k1.harbour"] {
        fs::create_dir_all(firefox.join(folder)).unwrap();
    }
    fs::write(
        firefox.join("profiles.ini"),
        "[Profile0]\nName=Gullhaven\nIsRelative=1\nPath=q3m8.gullhaven\nDefault=1\n\n\
         [Profile1]\nName=Harbour\nIsRelative=1\nPath=z9k1.harbour\n\n\
         [General]\nStartWithLastProfile=1\nVersion=2\n",
    )
    .unwrap();
    Desk {
        root,
        started: Recording::default(),
        listings: Arc::default(),
        more: Vec::new(),
    }
}

fn installation(name: &str, id: &'static str, through: Identifier, program: &str) -> Installation {
    Installation {
        name: name.to_owned(),
        command: Command {
            program: PathBuf::from(program),
            leading_arguments: Vec::new(),
        },
        listing: Listing::Known { id, through },
        icon: None,
    }
}

impl Desk {
    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn launcher_dir(&self) -> PathBuf {
        self.path("launcher")
    }

    fn system(
        &self,
        meddling: Option<Meddling>,
        terminal: Option<Terminal>,
    ) -> System<Folders, Listed, Recording, Unguarded> {
        System {
            directories: Folders {
                launcher_dir: self.launcher_dir(),
                data_dirs: vec![
                    ("chrome", NATIVE, self.path("chrome")),
                    ("chrome", FLATPAK, self.path("chrome-flatpak")),
                    ("firefox", FIREFOX, self.path("firefox")),
                ],
                meddling: Mutex::new(meddling),
            },
            installed: Listed(
                vec![
                    installation(
                        "Google Chrome",
                        "chrome",
                        NATIVE,
                        "/opt/google/chrome/chrome",
                    ),
                    installation("Chrome Flatpak", "chrome", FLATPAK, "/usr/bin/flatpak"),
                    installation("Firefox", "firefox", FIREFOX, "/usr/lib/firefox/firefox"),
                ],
                Arc::clone(&self.listings),
                self.more.clone(),
            ),
            starter: self.started.clone(),
            privacy: Unguarded,
            terminal,
        }
    }

    fn run(&self, line: &[&str]) -> Result<Done, Refusal> {
        self.run_meddled(line, None)
    }

    fn run_meddled(&self, line: &[&str], meddling: Option<Meddling>) -> Result<Done, Refusal> {
        self.run_with(line, meddling, None)
    }

    fn run_with(
        &self,
        line: &[&str],
        meddling: Option<Meddling>,
        terminal: Option<Terminal>,
    ) -> Result<Done, Refusal> {
        let arguments =
            Arguments::try_parse_from(std::iter::once("blauncher").chain(line.iter().copied()))
                .unwrap();
        run(
            &arguments,
            self.system(meddling, terminal),
            UNIX_EPOCH + Duration::from_hours(500_000),
        )
    }

    fn run_asked(&self, line: &[&str], typed: &str) -> (Result<Done, Refusal>, String) {
        let screen = Screen::default();
        let terminal = Terminal {
            input: Box::new(io::Cursor::new(typed.as_bytes().to_vec())),
            output: Box::new(screen.clone()),
        };
        let done = self.run_with(line, None, Some(terminal));
        let shown = String::from_utf8(screen.0.lock().unwrap().clone()).unwrap();
        (done, shown)
    }

    fn layout(&self) -> Layout {
        Store::open(&self.system(None, None).directories)
            .layout()
            .clone()
    }

    fn added_heron(&self) -> (String, String, String) {
        let (program, data_dir, icon) = self.heron();
        local_state(
            &self.path("heron-data"),
            &json!({
                "Default": { "name": "Brackenfold" },
                "Profile 3": { "name": "Fernhollow" },
            }),
        );
        self.out(&[
            "browser",
            "add",
            "--program",
            &program,
            "--data-dir",
            &data_dir,
        ]);
        (program, data_dir, icon)
    }

    fn heron_arranged(&self) -> String {
        self.added_heron();
        local_state(
            &self.path("heron-moved"),
            &json!({
                "Default": { "name": "Brackenfold" },
                "Profile 9": { "name": "Sedgewick" },
            }),
        );
        self.out(&["folder", "add", "--name", "Kiln"]);
        self.out(&[
            "profile",
            "edit",
            "added.1/Default",
            "--pin",
            "--folder",
            "Kiln",
            "--name",
            "Night shift",
        ]);
        self.out(&[
            "profile",
            "edit",
            "added.1/Profile 3",
            "--pin",
            "--name",
            "Moorland",
        ]);
        self.out(&[
            "rule",
            "set",
            "heron.larchmere.example",
            "--profile",
            "added.1/Default",
        ]);
        self.out(&[
            "rule",
            "set",
            "fern.larchmere.example",
            "--profile",
            "added.1/Profile 3",
        ]);
        self.out(&[
            "profile",
            "open",
            "added.1/Default",
            "--url",
            "https://heron.larchmere.example/",
        ]);
        self.out(&["profile", "edit", "Ledger", "--pin"]);
        self.path("heron-moved").to_string_lossy().into_owned()
    }

    fn profile_in(&self, data_dir: &str, key: &str) -> ProfileId {
        ProfileId {
            data_dir: self.path(data_dir),
            selector: OsString::from(key),
        }
    }

    fn out(&self, line: &[&str]) -> String {
        self.run(line).unwrap().out
    }

    fn json(&self, line: &[&str]) -> Value {
        let mut line = line.to_vec();
        line.insert(0, "--json");
        serde_json::from_str(&self.out(&line)).unwrap()
    }

    fn heron(&self) -> (String, String, String) {
        local_state(
            &self.path("heron-data"),
            &json!({ "Default": { "name": "Brackenfold" } }),
        );
        fs::write(self.path("heron"), "").unwrap();
        fs::write(self.path("heron.png"), b"\x89PNG\r\n\x1a\nHeron").unwrap();
        (
            self.path("heron").to_string_lossy().into_owned(),
            self.path("heron-data").to_string_lossy().into_owned(),
            self.path("heron.png").to_string_lossy().into_owned(),
        )
    }

    fn listings(&self) -> usize {
        self.listings.load(Ordering::SeqCst)
    }

    fn kept(&self) -> (Vec<ProfileId>, Vec<Site>) {
        let store = Store::open(&self.system(None, None).directories);
        (store.layout().pinned.clone(), store.layout().rules.clone())
    }

    fn saltmarsh(&self) -> ProfileId {
        ProfileId {
            data_dir: self.path("chrome"),
            selector: OsString::from("Profile 2"),
        }
    }

    fn saltmarsh_gone(&self) {
        self.out(&["profile", "edit", "Saltmarsh", "--pin"]);
        self.out(&[
            "rule",
            "set",
            "saltmarsh.larchmere.example",
            "--profile",
            "Saltmarsh",
        ]);
        local_state(
            &self.path("chrome"),
            &json!({ "Default": { "name": "Ledger" } }),
        );
    }

    fn started(&self) -> Vec<(PathBuf, Vec<String>)> {
        self.started
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(program, arguments)| {
                (
                    program.clone(),
                    arguments
                        .iter()
                        .map(|argument| argument.to_string_lossy().into_owned())
                        .collect(),
                )
            })
            .collect()
    }
}

fn references(profiles: &Value) -> Vec<String> {
    profiles
        .as_array()
        .unwrap()
        .iter()
        .map(|profile| profile["reference"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_profiles_are_listed_by_reference_in_name_order_in_aligned_columns() {
    let desk = desk();

    assert_eq!(
        desk.out(&["profile", "list"]),
        "Profile                  Name       Folder  Pinned  Account\n\
         firefox/q3m8.gullhaven   Gullhaven          no\n\
         firefox/z9k1.harbour     Harbour            no\n\
         chrome.native/Default    Ledger             no\n\
         chrome.native/Profile 2  Saltmarsh          no      ossian.vale@larchmere.example\n\
         chrome.flatpak/Default   Tidewater          no\n"
    );
}

#[test]
fn a_search_lists_only_the_profiles_it_matches() {
    let desk = desk();

    assert_eq!(
        references(&desk.json(&["profile", "list", "harb"])),
        ["firefox/z9k1.harbour"]
    );
}

#[test]
fn the_list_of_one_browser_holds_only_that_browsers_profiles() {
    let desk = desk();

    assert_eq!(
        references(&desk.json(&["profile", "list", "--browser", "Chrome.Native"])),
        ["chrome.native/Default", "chrome.native/Profile 2"]
    );
}

#[test]
fn a_profile_is_listed_as_json_with_each_of_its_fields() {
    let desk = desk();
    desk.out(&["folder", "add", "--name", "Ledgers", "--icon", "wallet"]);
    desk.out(&[
        "profile",
        "edit",
        "chrome.native/Profile 2",
        "--name",
        "Night shift",
        "--pin",
        "--folder",
        "ledgers",
    ]);
    desk.out(&["profile", "open", "Night shift"]);

    assert_eq!(
        desk.json(&["profile", "list", "--pinned"]),
        json!([{
            "reference": "chrome.native/Profile 2",
            "browser": "chrome.native",
            "key": "Profile 2",
            "name": "Night shift",
            "own_name": "Night shift",
            "browsers_name": "Saltmarsh",
            "account": "ossian.vale@larchmere.example",
            "folder": "Ledgers",
            "pinned": true,
            "managed": false,
            "uses": 1,
        }])
    );
}

#[test]
fn the_list_of_a_folder_holds_only_the_profiles_filed_in_it() {
    let desk = desk();
    desk.out(&["folder", "add", "--name", "Harbour Work"]);
    desk.out(&["profile", "edit", "Gullhaven", "--folder", "harbour work"]);

    assert_eq!(
        references(&desk.json(&["profile", "list", "--folder", "Harbour Work"])),
        ["firefox/q3m8.gullhaven"]
    );
}

#[test]
fn a_profile_edit_that_cannot_be_made_whole_changes_nothing() {
    let desk = desk();

    let refused = desk.run(&["profile", "edit", "Tidewater", "--pin", "--folder", "Kiln"]);

    assert!(
        matches!(&refused, Err(Refusal::NoSuchFolder { name }) if name == "Kiln"),
        "{refused:?}"
    );
    assert_eq!(desk.json(&["profile", "list", "--pinned"]), json!([]));
}

#[test]
fn a_profile_loses_its_name_its_pin_and_its_folder_in_one_edit() {
    let desk = desk();
    desk.out(&["folder", "add", "--name", "Kiln"]);
    desk.out(&[
        "profile",
        "edit",
        "Tidewater",
        "--name",
        "Brine",
        "--pin",
        "--folder",
        "Kiln",
    ]);

    desk.out(&[
        "profile",
        "edit",
        "chrome.flatpak/default",
        "--no-name",
        "--unpin",
        "--no-folder",
    ]);

    let listed = &desk.json(&["profile", "list", "tidewater"])[0];
    assert_eq!(
        (&listed["own_name"], &listed["pinned"], &listed["folder"]),
        (&Value::Null, &Value::Bool(false), &Value::Null)
    );
}

#[test]
fn a_name_several_profiles_hold_is_refused_naming_each_of_them() {
    let desk = desk();

    let refused = desk.run(&["profile", "open", "default"]);

    assert!(
        matches!(
            &refused,
            Err(Refusal::Reference(ReferenceError::SeveralProfiles { matches, .. }))
                if *matches == ["chrome.native/Default", "chrome.flatpak/Default"]
        ),
        "{refused:?}"
    );
    assert_eq!(desk.started(), []);
}

#[test]
fn a_profile_opens_through_its_browsers_own_arguments_with_the_link_and_a_private_window() {
    let desk = desk();

    desk.out(&[
        "profile",
        "open",
        "firefox/z9k1.harbour",
        "--url",
        "https://ledger.larchmere.example/accounts?q=1",
        "--private",
    ]);

    assert_eq!(
        desk.started(),
        [(
            PathBuf::from("/usr/lib/firefox/firefox"),
            vec![
                "--profile".to_owned(),
                desk.path("firefox")
                    .join("z9k1.harbour")
                    .to_string_lossy()
                    .into_owned(),
                "--private-window".to_owned(),
                "https://ledger.larchmere.example/accounts?q=1".to_owned(),
            ]
        )]
    );
}

#[test]
fn opening_a_profile_records_its_use_and_its_site() {
    let desk = desk();

    desk.out(&[
        "profile",
        "open",
        "Ledger",
        "--url",
        "https://ledger.larchmere.example/",
    ]);
    desk.out(&["profile", "open", "Ledger"]);

    assert_eq!(
        desk.json(&["profile", "list", "ledger"])[0]["uses"],
        json!(2)
    );
}

#[test]
fn folders_are_made_renamed_given_an_icon_and_removed() {
    let desk = desk();
    desk.out(&["folder", "add", "--name", "Kiln"]);
    desk.out(&["folder", "add", "--name", "Brine", "--icon", "leaf"]);
    desk.out(&["profile", "edit", "Ledger", "--folder", "Kiln"]);
    desk.out(&[
        "folder",
        "edit",
        "kiln",
        "--name",
        "Kiln Yard",
        "--icon",
        "flask",
    ]);
    let listed = desk.out(&["folder", "list"]);

    desk.out(&["folder", "remove", "BRINE"]);

    assert_eq!(
        (listed, desk.json(&["folder", "list"])),
        (
            "Folder     Icon   Profiles\n\
             Kiln Yard  flask  1\n\
             Brine      leaf   0\n"
                .to_owned(),
            json!([{ "name": "Kiln Yard", "icon": "flask", "profiles": ["chrome.native/Default"] }])
        )
    );
}

#[test]
fn a_site_rule_is_set_listed_and_removed() {
    let desk = desk();
    desk.out(&[
        "rule",
        "set",
        "Ledger.Larchmere.Example",
        "--profile",
        "Gullhaven",
    ]);
    let listed = desk.json(&["rule", "list"]);

    desk.out(&["rule", "remove", "ledger.larchmere.example"]);

    assert_eq!(
        (listed, desk.out(&["rule", "list"])),
        (
            json!([{
                "site": "ledger.larchmere.example",
                "profile": "firefox/q3m8.gullhaven",
                "data_dir": desk.path("firefox").to_string_lossy(),
                "key": "q3m8.gullhaven",
            }]),
            String::new()
        )
    );
}

#[test]
fn removing_a_rule_a_site_does_not_have_is_refused() {
    let desk = desk();

    let refused = desk.run(&["rule", "remove", "ledger.larchmere.example"]);

    assert_eq!(
        refused.map(drop).unwrap_err().to_string(),
        "No site rule is kept for ledger.larchmere.example"
    );
}

#[test]
fn a_browser_added_by_hand_is_listed_given_an_icon_and_removed_by_its_reference() {
    let desk = desk();
    let (program, data_dir, icon) = desk.heron();

    let added = desk.out(&[
        "browser",
        "add",
        "--program",
        &program,
        "--data-dir",
        &data_dir,
    ]);
    desk.out(&["browser", "icon", "set", "added.1", "--path", &icon]);
    let listed = desk.json(&["browser", "list"])[3].clone();
    let profiles = references(&desk.json(&["profile", "list", "brackenfold"]));
    desk.out(&["browser", "remove", "added.1"]);

    assert_eq!(
        (
            added,
            listed,
            profiles,
            desk.json(&["browser", "list"]).as_array().unwrap().len()
        ),
        (
            "added.1\n".to_owned(),
            json!({
                "reference": "added.1",
                "name": "heron",
                "family": "chromium",
                "data_dir": data_dir,
                "program": program,
                "added": true,
                "icon": icon,
            }),
            vec!["added.1/Default".to_owned()],
            3
        )
    );
}

#[test]
fn a_browser_added_with_a_picture_is_listed_with_it_until_the_picture_is_removed() {
    let desk = desk();
    let (program, data_dir, icon) = desk.heron();
    desk.out(&[
        "browser",
        "add",
        "--program",
        &program,
        "--data-dir",
        &data_dir,
        "--icon",
        &icon,
    ]);
    let pictured = desk.json(&["browser", "list"])[3]["icon"].clone();

    desk.out(&["browser", "icon", "remove", "added.1"]);

    assert_eq!(
        (pictured, desk.json(&["browser", "list"])[3]["icon"].clone()),
        (json!(icon), Value::Null)
    );
}

#[test]
fn a_file_that_is_not_a_picture_is_refused_as_a_browsers_icon_and_the_old_one_stays() {
    let desk = desk();
    let (program, data_dir, icon) = desk.heron();
    desk.out(&[
        "browser",
        "add",
        "--program",
        &program,
        "--data-dir",
        &data_dir,
        "--icon",
        &icon,
    ]);
    fs::write(desk.path("heron.txt"), "Ossian's notes").unwrap();
    let notes = desk.path("heron.txt").to_string_lossy().into_owned();

    let refused = desk.run(&["browser", "icon", "set", "added.1", "--path", &notes]);

    assert_eq!(
        (
            refused.map(drop).unwrap_err().to_string(),
            desk.json(&["browser", "list"])[3]["icon"].clone()
        ),
        (
            format!("{notes} is not an image the launcher can show"),
            json!(icon)
        )
    );
}

#[test]
fn every_data_folder_is_listed_once_with_its_browser() {
    let desk = desk();

    assert_eq!(
        desk.out(&["browser", "list"]),
        format!(
            "Browser         Name            Family    Data folder\n\
             chrome.native   Google Chrome   Chromium  {}\n\
             chrome.flatpak  Chrome Flatpak  Chromium  {}\n\
             firefox         Firefox         Firefox   {}\n",
            desk.path("chrome").display(),
            desk.path("chrome-flatpak").display(),
            desk.path("firefox").display()
        )
    );
}

#[test]
fn a_browser_the_launcher_finds_is_neither_changed_nor_removed() {
    let desk = desk();
    let picture = desk.path("heron.png").to_string_lossy().into_owned();

    let refused: Vec<String> = [
        vec!["browser", "remove", "firefox"],
        vec!["browser", "icon", "set", "firefox", "--path", &picture],
        vec!["browser", "icon", "remove", "Firefox"],
        vec!["browser", "edit", "firefox", "--icon", &picture],
        vec!["browser", "remove", "chrome"],
    ]
    .iter()
    .map(|line| desk.run(line).map(drop).unwrap_err().to_string())
    .collect();

    assert_eq!(
        refused,
        [
            "firefox is a browser the launcher finds by itself; only a browser added by hand is changed or removed",
            "firefox is a browser the launcher finds by itself; only a browser added by hand is changed or removed",
            "firefox is a browser the launcher finds by itself; only a browser added by hand is changed or removed",
            "firefox is a browser the launcher finds by itself; only a browser added by hand is changed or removed",
            "“chrome” names several browsers: chrome.native, chrome.flatpak",
        ]
    );
}

#[test]
fn settings_change_together_and_read_back_all_or_one() {
    let desk = desk();

    desk.out(&[
        "settings",
        "--set",
        "theme=dark",
        "spacing=spacious",
        "sort-by=recently-used",
        "close-after-open=off",
        "work-mark=none",
    ]);

    assert_eq!(
        (
            desk.out(&["settings", "--get"]),
            desk.out(&["settings", "--get", "sort-by"]),
            desk.json(&["settings", "--get", "sort-by"]),
        ),
        (
            "theme             dark\n\
             spacing           spacious\n\
             sort-by           recently-used\n\
             close-after-open  off\n\
             work-mark         none\n"
                .to_owned(),
            "recently-used\n".to_owned(),
            json!({ "sort-by": "recently-used" }),
        )
    );
}

#[test]
fn the_settings_are_read_as_json_by_their_keys() {
    let desk = desk();

    assert_eq!(
        desk.json(&["settings", "--get"]),
        json!({
            "theme": "system",
            "spacing": "compact",
            "sort-by": "name",
            "close-after-open": "on",
            "work-mark": "before-name",
        })
    );
}

#[test]
fn a_database_that_fails_its_check_is_refused_and_left_as_it_was() {
    let desk = desk();
    fs::create_dir_all(desk.launcher_dir()).unwrap();
    let database = desk.launcher_dir().join("launcher.redb");
    fs::write(&database, b"Ossian's notes, not a database").unwrap();

    let refused = desk.run(&["folder", "add", "--name", "Kiln"]);

    assert!(
        matches!(&refused, Err(Refusal::Database(failure)) if matches!(**failure, StoreError::NotADatabase { .. })),
        "{refused:?}"
    );
    assert_eq!(
        fs::read(&database).unwrap(),
        b"Ossian's notes, not a database"
    );
}

fn holder(launcher_dir: &Path) -> TcpListener {
    fs::create_dir_all(launcher_dir).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    fs::write(
        launcher_dir.join("instance.port"),
        format!("{port} {TOKEN}\n"),
    )
    .unwrap();
    listener
}

fn told(listener: TcpListener, ran: &Arc<AtomicBool>) -> JoinHandle<Option<String>> {
    listener.set_nonblocking(true).unwrap();
    let ran = Arc::clone(ran);
    thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            let finished = ran.load(Ordering::SeqCst);
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let mut line = String::new();
                    BufReader::new(&stream).read_line(&mut line).unwrap();
                    writeln!(&stream, "{REPLY}").unwrap();
                    return Some(line);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock && !finished => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return None,
            }
        }
        None
    })
}

#[test]
fn a_writing_command_tells_the_open_window_its_database_changed() {
    let desk = desk();
    let ran = Arc::new(AtomicBool::new(false));
    let serving = told(holder(&desk.launcher_dir()), &ran);

    desk.out(&["profile", "edit", "Harbour", "--pin"]);
    ran.store(true, Ordering::SeqCst);

    assert_eq!(serving.join().unwrap(), Some(format!("{TOKEN} changed\n")));
}

#[test]
fn a_reading_command_tells_the_open_window_nothing() {
    let desk = desk();
    let listener = holder(&desk.launcher_dir());
    listener.set_nonblocking(true).unwrap();

    desk.out(&["profile", "list"]);
    desk.out(&["settings", "--get"]);

    assert_eq!(
        listener.accept().map(drop).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
}

#[test]
fn a_profile_edit_whose_folder_another_program_removes_meanwhile_changes_nothing() {
    let desk = desk();
    desk.out(&["folder", "add", "--name", "Kiln"]);
    let launcher_dir = desk.launcher_dir();
    let removing: Meddling = Box::new(move || {
        let elsewhere = Folders {
            launcher_dir,
            data_dirs: Vec::new(),
            meddling: Mutex::new(None),
        };
        Store::open(&elsewhere)
            .edit_layout(
                &Edit::DeleteFolder(FolderId(1)),
                &BTreeSet::new(),
                &BTreeSet::new(),
            )
            .unwrap();
    });

    let refused = desk.run_meddled(
        &[
            "profile",
            "edit",
            "Tidewater",
            "--name",
            "Brine",
            "--pin",
            "--folder",
            "Kiln",
        ],
        Some(removing),
    );

    assert!(
        matches!(
            refused,
            Err(Refusal::Session(SessionError::Edit(EditError::Layout(
                LayoutError::NoSuchFolder {
                    folder: FolderId(1)
                }
            ))))
        ),
        "{refused:?}"
    );
    let listed = &desk.json(&["profile", "list", "tidewater"])[0];
    assert_eq!(
        (&listed["own_name"], &listed["pinned"], &listed["folder"]),
        (&Value::Null, &Value::Bool(false), &Value::Null)
    );
}

#[test]
fn reading_the_settings_lists_no_browser_while_listing_profiles_does() {
    let desk = desk();

    desk.out(&["settings", "--get"]);
    let after_settings = desk.listings.load(Ordering::SeqCst);
    desk.out(&["profile", "list"]);

    assert_eq!(
        (after_settings, desk.listings.load(Ordering::SeqCst) > 0),
        (0, true)
    );
}

#[test]
fn only_a_command_that_reads_profiles_lists_the_browsers() {
    let desk = desk();
    let (program, data_dir, icon) = desk.heron();
    let commands: [&[&str]; 21] = [
        &["profile", "list"],
        &["profile", "open", "Ledger"],
        &["profile", "edit", "Ledger", "--pin"],
        &[
            "rule",
            "set",
            "ledger.larchmere.example",
            "--profile",
            "Ledger",
        ],
        &["rule", "list"],
        &["folder", "list"],
        &["browser", "list"],
        &[
            "browser",
            "add",
            "--program",
            &program,
            "--data-dir",
            &data_dir,
        ],
        &["settings", "--get"],
        &["settings", "--set", "theme=dark"],
        &["folder", "add", "--name", "Brine"],
        &["folder", "edit", "Brine", "--name", "Brine Yard"],
        &["folder", "remove", "Brine Yard"],
        &["rule", "remove", "ledger.larchmere.example"],
        &["browser", "icon", "set", "added.1", "--path", &icon],
        &["browser", "icon", "remove", "added.1"],
        &["browser", "edit", "added.1", "--program", &program],
        &["browser", "edit", "added.1", "--icon", &icon],
        &["browser", "edit", "added.1", "--data-dir", &data_dir],
        &["browser", "remove", "added.1"],
        &["settings", "--get", "theme"],
    ];

    let listed: Vec<(String, usize)> = commands
        .iter()
        .map(|line| {
            let before = desk.listings();
            desk.out(line);
            (line[..2].join(" "), desk.listings() - before)
        })
        .collect();

    assert_eq!(
        listed,
        [
            ("profile list", 1),
            ("profile open", 1),
            ("profile edit", 1),
            ("rule set", 1),
            ("rule list", 1),
            ("folder list", 1),
            ("browser list", 1),
            ("browser add", 1),
            ("settings --get", 0),
            ("settings --set", 0),
            ("folder add", 0),
            ("folder edit", 0),
            ("folder remove", 0),
            ("rule remove", 0),
            ("browser icon", 0),
            ("browser icon", 0),
            ("browser edit", 0),
            ("browser edit", 0),
            ("browser edit", 1),
            ("browser remove", 0),
            ("settings --get", 0),
        ]
        .map(|(command, count)| (command.to_owned(), count))
    );
}

#[test]
fn a_key_of_a_profile_gone_from_its_browser_stays_through_every_command_that_reads_no_profile() {
    let desk = desk();
    let (program, data_dir, icon) = desk.heron();
    desk.out(&[
        "browser",
        "add",
        "--program",
        &program,
        "--data-dir",
        &data_dir,
    ]);
    desk.out(&[
        "rule",
        "set",
        "ledger.larchmere.example",
        "--profile",
        "Ledger",
    ]);
    desk.saltmarsh_gone();

    for line in [
        vec!["settings", "--set", "theme=dark"],
        vec!["folder", "add", "--name", "Brine"],
        vec!["folder", "edit", "Brine", "--name", "Brine Yard"],
        vec!["folder", "remove", "Brine Yard"],
        vec!["rule", "remove", "ledger.larchmere.example"],
        vec!["browser", "icon", "set", "added.1", "--path", &icon],
        vec!["browser", "icon", "remove", "added.1"],
        vec!["browser", "remove", "added.1"],
    ] {
        desk.out(&line);
    }

    assert_eq!(
        desk.kept(),
        (
            vec![desk.saltmarsh()],
            vec![Site {
                host: "saltmarsh.larchmere.example".parse().unwrap(),
                profile: desk.saltmarsh(),
            }]
        )
    );
}

#[test]
fn the_next_command_that_reads_drops_the_key_of_a_profile_gone_from_its_browser() {
    let desk = desk();
    desk.saltmarsh_gone();
    desk.out(&["folder", "add", "--name", "Brine"]);

    desk.out(&["profile", "edit", "Ledger", "--pin"]);

    assert_eq!(
        desk.kept(),
        (
            vec![ProfileId {
                data_dir: desk.path("chrome"),
                selector: OsString::from("Default"),
            }],
            Vec::new()
        )
    );
}

#[test]
fn a_rule_is_removed_with_the_database_holding_the_others() {
    let desk = desk();
    desk.out(&[
        "rule",
        "set",
        "ledger.larchmere.example",
        "--profile",
        "Ledger",
    ]);
    desk.out(&[
        "rule",
        "set",
        "tidewater.larchmere.example",
        "--profile",
        "Tidewater",
    ]);

    desk.out(&["rule", "remove", "ledger.larchmere.example"]);

    assert_eq!(
        desk.kept().1,
        [Site {
            host: "tidewater.larchmere.example".parse().unwrap(),
            profile: ProfileId {
                data_dir: desk.path("chrome-flatpak"),
                selector: OsString::from("Default"),
            },
        }]
    );
}

fn removing_osprey(folders: &[&str], files: &[&str]) -> String {
    let mut desk = desk();
    for folder in folders {
        fs::create_dir_all(desk.path(folder)).unwrap();
    }
    for file in files {
        fs::write(desk.path(file), "Ossian's notes, not a profile list").unwrap();
    }
    desk.more.push(Registration {
        name: "Osprey".to_owned(),
        command: Command {
            program: PathBuf::from("/opt/osprey/osprey"),
            leading_arguments: Vec::new(),
        },
        matched: Match::Unlisted {
            candidate_data_dirs: vec![desk.path("config/osprey"), desk.path("home/.osprey")],
        },
        icon: None,
    });
    desk.run(&["browser", "remove", "osprey"])
        .map(drop)
        .unwrap_err()
        .to_string()
}

#[test]
fn an_unlisted_browser_is_found_by_the_first_of_its_folders_holding_a_profile_list() {
    let found = "osprey is a browser the launcher finds by itself; only a browser added by hand is changed or removed";
    let unknown = "No browser is called “osprey”";

    assert_eq!(
        [
            removing_osprey(&["config/osprey"], &["config/osprey/Local State"]),
            removing_osprey(&[], &[]),
            removing_osprey(&["config/osprey"], &[]),
            removing_osprey(
                &["config/osprey", "home/.osprey"],
                &["home/.osprey/profiles.ini"]
            ),
        ],
        [found, unknown, unknown, found]
    );
}

#[test]
fn a_browsers_program_alone_is_changed_keeping_its_reference_place_folder_and_picture() {
    let desk = desk();
    let (_, data_dir, icon) = desk.added_heron();
    desk.out(&["browser", "icon", "set", "added.1", "--path", &icon]);
    local_state(
        &desk.path("wren-data"),
        &json!({ "Default": { "name": "Wrenfield" } }),
    );
    fs::write(desk.path("wren"), "").unwrap();
    let wren = desk.path("wren").to_string_lossy().into_owned();
    let wren_data = desk.path("wren-data").to_string_lossy().into_owned();
    desk.out(&[
        "browser",
        "add",
        "--program",
        &wren,
        "--data-dir",
        &wren_data,
    ]);
    fs::write(desk.path("heronwick"), "").unwrap();
    let heronwick = desk.path("heronwick").to_string_lossy().into_owned();

    desk.out(&["browser", "edit", "added.1", "--program", &heronwick]);

    let listed = desk.json(&["browser", "list"]);
    assert_eq!(
        (listed[3].clone(), listed[4]["reference"].clone()),
        (
            json!({
                "reference": "added.1",
                "name": "heronwick",
                "family": "chromium",
                "data_dir": data_dir,
                "program": heronwick,
                "added": true,
                "icon": icon,
            }),
            json!("added.2")
        )
    );
}

#[test]
fn a_browsers_picture_alone_is_changed_by_editing_it() {
    let desk = desk();
    let (program, data_dir, icon) = desk.added_heron();

    desk.out(&["browser", "edit", "added.1", "--icon", &icon]);

    assert_eq!(
        desk.json(&["browser", "list"])[3],
        json!({
            "reference": "added.1",
            "name": "heron",
            "family": "chromium",
            "data_dir": data_dir,
            "program": program,
            "added": true,
            "icon": icon,
        })
    );
}

#[test]
fn a_browsers_program_folder_and_picture_change_together_and_nothing_is_asked_when_nothing_is_kept()
{
    let desk = desk();
    desk.added_heron();
    local_state(
        &desk.path("heron-moved"),
        &json!({ "Profile 9": { "name": "Sedgewick" } }),
    );
    fs::write(desk.path("heronwick"), "").unwrap();
    let heronwick = desk.path("heronwick").to_string_lossy().into_owned();
    let moved = desk.path("heron-moved").to_string_lossy().into_owned();
    let icon = desk.path("heron.png").to_string_lossy().into_owned();

    let (done, shown) = desk.run_asked(
        &[
            "browser",
            "edit",
            "added.1",
            "--program",
            &heronwick,
            "--data-dir",
            &moved,
            "--icon",
            &icon,
        ],
        "",
    );

    assert_eq!(
        (
            done.unwrap(),
            shown,
            desk.json(&["browser", "list"])[3].clone(),
            references(&desk.json(&["profile", "list", "--browser", "added.1"]))
        ),
        (
            Done::default(),
            String::new(),
            json!({
                "reference": "added.1",
                "name": "heronwick",
                "family": "chromium",
                "data_dir": moved,
                "program": heronwick,
                "added": true,
                "icon": icon,
            }),
            vec!["added.1/Profile 9".to_owned()]
        )
    );
}

#[test]
fn a_browser_edit_the_checks_of_adding_refuse_changes_nothing() {
    let desk = desk();
    let (_, _, icon) = desk.added_heron();
    desk.out(&["browser", "icon", "set", "added.1", "--path", &icon]);
    let before = desk.json(&["browser", "list"]);
    local_state(
        &desk.path("wren-data"),
        &json!({ "Default": { "name": "Wrenfield" } }),
    );
    fs::write(desk.path("wren"), "").unwrap();
    let wren = desk.path("wren").to_string_lossy().into_owned();
    let wren_data = desk.path("wren-data").to_string_lossy().into_owned();
    desk.out(&[
        "browser",
        "add",
        "--program",
        &wren,
        "--data-dir",
        &wren_data,
    ]);
    fs::create_dir_all(desk.path("empty")).unwrap();
    fs::write(desk.path("heron.txt"), "Ossian's notes").unwrap();
    let text = |name: &str| desk.path(name).to_string_lossy().into_owned();

    let refused: Vec<String> = [
        vec!["--program", &text("missing")],
        vec!["--data-dir", &text("empty")],
        vec!["--data-dir", &wren_data],
        vec!["--data-dir", &text("firefox")],
        vec!["--icon", &text("heron.txt")],
        vec!["--program", &wren, "--icon", &text("heron.txt")],
    ]
    .iter()
    .map(|options| {
        let mut line = vec!["browser", "edit", "added.1"];
        line.extend(options.iter().copied());
        desk.run(&line).map(drop).unwrap_err().to_string()
    })
    .collect();

    assert_eq!(
        (refused, desk.json(&["browser", "list"])[3].clone()),
        (
            vec![
                format!(
                    "{} is not a full path to a file that exists",
                    text("missing")
                ),
                format!("The folder {} holds no browser profile file", text("empty")),
                format!("The data folder {wren_data} is already added for wren"),
                format!(
                    "The data folder {} is already read for Firefox",
                    text("firefox")
                ),
                format!(
                    "{} is not an image the launcher can show",
                    text("heron.txt")
                ),
                format!(
                    "{} is not an image the launcher can show",
                    text("heron.txt")
                ),
            ],
            before[3].clone()
        )
    );
}

#[test]
fn carrying_moves_what_is_kept_to_the_same_profiles_in_the_new_folder_and_drops_the_rest() {
    let desk = desk();
    let moved = desk.heron_arranged();

    desk.out(&[
        "browser",
        "edit",
        "added.1",
        "--data-dir",
        &moved,
        "--stored",
        "carry",
    ]);

    let layout = desk.layout();
    let landed = desk.profile_in("heron-moved", "Default");
    assert_eq!(
        (
            layout.pinned,
            layout.names,
            layout.filed.into_iter().collect::<Vec<_>>(),
            layout.rules,
            layout.uses.into_iter().collect::<Vec<_>>(),
            layout.last_opened,
        ),
        (
            vec![landed.clone(), desk.profile_in("chrome", "Default")],
            vec![LocalName {
                profile: landed.clone(),
                name: "Night shift".to_owned(),
            }],
            vec![(landed.clone(), FolderId(1))],
            vec![Site {
                host: "heron.larchmere.example".parse().unwrap(),
                profile: landed.clone(),
            }],
            vec![(
                landed.clone(),
                Use {
                    last: UNIX_EPOCH + Duration::from_hours(500_000),
                    count: 1,
                }
            )],
            vec![Site {
                host: "heron.larchmere.example".parse().unwrap(),
                profile: landed,
            }],
        )
    );
}

#[test]
fn dropping_removes_everything_kept_for_the_browsers_profiles_and_nothing_else() {
    let desk = desk();
    let moved = desk.heron_arranged();

    desk.out(&[
        "browser",
        "edit",
        "added.1",
        "--data-dir",
        &moved,
        "--stored",
        "drop",
    ]);

    let layout = desk.layout();
    assert_eq!(
        (
            layout.pinned,
            layout.names,
            layout.filed.len(),
            layout.rules,
            layout.uses.len(),
            layout.last_opened,
            layout.folders.len(),
        ),
        (
            vec![desk.profile_in("chrome", "Default")],
            Vec::new(),
            0,
            Vec::new(),
            0,
            Vec::new(),
            1,
        )
    );
}

fn the_question(desk: &Desk) -> String {
    format!(
        "The data folder of added.1 changes from {} to {}. The launcher keeps, for this browser's profiles:\n\
         \x20 2 pins, 1 with the same profile in the new folder\n\
         \x20 2 names of your own, 1 with the same profile in the new folder\n\
         \x20 1 profile filed in a folder, 1 with the same profile in the new folder\n\
         \x20 2 site rules, 1 with the same profile in the new folder\n\
         \x20 1 count of uses, 1 with the same profile in the new folder\n\
         \x20 1 profile last used for a site, 1 with the same profile in the new folder\n\
         6 of these 9 can be carried over to the new folder; the other 3 are lost either way.\n\
         Carry them over? Yes carries them over; no drops them all. [yes/no] ",
        desk.path("heron-data").display(),
        desk.path("heron-moved").display()
    )
}

#[test]
fn a_move_with_things_kept_asks_with_the_counts_and_yes_carries_them_over() {
    let desk = desk();
    let moved = desk.heron_arranged();

    let (done, shown) = desk.run_asked(
        &["browser", "edit", "added.1", "--data-dir", &moved],
        "yes\n",
    );

    assert_eq!(
        (done.map(drop).is_ok(), shown, desk.layout().pinned),
        (
            true,
            the_question(&desk),
            vec![
                desk.profile_in("heron-moved", "Default"),
                desk.profile_in("chrome", "Default")
            ]
        )
    );
}

#[test]
fn answering_no_drops_everything_kept_for_the_browsers_profiles() {
    let desk = desk();
    let moved = desk.heron_arranged();

    let (done, _) = desk.run_asked(&["browser", "edit", "added.1", "--data-dir", &moved], "n\n");

    assert_eq!(
        (done.map(drop).is_ok(), desk.layout().pinned),
        (true, vec![desk.profile_in("chrome", "Default")])
    );
}

#[test]
fn an_answer_that_is_neither_yes_nor_no_is_asked_again() {
    let desk = desk();
    let moved = desk.heron_arranged();

    let (done, shown) = desk.run_asked(
        &["browser", "edit", "added.1", "--data-dir", &moved],
        "perhaps\nY\n",
    );

    assert_eq!(
        (done.map(drop).is_ok(), shown, desk.layout().rules.len()),
        (
            true,
            format!("{}Answer yes or no. [yes/no] ", the_question(&desk)),
            1
        )
    );
}

#[test]
fn the_end_of_input_before_an_answer_changes_nothing_and_is_refused() {
    let desk = desk();
    let moved = desk.heron_arranged();
    let before = (desk.layout(), desk.json(&["browser", "list"]));

    let (done, shown) = desk.run_asked(&["browser", "edit", "added.1", "--data-dir", &moved], "");

    assert_eq!(
        (
            done.map(drop).unwrap_err().to_string(),
            shown,
            (desk.layout(), desk.json(&["browser", "list"]))
        ),
        (
            "No answer was given, so nothing is changed".to_owned(),
            format!("{}\n", the_question(&desk)),
            before
        )
    );
}

#[test]
fn a_move_with_things_kept_and_no_terminal_to_ask_is_refused_naming_stored() {
    let desk = desk();
    let moved = desk.heron_arranged();
    let before = (desk.layout(), desk.json(&["browser", "list"]));

    let refused = desk.run(&["browser", "edit", "added.1", "--data-dir", &moved]);

    assert_eq!(
        (
            refused.map(drop).unwrap_err().to_string(),
            (desk.layout(), desk.json(&["browser", "list"]))
        ),
        (
            "The data folder changes and the launcher keeps things for this browser's profiles; with no terminal to ask, say what becomes of them with --stored carry or --stored drop".to_owned(),
            before
        )
    );
}

#[test]
fn naming_the_same_data_folder_again_asks_nothing_and_keeps_everything() {
    let desk = desk();
    desk.heron_arranged();
    let before = desk.layout();
    let same = desk.path("heron-data").to_string_lossy().into_owned();

    desk.out(&["browser", "edit", "added.1", "--data-dir", &same]);

    assert_eq!(desk.layout(), before);
}

#[test]
fn a_browser_edit_tells_the_open_window_its_database_changed() {
    let desk = desk();
    let (_, _, icon) = desk.added_heron();
    let ran = Arc::new(AtomicBool::new(false));
    let serving = told(holder(&desk.launcher_dir()), &ran);

    desk.out(&["browser", "edit", "added.1", "--icon", &icon]);
    ran.store(true, Ordering::SeqCst);

    assert_eq!(serving.join().unwrap(), Some(format!("{TOKEN} changed\n")));
}

#[test]
fn a_key_of_a_profile_gone_from_the_old_folder_is_not_carried_to_the_same_key_in_the_new_one() {
    let desk = desk();
    desk.added_heron();
    desk.out(&["profile", "edit", "added.1/Profile 3", "--pin"]);
    local_state(
        &desk.path("heron-data"),
        &json!({ "Default": { "name": "Brackenfold" } }),
    );
    local_state(
        &desk.path("heron-moved"),
        &json!({
            "Default": { "name": "Brackenfold" },
            "Profile 3": { "name": "Fernhollow" },
        }),
    );
    let moved = desk.path("heron-moved").to_string_lossy().into_owned();

    desk.out(&[
        "browser",
        "edit",
        "added.1",
        "--data-dir",
        &moved,
        "--stored",
        "carry",
    ]);

    assert_eq!(desk.layout().pinned, []);
}
