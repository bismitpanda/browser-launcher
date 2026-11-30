#![cfg(target_os = "windows")]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_packager::formats::{msix, nsis};
use browser_launcher_packager::{Bundle, LauncherFiles, package};
use common::{copied, launcher_root, one_ending, output};

fn system_program(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32")
        .join(name)
}

fn fixture(dir: &Path) -> LauncherFiles {
    let root = launcher_root(dir);
    let program = dir.join("bin").join("stand-in.exe");
    copied(&system_program("whoami.exe"), &program);
    let cli_program = dir.join("bin").join("cli-stand-in.exe");
    copied(&system_program("hostname.exe"), &cli_program);
    LauncherFiles {
        program,
        cli_program,
        target_triple: format!("{}-pc-windows-msvc", std::env::consts::ARCH),
        root,
    }
}

fn files_under(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap();
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

fn programs_as_given(unpacked: &Path) {
    assert_eq!(
        std::fs::read(unpacked.join("browser-launcher.exe")).unwrap(),
        std::fs::read(system_program("whoami.exe")).unwrap()
    );
    assert_eq!(
        std::fs::read(unpacked.join("blauncher.exe")).unwrap(),
        std::fs::read(system_program("hostname.exe")).unwrap()
    );
}

#[test]
#[ignore = "needs makeappx from the Windows SDK on the PATH; CI's Windows job puts it there and runs the ignored packager tests"]
fn the_msix_unpacked_by_makeappx_holds_both_programs_the_notices_the_logos_the_manifest_and_the_block_map()
 {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::Msix(msix::Options {
            publisher: "CN=Kestrel Works, O=Kestrel Works, C=PT".parse().unwrap(),
            publisher_display_name: "Kestrel Works".to_owned(),
            identity_name: "KestrelWorks.Launcher".parse().unwrap(),
            sign_command: None,
        }),
        &dir.path().join("out"),
    )
    .unwrap();
    let msix = one_ending(&made, "_x64.msix");
    let unpacked = dir.path().join("unpacked");

    output(
        Command::new("makeappx")
            .args(["unpack", "/o", "/p"])
            .arg(&msix)
            .arg("/d")
            .arg(&unpacked),
    );

    assert_eq!(
        files_under(&unpacked),
        [
            "AppxBlockMap.xml",
            "AppxManifest.xml",
            "Assets/logo-256.png",
            "Assets/logo-48.png",
            "Assets/logo-64.png",
            "CHROMIUM-LICENSE-BSD.txt",
            "FONT-LICENSE-OFL.txt",
            "LICENSE",
            "MOZILLA-LICENSE-MPL.txt",
            "blauncher.exe",
            "browser-launcher.exe",
        ]
        .map(str::to_owned)
        .into()
    );
    programs_as_given(&unpacked);
}

#[test]
#[ignore = "needs NSIS's makensis and 7-Zip's 7z on the PATH; CI's Windows job provides them and runs the ignored packager tests"]
fn the_windows_installer_built_by_nsis_holds_the_programs_the_licences_the_icon_and_the_uninstaller_as_7z_lists_them()
 {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::Nsis(nsis::Options {
            url: "https://kestrel.example/launcher".parse().unwrap(),
            sign_command: None,
        }),
        &dir.path().join("out"),
    )
    .unwrap();
    let installer = one_ending(&made, "_x64-setup.exe");

    let listing = output(Command::new("7z").args(["l", "-slt"]).arg(&installer));

    let entries = listing.split_once("\n----------").unwrap().1;
    let held: BTreeSet<(String, String)> = entries
        .split("\nPath = ")
        .skip(1)
        .map(|entry| {
            let mut fields = entry.lines();
            let path = fields.next().unwrap().trim().to_owned();
            let size = fields
                .find_map(|line| line.strip_prefix("Size = "))
                .unwrap_or_default()
                .trim()
                .to_owned();
            (path, size)
        })
        .filter(|(path, _)| !path.starts_with("$PLUGINSDIR"))
        .collect();
    let size_of = |name: &str| {
        std::fs::metadata(system_program(name))
            .unwrap()
            .len()
            .to_string()
    };
    assert_eq!(
        held.iter()
            .map(|(path, _)| path.as_str())
            .collect::<Vec<_>>(),
        [
            "CHROMIUM-LICENSE-BSD.txt",
            "FONT-LICENSE-OFL.txt",
            "LICENSE",
            "MOZILLA-LICENSE-MPL.txt",
            "blauncher.exe",
            "browser-launcher.exe",
            "browser-launcher.ico",
            "uninstall.exe",
        ]
    );
    assert!(held.contains(&("browser-launcher.exe".to_owned(), size_of("whoami.exe"))));
    assert!(held.contains(&("blauncher.exe".to_owned(), size_of("hostname.exe"))));
}

#[test]
#[ignore = "reads the archive back with PowerShell's Expand-Archive; CI's Windows job runs the ignored packager tests"]
fn the_windows_archive_unpacked_by_expand_archive_holds_the_two_programs_as_given() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(&launcher, &Bundle::Archive, &dir.path().join("out")).unwrap();
    let archive = one_ending(&made, "_windows_x64.zip");
    let unpacked = dir.path().join("unpacked");

    output(Command::new("powershell").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}'",
            archive.display(),
            unpacked.display()
        ),
    ]));

    assert_eq!(
        files_under(&unpacked),
        ["blauncher.exe", "browser-launcher.exe"]
            .map(str::to_owned)
            .into()
    );
    programs_as_given(&unpacked);
}
