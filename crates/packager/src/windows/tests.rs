use std::collections::BTreeMap;

use super::*;

const NSIS_MACROS: [&str; 1] = ["GetSize"];

fn target() -> Target {
    Target::parse("x86_64-pc-windows-msvc").unwrap()
}

fn all_defines() -> BTreeMap<String, String> {
    let mut known: BTreeMap<String, String> = defines(
        &target(),
        Path::new(r"C:\work\stage"),
        Path::new(r"C:\repo\LICENSE"),
        Path::new(r"C:\out\setup.exe"),
    )
    .into_iter()
    .collect();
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
        section("Browser registration"),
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
        LICENSE_FILE,
        "FONT-LICENSE-OFL.txt",
        "CHROMIUM-LICENSE-BSD.txt",
        "MOZILLA-LICENSE-MPL.txt",
        ICON,
        "uninstall.exe",
    ] {
        assert!(
            uninstall.contains(&format!("Delete \"$INSTDIR\\{name}\"")),
            "the uninstaller leaves {name} behind"
        );
    }
}

#[test]
fn every_name_the_script_uses_is_defined_by_the_script_or_the_packager() {
    let known = all_defines();
    for used in NSIS_SCRIPT.split("${").skip(1) {
        let name = used.split('}').next().unwrap();
        assert!(
            known.contains_key(name) || NSIS_MACROS.contains(&name),
            "{name} is never defined"
        );
    }
}
