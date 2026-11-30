#![cfg(target_os = "macos")]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_packager::formats::pkg;
use browser_launcher_packager::macos::bundle;
use browser_launcher_packager::{Bundle, LauncherFiles, package};
use common::{copied, files_with_modes, folders_with_modes, launcher_root, one_ending, output};

const APP: &str = "Browser Launcher.app";

const APP_FILES: [&str; 10] = [
    "-rw-r--r-- Contents/Info.plist",
    "-rwxr-xr-x Contents/MacOS/blauncher",
    "-rwxr-xr-x Contents/MacOS/browser-launcher",
    "-rw-r--r-- Contents/PkgInfo",
    "-rw-r--r-- Contents/Resources/CHROMIUM-LICENSE-BSD.txt",
    "-rw-r--r-- Contents/Resources/FONT-LICENSE-OFL.txt",
    "-rw-r--r-- Contents/Resources/LICENSE",
    "-rw-r--r-- Contents/Resources/MOZILLA-LICENSE-MPL.txt",
    "-rw-r--r-- Contents/Resources/browser-launcher.icns",
    "-rw-r--r-- Contents/_CodeSignature/CodeResources",
];

const APP_FOLDERS: [&str; 5] = [
    "drwxr-xr-x ./",
    "drwxr-xr-x Contents/",
    "drwxr-xr-x Contents/MacOS/",
    "drwxr-xr-x Contents/Resources/",
    "drwxr-xr-x Contents/_CodeSignature/",
];

const PAYLOAD: [&str; 15] = [
    "Browser Launcher.app",
    "Browser Launcher.app/Contents",
    "Browser Launcher.app/Contents/Info.plist",
    "Browser Launcher.app/Contents/MacOS",
    "Browser Launcher.app/Contents/MacOS/blauncher",
    "Browser Launcher.app/Contents/MacOS/browser-launcher",
    "Browser Launcher.app/Contents/PkgInfo",
    "Browser Launcher.app/Contents/Resources",
    "Browser Launcher.app/Contents/Resources/CHROMIUM-LICENSE-BSD.txt",
    "Browser Launcher.app/Contents/Resources/FONT-LICENSE-OFL.txt",
    "Browser Launcher.app/Contents/Resources/LICENSE",
    "Browser Launcher.app/Contents/Resources/MOZILLA-LICENSE-MPL.txt",
    "Browser Launcher.app/Contents/Resources/browser-launcher.icns",
    "Browser Launcher.app/Contents/_CodeSignature",
    "Browser Launcher.app/Contents/_CodeSignature/CodeResources",
];

fn fixture(dir: &Path, target_triple: String) -> LauncherFiles {
    let root = launcher_root(dir);
    let program = dir.join("bin").join("stand-in");
    copied(Path::new("/usr/bin/true"), &program);
    let cli_program = dir.join("bin").join("cli-stand-in");
    copied(Path::new("/usr/bin/false"), &cli_program);
    LauncherFiles {
        program,
        cli_program,
        target_triple,
        root,
    }
}

fn macos_fixture(dir: &Path) -> LauncherFiles {
    fixture(dir, format!("{}-apple-darwin", std::env::consts::ARCH))
}

const fn bundle_options() -> bundle::Options {
    bundle::Options {
        minimum_system_version: None,
        sign_identity: None,
    }
}

fn holds_the_signed_app(app: &Path) {
    assert_eq!(
        files_with_modes(app),
        APP_FILES.iter().map(|line| (*line).to_owned()).collect()
    );
    assert_eq!(
        folders_with_modes(app),
        APP_FOLDERS.iter().map(|line| (*line).to_owned()).collect()
    );
    output(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app),
    );
}

struct Attached(PathBuf);

impl Attached {
    fn new(image: &Path, mount_point: PathBuf) -> Self {
        std::fs::create_dir_all(&mount_point).unwrap();
        output(
            Command::new("hdiutil")
                .args(["attach", "-readonly", "-nobrowse", "-noautoopen"])
                .arg("-mountpoint")
                .arg(&mount_point)
                .arg(image),
        );
        Self(mount_point)
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        let _ = Command::new("hdiutil")
            .args(["detach", "-force"])
            .arg(&self.0)
            .output();
    }
}

#[test]
#[ignore = "builds the app with iconutil, otool and codesign and reads it back with ditto; CI's macOS job runs the ignored packager tests"]
fn the_zipped_app_unpacked_by_ditto_holds_the_signed_app_with_its_programs_licences_and_icon() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = macos_fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::AppZip(bundle_options()),
        &dir.path().join("out"),
    )
    .unwrap();
    let zipped = one_ending(&made, ".app.zip");
    let unpacked = dir.path().join("unpacked");

    output(
        Command::new("ditto")
            .args(["-x", "-k"])
            .arg(&zipped)
            .arg(&unpacked),
    );

    assert_eq!(
        std::fs::read_dir(&unpacked)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        [APP]
    );
    holds_the_signed_app(&unpacked.join(APP));
}

#[test]
#[ignore = "builds a disk image with hdiutil and attaches it read-only to list it; CI's macOS job runs the ignored packager tests"]
fn the_disk_image_verifies_and_holds_the_signed_app_beside_a_link_to_applications() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = macos_fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::Dmg(bundle_options()),
        &dir.path().join("out"),
    )
    .unwrap();
    let image = one_ending(&made, ".dmg");

    output(Command::new("hdiutil").arg("verify").arg(&image));
    let attached = Attached::new(&image, dir.path().join("mounted"));

    let mut shown: Vec<String> = std::fs::read_dir(&attached.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    shown.sort();
    assert_eq!(shown, ["Applications", APP]);
    assert_eq!(
        std::fs::read_link(attached.0.join("Applications")).unwrap(),
        Path::new("/Applications")
    );
    holds_the_signed_app(&attached.0.join(APP));
}

#[test]
#[ignore = "builds an installer package with pkgbuild and lists it with pkgutil; CI's macOS job runs the ignored packager tests"]
fn the_installer_package_payload_listed_by_pkgutil_is_the_app_alone() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = macos_fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::Pkg(pkg::Options {
            bundle: bundle_options(),
            installer_sign_identity: None,
        }),
        &dir.path().join("out"),
    )
    .unwrap();
    let installer = one_ending(&made, ".pkg");

    let listing = output(
        Command::new("pkgutil")
            .arg("--payload-files")
            .arg(&installer),
    );

    assert_eq!(
        listing
            .lines()
            .filter(|line| *line != ".")
            .map(|line| line.strip_prefix("./").unwrap_or(line))
            .collect::<BTreeSet<_>>(),
        PAYLOAD.into_iter().collect::<BTreeSet<_>>()
    );
}

#[test]
#[ignore = "reads the archive back with ditto; CI's macOS job runs the ignored packager tests"]
fn the_windows_archive_unpacked_by_ditto_holds_the_two_programs_as_given() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path(), "x86_64-pc-windows-msvc".to_owned());
    let made = package(&launcher, &Bundle::Archive, &dir.path().join("out")).unwrap();
    let archive = one_ending(&made, "_windows_x64.zip");
    let unpacked = dir.path().join("unpacked");

    output(
        Command::new("ditto")
            .args(["-x", "-k"])
            .arg(&archive)
            .arg(&unpacked),
    );

    assert_eq!(
        files_with_modes(&unpacked)
            .into_iter()
            .map(|line| line.split_once(' ').unwrap().1.to_owned())
            .collect::<Vec<_>>(),
        ["blauncher.exe", "browser-launcher.exe"]
    );
    assert_eq!(
        std::fs::read(unpacked.join("browser-launcher.exe")).unwrap(),
        std::fs::read("/usr/bin/true").unwrap()
    );
    assert_eq!(
        std::fs::read(unpacked.join("blauncher.exe")).unwrap(),
        std::fs::read("/usr/bin/false").unwrap()
    );
}
