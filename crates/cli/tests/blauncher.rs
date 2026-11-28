#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};
use std::{fs, thread};

use tempfile::TempDir;

const LOCAL_STATE: &str = r#"{"profile":{"info_cache":{"Default":{"name":"Ledger"},"Profile 6":{"name":"Brackenfold","user_name":"wren.halloway@kestrel.example"}}}}"#;

struct Home(TempDir);

fn home() -> Home {
    let root = tempfile::tempdir().unwrap();
    let home = Home(root);
    let chrome = home.path("home/.config/google-chrome");
    fs::create_dir_all(&chrome).unwrap();
    fs::write(chrome.join("Local State"), LOCAL_STATE).unwrap();
    let stand_in = home.path("bin/kestrel-standin");
    fs::create_dir_all(stand_in.parent().unwrap()).unwrap();
    fs::write(
        &stand_in,
        format!(
            "#!/bin/sh\nline=''\nfor a in \"$@\"; do line=\"$line[$a]\"; done\nprintf '%s\\n' \"$line\" >'{log}'\n",
            log = home.path("launches.log").display()
        ),
    )
    .unwrap();
    fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).unwrap();
    let applications = home.path("share/applications");
    fs::create_dir_all(&applications).unwrap();
    fs::write(
        applications.join("google-chrome.desktop"),
        format!(
            "[Desktop Entry]\nType=Application\nName=Kestrel Chrome\nExec={} %U\n\
             MimeType=x-scheme-handler/http;x-scheme-handler/https;\n",
            stand_in.display()
        ),
    )
    .unwrap();
    home
}

impl Home {
    fn path(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }

    fn blauncher(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_blauncher"))
            .env_clear()
            .env("HOME", self.path("home"))
            .env("XDG_CONFIG_HOME", self.path("home/.config"))
            .env("XDG_DATA_HOME", self.path("home/.local/share"))
            .env("XDG_DATA_DIRS", self.path("share"))
            .env("PATH", self.path("bin"))
            .env("LANG", "C.UTF-8")
            .args(arguments)
            .output()
            .unwrap()
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn ended(output: &Output) -> (Option<i32>, String, String) {
    (
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    )
}

fn launched(log: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(line) = fs::read_to_string(log)
            .ok()
            .and_then(|text| text.strip_suffix('\n').map(str::to_owned))
        {
            return line;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("the stand-in browser never started");
}

#[test]
fn a_list_is_printed_on_standard_output_with_status_zero() {
    let home = home();

    assert_eq!(
        ended(&home.blauncher(&["profile", "list"])),
        (
            Some(0),
            "Profile           Name         Folder  Pinned  Account\n\
             chrome/Profile 6  Brackenfold          no      wren.halloway@kestrel.example\n\
             chrome/Default    Ledger               no\n"
                .to_owned(),
            String::new()
        )
    );
}

#[test]
fn a_refusal_is_printed_on_standard_error_with_status_one() {
    let home = home();

    assert_eq!(
        ended(&home.blauncher(&["profile", "open", "Gullhaven"])),
        (
            Some(1),
            String::new(),
            "No profile matches “Gullhaven”\n".to_owned()
        )
    );
}

#[test]
fn a_command_line_that_is_not_understood_ends_with_status_two() {
    let home = home();

    assert_eq!(
        home.blauncher(&["profile", "edit", "Ledger"]).status.code(),
        Some(2)
    );
}

#[test]
fn opening_a_profile_starts_its_browser_with_the_profile_and_the_link() {
    let home = home();

    let output = home.blauncher(&[
        "profile",
        "open",
        "chrome/default",
        "--url",
        "https://ledger.kestrel.example/a b",
    ]);

    assert_eq!(
        (ended(&output), launched(&home.path("launches.log"))),
        (
            (Some(0), String::new(), String::new()),
            "[--profile-directory=Default][https://ledger.kestrel.example/a%20b]".to_owned()
        )
    );
}

#[test]
fn the_launchers_folder_is_made_private_in_the_home_it_is_given() {
    let home = home();

    let output = home.blauncher(&["folder", "add", "--name", "Kiln"]);

    let launcher_dir = home.path("home/.local/share/browser-launcher");
    assert_eq!(
        (
            output.status.code(),
            fs::metadata(&launcher_dir).unwrap().permissions().mode() & 0o777,
            launcher_dir.join("launcher.redb").is_file(),
            text(&home.blauncher(&["folder", "list"]).stdout)
        ),
        (
            Some(0),
            0o700,
            true,
            "Folder  Icon    Profiles\nKiln    folder  0\n".to_owned()
        )
    );
}
