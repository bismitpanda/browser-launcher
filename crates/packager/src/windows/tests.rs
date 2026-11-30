use std::collections::BTreeMap;
use std::path::Path;

use super::defines::defines;
use super::*;
use crate::formats::nsis::Options;
use crate::launcher::{LICENSE_FILE, LauncherFiles, WINDOWS_ICON};

const NSIS_MACROS: [&str; 6] = ["GetSize", "If", "ElseIf", "AndIf", "OrIf", "EndIf"];
const NSIS_WINDOW_MESSAGES: [&str; 2] = ["HWND_BROADCAST", "WM_SETTINGCHANGE"];

fn target() -> Target {
    Target::parse("x86_64-pc-windows-msvc").unwrap()
}

fn options(sign_command: Option<&str>) -> Options {
    Options {
        url: "https://kestrel.example/launcher".parse().unwrap(),
        sign_command: sign_command.map(str::to_owned),
    }
}

fn defined(options: &Options) -> BTreeMap<String, String> {
    defines(
        &target(),
        Path::new(r"C:\work\stage"),
        Path::new(r"C:\repo\LICENSE"),
        Path::new(r"C:\out\setup.exe"),
        options,
    )
    .into_iter()
    .collect()
}

fn all_defines() -> BTreeMap<String, String> {
    let mut known = defined(&options(Some(r#"signer sign "%1""#)));
    for line in NSIS_SCRIPT.lines() {
        let Some(rest) = line.strip_prefix("!define ") else {
            continue;
        };
        let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
        known.insert(name.to_owned(), value.trim_matches('"').to_owned());
    }
    known
}

fn expanded(text: &str) -> String {
    let known = all_defines();
    let mut text = text.to_owned();
    loop {
        let before = text.clone();
        for (name, value) in &known {
            text = text.replace(&format!("${{{name}}}"), value);
        }
        if text == before {
            return text;
        }
    }
}

fn section(name: &str) -> String {
    let start = format!("Section \"{name}\"\n");
    let body = NSIS_SCRIPT.split(&start).nth(1).unwrap();
    expanded(body.split("SectionEnd").next().unwrap())
}

fn quoted(line: &str) -> Vec<String> {
    line.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn written_values() -> Vec<(String, String)> {
    let script = expanded(NSIS_SCRIPT);
    script
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("WriteRegStr HKCU ") || line.starts_with("WriteRegDWORD HKCU ")
        })
        .map(|line| {
            let names = quoted(line);
            (names[0].clone(), names[1].clone())
        })
        .collect()
}

#[test]
fn the_browser_registration_writes_the_class_the_client_its_capabilities_and_the_application() {
    assert_eq!(
        section("-Browser registration"),
        r#"  WriteRegStr HKCU "Software\Classes\BrowserLauncherURL" "" "Browser Launcher link"
  WriteRegStr HKCU "Software\Classes\BrowserLauncherURL\DefaultIcon" "" "$INSTDIR\browser-launcher.ico,0"
  WriteRegStr HKCU "Software\Classes\BrowserLauncherURL\shell\open\command" "" '"$INSTDIR\browser-launcher.exe" "%1"'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher" "" "Browser Launcher"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\DefaultIcon" "" "$INSTDIR\browser-launcher.ico,0"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\shell\open\command" "" '"$INSTDIR\browser-launcher.exe"'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities" "ApplicationName" "Browser Launcher"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities" "ApplicationDescription" "Choose the browser profile a link opens in"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities\StartMenu" "StartMenuInternet" "BrowserLauncher"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities\URLAssociations" "http" "BrowserLauncherURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities\URLAssociations" "https" "BrowserLauncherURL"
  WriteRegStr HKCU "Software\RegisteredApplications" "Browser Launcher" "Software\Clients\StartMenuInternet\BrowserLauncher\Capabilities"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1003, p 0, p 0)'
"#
    );
}

#[test]
fn the_uninstall_entry_links_to_the_project_url() {
    assert!(section("-Install").contains(
        r#"  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Browser Launcher" "URLInfoAbout" "https://kestrel.example/launcher"
"#
    ));
}

#[test]
fn a_dollar_in_the_url_reaches_the_uninstall_entry_as_itself() {
    let defined = defined(&Options {
        url: "https://kestrel.example/$INSTDIR".parse().unwrap(),
        sign_command: None,
    });
    assert_eq!(
        defined.get("URL").map(String::as_str),
        Some("https://kestrel.example/$$INSTDIR")
    );
}

#[test]
fn the_installer_and_its_uninstaller_are_signed_by_the_command_given() {
    assert!(NSIS_SCRIPT.contains(
        "!ifdef SIGN\n  !finalize '${SIGN}' = 0\n  !uninstfinalize '${SIGN}' = 0\n!endif\n"
    ));
    assert_eq!(
        defined(&options(Some(r#"signer sign "%1""#)))
            .get("SIGN")
            .map(String::as_str),
        Some(r#"signer sign "%1""#)
    );
}

#[test]
fn a_signing_command_that_exits_with_anything_but_zero_fails_the_build() {
    let finalizing: Vec<&str> = NSIS_SCRIPT
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("!finalize") || line.starts_with("!uninstfinalize"))
        .collect();
    assert_eq!(
        finalizing,
        ["!finalize '${SIGN}' = 0", "!uninstfinalize '${SIGN}' = 0"]
    );
}

#[test]
fn nothing_is_signed_when_no_signing_command_is_given() {
    assert!(!defined(&options(None)).contains_key("SIGN"));
}

#[test]
fn every_registry_value_the_installer_writes_the_uninstaller_removes() {
    let uninstall = section("Uninstall");
    let deleted_keys: Vec<String> = uninstall
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("DeleteRegKey HKCU "))
        .map(|line| quoted(line)[0].clone())
        .collect();
    let deleted_values: Vec<(String, String)> = uninstall
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("DeleteRegValue HKCU "))
        .map(|line| {
            let names = quoted(line);
            (names[0].clone(), names[1].clone())
        })
        .collect();
    for (key, value) in written_values() {
        let removed = deleted_values.contains(&(key.clone(), value.clone()))
            || deleted_keys
                .iter()
                .any(|deleted| key == *deleted || key.starts_with(&format!("{deleted}\\")));
        assert!(removed, "the uninstaller leaves {key} {value:?} behind");
    }
}

#[test]
fn the_uninstaller_leaves_the_registered_applications_key_itself_in_place() {
    let uninstall = section("Uninstall");
    assert!(!uninstall.contains(r#"DeleteRegKey HKCU "Software\RegisteredApplications""#));
}

#[test]
fn the_uninstaller_removes_every_file_the_installer_places() {
    let uninstall = section("Uninstall");
    for name in [
        program_name(&target()).as_str(),
        "blauncher.exe",
        LICENSE_FILE,
        "FONT-LICENSE-OFL.txt",
        "CHROMIUM-LICENSE-BSD.txt",
        "MOZILLA-LICENSE-MPL.txt",
        WINDOWS_ICON,
        "uninstall.exe",
    ] {
        assert!(
            uninstall.contains(&format!("Delete \"$INSTDIR\\{name}\"")),
            "the uninstaller leaves {name} behind"
        );
    }
}

#[test]
fn every_name_the_script_uses_is_defined_by_the_script_the_packager_or_nsis() {
    let known = all_defines();
    for used in NSIS_SCRIPT.split("${").skip(1) {
        let name = used.split('}').next().unwrap();
        assert!(
            known.contains_key(name)
                || NSIS_MACROS.contains(&name)
                || NSIS_WINDOW_MESSAGES.contains(&name),
            "{name} is never defined"
        );
    }
}

fn read_u16(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> usize {
    usize::try_from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
}

#[test]
fn the_committed_icon_file_holds_each_rendered_png_whole_at_each_windows_size() {
    let launcher = LauncherFiles {
        program: Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
        cli_program: Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
        target_triple: String::new(),
        root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    };
    let file = std::fs::read(launcher.windows_icon()).unwrap();
    assert_eq!(&file[..4], &[0, 0, 1, 0]);
    let count = read_u16(&file, 4);
    let mut end = 6 + 16 * count;
    let mut sizes = Vec::new();
    for index in 0..count {
        let entry = 6 + 16 * index;
        let size = if file[entry] == 0 {
            256
        } else {
            u32::from(file[entry])
        };
        assert_eq!(file[entry + 1], file[entry], "{size}");
        assert_eq!(&file[entry + 2..entry + 8], &[0, 0, 1, 0, 32, 0], "{size}");
        let length = read_u32(&file, entry + 8);
        let offset = read_u32(&file, entry + 12);
        assert_eq!(offset, end, "{size}");
        assert_eq!(
            &file[offset..offset + length],
            std::fs::read(launcher.icon(size)).unwrap().as_slice(),
            "{size}"
        );
        end = offset + length;
        sizes.push(size);
    }
    assert_eq!(end, file.len());
    assert_eq!(sizes, [16, 24, 32, 48, 64, 128, 256]);
}

fn function(name: &str) -> String {
    let start = format!("Function {name}\n");
    let body = NSIS_SCRIPT.split(&start).nth(1).unwrap();
    expanded(body.split("FunctionEnd").next().unwrap())
}

#[test]
fn the_command_line_program_is_installed_beside_the_launcher() {
    let defined = defined(&options(None));
    assert_eq!(
        (
            defined.get("CLI_PROGRAM").map(String::as_str),
            defined.get("CLI_NAME").map(String::as_str)
        ),
        (Some("blauncher.exe"), Some("blauncher"))
    );
}

#[test]
fn adding_the_command_line_to_path_is_an_item_ticked_by_default_on_a_page_of_its_own() {
    let pages: Vec<&str> = NSIS_SCRIPT
        .lines()
        .filter_map(|line| line.strip_prefix("!insertmacro MUI_PAGE_"))
        .collect();
    let items: Vec<String> = expanded(NSIS_SCRIPT)
        .lines()
        .filter_map(|line| line.strip_prefix("Section \""))
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect();

    assert_eq!(
        (pages, items, section("Add ${CLI_NAME} to PATH")),
        (
            vec![
                "WELCOME",
                "LICENSE \"${LICENSE_FILE}\"",
                "DIRECTORY",
                "COMPONENTS",
                "INSTFILES",
                "FINISH"
            ],
            vec![
                "-Install".to_owned(),
                "-Browser registration".to_owned(),
                "Add blauncher to PATH".to_owned(),
                "Uninstall".to_owned()
            ],
            "  Call AddToPath\n".to_owned()
        )
    );
}

#[test]
fn the_path_is_read_and_written_through_the_system_plug_in_and_never_through_nsis_strings() {
    let script = expanded(NSIS_SCRIPT);
    let through_strings = script.lines().map(str::trim).filter(|line| {
        line.contains("Environment")
            && ["ReadReg", "WriteReg", "DeleteReg", "EnVar"]
                .iter()
                .any(|instruction| line.starts_with(instruction))
    });

    assert_eq!(through_strings.count(), 0);
    for name in ["AddToPath", "un.RemoveFromPath"] {
        let body = function(name);
        assert!(
            body.contains("System::Call 'advapi32::RegQueryValueExW(p r1, w \"Path\"")
                && body.contains("System::Call 'advapi32::RegSetValueExW(p r1, w \"Path\""),
            "{name} does not edit the Path value through the System plug-in"
        );
    }
}

#[test]
fn only_the_per_user_path_is_edited() {
    for name in ["AddToPath", "un.RemoveFromPath"] {
        let body = function(name);
        assert!(body.contains("(p 0x80000001, w \"Environment\""), "{name}");
        assert!(!body.contains("0x80000002"), "{name}");
    }
}

#[test]
fn the_installer_records_the_folder_it_added_once_the_path_holds_it() {
    let body = function("AddToPath");
    let written = body.find("RegSetValueExW").unwrap();
    let recorded = body
        .find(r#"WriteRegStr HKCU "Software\Browser Launcher" "PathEntry" "$INSTDIR""#)
        .unwrap();
    let present = body
        .find(r#"StrStrIW(p r6, w ";$INSTDIR;") p .r0'"#)
        .unwrap();

    assert!(present < written && written < recorded, "{body}");
}

#[test]
fn the_uninstaller_takes_the_folder_out_of_path_only_when_the_installer_put_it_there() {
    let body = function("un.RemoveFromPath");
    let uninstall = section("Uninstall");

    assert!(body.starts_with(
        r#"  ReadRegStr $9 HKCU "Software\Browser Launcher" "PathEntry"
  ${If} $9 == ""
    Return
  ${EndIf}
"#
    ));
    assert!(
        uninstall.starts_with("  Call un.RemoveFromPath\n")
            && uninstall.contains(r#"DeleteRegKey HKCU "Software\Browser Launcher""#)
    );
}
