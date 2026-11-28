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

use browser_launcher_core::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Listing,
};
use browser_launcher_core::launch::{StartError, Starter};
use browser_launcher_core::layout::{Edit, FolderId, LayoutError};
use browser_launcher_core::limits::{Limits, SystemLimits};
use browser_launcher_core::locate::{Directories, Privacy};
use browser_launcher_core::reference::ReferenceError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::{EditError, Store, StoreError};
use browser_launcher_core::table::BrowserEntry;
use clap::Parser;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::arguments::Arguments;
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

struct Listed(Vec<Installation>, Arc<AtomicUsize>);

impl InstalledBrowsers for Listed {
    fn list(&self) -> Vec<Installation> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.clone()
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

    fn system(&self, meddling: Option<Meddling>) -> System<Folders, Listed, Recording, Unguarded> {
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
            ),
            starter: self.started.clone(),
            privacy: Unguarded,
        }
    }

    fn run(&self, line: &[&str]) -> Result<Done, Refusal> {
        self.run_meddled(line, None)
    }

    fn run_meddled(&self, line: &[&str], meddling: Option<Meddling>) -> Result<Done, Refusal> {
        let arguments =
            Arguments::try_parse_from(std::iter::once("blauncher").chain(line.iter().copied()))
                .unwrap();
        run(
            &arguments,
            self.system(meddling),
            UNIX_EPOCH + Duration::from_hours(500_000),
        )
    }

    fn out(&self, line: &[&str]) -> String {
        self.run(line).unwrap().out
    }

    fn json(&self, line: &[&str]) -> Value {
        let mut line = line.to_vec();
        line.insert(0, "--json");
        serde_json::from_str(&self.out(&line)).unwrap()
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
    local_state(
        &desk.path("heron-data"),
        &json!({ "Default": { "name": "Brackenfold" } }),
    );
    fs::write(desk.path("heron"), "").unwrap();
    fs::write(desk.path("heron.png"), b"\x89PNG\r\n\x1a\nHeron").unwrap();
    let program = desk.path("heron").to_string_lossy().into_owned();
    let data_dir = desk.path("heron-data").to_string_lossy().into_owned();

    let added = desk.out(&[
        "browser",
        "add",
        "--program",
        &program,
        "--data-dir",
        &data_dir,
    ]);
    let icon = desk.path("heron.png").to_string_lossy().into_owned();
    desk.out(&["browser", "edit", "added.1", "--icon", &icon]);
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

    let refused = desk.run(&["browser", "remove", "firefox"]);

    assert!(
        matches!(&refused, Err(Refusal::FoundBrowser { reference }) if reference == "firefox"),
        "{refused:?}"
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
