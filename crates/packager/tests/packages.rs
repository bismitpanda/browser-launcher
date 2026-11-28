#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_packager::formats::{deb, nsis};
use browser_launcher_packager::launcher::{ICON_SIZES, LauncherError};
use browser_launcher_packager::linux::desktop_entry::desktop_entry;
use browser_launcher_packager::target::Os;
use browser_launcher_packager::{Bundle, Kind, LauncherFiles, PackagerError, package};

const FILES: [&str; 16] = [
    "-rwxr-xr-x usr/bin/blauncher",
    "-rwxr-xr-x usr/bin/browser-launcher",
    "-rw-r--r-- usr/share/applications/browser-launcher.desktop",
    "-rw-r--r-- usr/share/icons/hicolor/16x16/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/24x24/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/32x32/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/48x48/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/64x64/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/128x128/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/256x256/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/512x512/apps/browser-launcher.png",
    "-rw-r--r-- usr/share/icons/hicolor/scalable/apps/browser-launcher.svg",
    "-rw-r--r-- usr/share/licenses/browser-launcher/CHROMIUM-LICENSE-BSD.txt",
    "-rw-r--r-- usr/share/licenses/browser-launcher/FONT-LICENSE-OFL.txt",
    "-rw-r--r-- usr/share/licenses/browser-launcher/LICENSE",
    "-rw-r--r-- usr/share/licenses/browser-launcher/MOZILLA-LICENSE-MPL.txt",
];

const PACKAGER: &str = "Wren Halloway <wren@kestrel.example>";
const URL: &str = "https://kestrel.example/launcher";
const RPM_URL: &str = "https://kestrel.example/launcher?q=%7Bnil%7D";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn triple() -> String {
    format!("{}-unknown-linux-gnu", std::env::consts::ARCH)
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

fn fixture(dir: &Path) -> LauncherFiles {
    let root = dir.join("root");
    copied(&repo().join("LICENSE"), &root.join("LICENSE"));
    for licence in [
        "brand/fonts/noto-sans/OFL.txt",
        "brand/avatars/chromium/LICENSE",
        "brand/avatars/firefox/LICENSE",
    ] {
        copied(&repo().join(licence), &root.join(licence));
    }
    copied(&repo().join("brand/logo.svg"), &root.join("brand/logo.svg"));
    for size in ICON_SIZES {
        let name = format!("brand/icons/{size}.png");
        copied(&repo().join(&name), &root.join(&name));
    }
    let windows_icon = "brand/icons/browser-launcher.ico";
    copied(&repo().join(windows_icon), &root.join(windows_icon));
    let program = dir.join("bin").join("stand-in");
    copied(Path::new("/usr/bin/true"), &program);
    let cli_program = dir.join("bin").join("cli-stand-in");
    copied(Path::new("/usr/bin/false"), &cli_program);
    LauncherFiles {
        program,
        cli_program,
        target_triple: triple(),
        root,
    }
}

fn packaged_from_relative_paths(dir: &Path, format: &[&str]) -> Vec<PathBuf> {
    fixture(dir);
    let printed = output(
        Command::new(env!("CARGO_BIN_EXE_browser-launcher-packager"))
            .current_dir(dir)
            .args(["bundle", "--program", "bin/stand-in"])
            .args(["--cli-program", "bin/cli-stand-in", "--target-triple"])
            .arg(triple())
            .args(["--root", "root", "--out", "out"])
            .args(format),
    );
    printed.lines().map(PathBuf::from).collect()
}

fn deb_options() -> Bundle {
    Bundle::Deb(deb::Options {
        packager: PACKAGER.parse().unwrap(),
        url: URL.parse().unwrap(),
    })
}

fn expected_files() -> BTreeSet<String> {
    FILES.iter().map(|line| (*line).to_owned()).collect()
}

fn output(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn one_ending(paths: &[PathBuf], suffix: &str) -> PathBuf {
    paths
        .iter()
        .find(|path| path.to_string_lossy().ends_with(suffix))
        .unwrap_or_else(|| panic!("no {suffix} in {paths:?}"))
        .clone()
}

fn files_of(listing: &str, mode: usize, path: usize) -> BTreeSet<String> {
    listing
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|fields| fields[mode].starts_with('-'))
        .map(|fields| {
            format!(
                "{} {}",
                fields[mode],
                fields[path]
                    .trim_start_matches("./")
                    .trim_start_matches('/')
            )
        })
        .filter(|line| !line.split(' ').nth(1).unwrap().starts_with('.'))
        .collect()
}

fn stand_in_glibc() -> String {
    let newest = output(
        Command::new("sh")
            .arg("-c")
            .arg("objdump -T /usr/bin/true | grep -o 'GLIBC_[0-9][0-9.]*' | sort -V | tail -n 1"),
    );
    newest.trim().trim_start_matches("GLIBC_").to_owned()
}

fn debian_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => panic!("no package is built for {other}"),
    }
}

#[test]
fn the_deb_built_from_relative_paths_installs_the_program_the_entry_the_icons_and_the_licence() {
    let dir = tempfile::tempdir().unwrap();
    let made = packaged_from_relative_paths(dir.path(), &["deb", "--packager", PACKAGER]);
    let deb = one_ending(&made, ".deb");

    let listing = output(Command::new("dpkg-deb").arg("-c").arg(&deb));

    assert_eq!(files_of(&listing, 0, 5), expected_files());
    assert!(
        listing
            .lines()
            .all(|line| line.split_whitespace().nth(1) == Some("root/root")),
        "{listing}"
    );
    assert!(
        listing
            .lines()
            .filter(|line| line.starts_with('d'))
            .all(|line| line.starts_with("drwxr-xr-x ")),
        "{listing}"
    );
}

#[test]
fn the_deb_control_fields_name_the_package_and_each_library_package() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(&launcher, &deb_options(), &dir.path().join("out")).unwrap();
    let deb = one_ending(&made, ".deb");

    let fields = output(Command::new("dpkg-deb").arg("-f").arg(&deb).args([
        "Package",
        "Version",
        "Architecture",
        "Maintainer",
        "Depends",
        "Section",
        "Priority",
        "Homepage",
    ]));

    assert_eq!(
        fields,
        format!(
            "Package: browser-launcher\n\
             Version: {}\n\
             Architecture: {}\n\
             Maintainer: Wren Halloway <wren@kestrel.example>\n\
             Depends: libc6 (>= {}), libegl1, libgcc-s1, libvulkan1, libwayland-client0, libwayland-egl1, \
             libxcb1, libxkbcommon-x11-0, libxkbcommon0\n\
             Section: web\n\
             Priority: optional\n\
             Homepage: https://kestrel.example/launcher\n",
            env!("CARGO_PKG_VERSION"),
            debian_arch(),
            stand_in_glibc()
        )
    );
}

#[test]
fn the_deb_installs_the_desktop_entry_and_both_programs_as_given() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(&launcher, &deb_options(), &dir.path().join("out")).unwrap();
    let deb = one_ending(&made, ".deb");
    let unpacked = dir.path().join("unpacked");

    output(Command::new("dpkg-deb").arg("-x").arg(&deb).arg(&unpacked));

    assert_eq!(
        std::fs::read_to_string(unpacked.join("usr/share/applications/browser-launcher.desktop"))
            .unwrap(),
        desktop_entry()
    );
    assert_eq!(
        std::fs::read(unpacked.join("usr/bin/browser-launcher")).unwrap(),
        std::fs::read("/usr/bin/true").unwrap()
    );
    assert_eq!(
        std::fs::read(unpacked.join("usr/bin/blauncher")).unwrap(),
        std::fs::read("/usr/bin/false").unwrap()
    );
}

#[test]
#[ignore = "needs rpmbuild; CI's Linux job installs it and runs the ignored packager tests"]
fn the_rpm_built_from_relative_paths_installs_the_same_files_and_requires_each_library() {
    let dir = tempfile::tempdir().unwrap();
    let made = packaged_from_relative_paths(
        dir.path(),
        &[
            "rpm",
            "--packager",
            PACKAGER,
            "--url",
            RPM_URL,
            "--revision",
            "3",
        ],
    );
    let rpm = one_ending(&made, &format!("-3.{}.rpm", std::env::consts::ARCH));

    let listing = output(
        Command::new("rpm")
            .args([
                "-qp",
                "--queryformat",
                "[%{FILEMODES:perms} %{FILEUSERNAME} %{FILENAMES}\n]",
            ])
            .arg(&rpm),
    );
    let requires = output(Command::new("rpm").args(["-qp", "--requires"]).arg(&rpm));
    let header = output(
        Command::new("rpm")
            .args([
                "-qp",
                "--queryformat",
                "%{NAME} %{VERSION} %{RELEASE} %{ARCH} %{LICENSE}\n%{PACKAGER}\n%{URL}\n%{VENDOR}",
            ])
            .arg(&rpm),
    );

    assert_eq!(files_of(&listing, 0, 2), expected_files());
    assert!(
        listing.contains("drwxr-xr-x root /usr/share/licenses/browser-launcher\n"),
        "{listing}"
    );
    assert_eq!(
        requires
            .lines()
            .filter(|line| !line.starts_with("rpmlib("))
            .collect::<Vec<_>>(),
        [
            "libEGL.so.1()(64bit)",
            "libc.so.6()(64bit)",
            &format!("libc.so.6(GLIBC_{})(64bit)", stand_in_glibc()),
            "libgcc_s.so.1()(64bit)",
            "libm.so.6()(64bit)",
            "libvulkan.so.1()(64bit)",
            "libwayland-client.so.0()(64bit)",
            "libwayland-egl.so.1()(64bit)",
            "libxcb.so.1()(64bit)",
            "libxkbcommon-x11.so.0()(64bit)",
            "libxkbcommon.so.0()(64bit)",
        ]
    );
    assert_eq!(
        header,
        format!(
            "browser-launcher {} 3 {} GPL-3.0-or-later AND OFL-1.1 AND BSD-3-Clause AND MPL-2.0\n\
             Wren Halloway <wren@kestrel.example>\n\
             https://kestrel.example/launcher?q=%7Bnil%7D\n\
             Bismit Panda",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        )
    );
}

#[test]
#[ignore = "needs makepkg, fakeroot and bsdtar; CI's Linux job installs them and runs the ignored packager tests"]
fn the_pacman_package_built_from_relative_paths_installs_the_same_files_and_its_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let made = packaged_from_relative_paths(
        dir.path(),
        &[
            "pacman",
            "--packager",
            PACKAGER,
            "--url",
            URL,
            "--revision",
            "3",
        ],
    );
    let pacman = one_ending(&made, &format!("-3-{}.pkg.tar.zst", std::env::consts::ARCH));

    let listing = output(Command::new("bsdtar").arg("-tvf").arg(&pacman));
    let info = output(
        Command::new("bsdtar")
            .arg("-xOf")
            .arg(&pacman)
            .arg(".PKGINFO"),
    );

    assert_eq!(files_of(&listing, 0, 8), expected_files());
    assert_eq!(
        info.lines()
            .filter_map(|line| line.strip_prefix("depend = "))
            .collect::<Vec<_>>(),
        [
            &format!("glibc>={}", stand_in_glibc()),
            "libgcc",
            "libglvnd",
            "libxcb",
            "libxkbcommon",
            "libxkbcommon-x11",
            "vulkan-icd-loader",
            "wayland",
        ]
    );
    assert_eq!(
        info.lines()
            .filter_map(|line| line.strip_prefix("license = "))
            .collect::<Vec<_>>(),
        ["GPL-3.0-or-later", "OFL-1.1", "BSD-3-Clause", "MPL-2.0"]
    );
    assert_eq!(
        ["pkgver", "url", "packager"].map(|field| info
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{field} = ")))
            .unwrap_or_else(|| panic!("no {field} in {info}"))),
        [
            format!("{}-3", env!("CARGO_PKG_VERSION")).as_str(),
            "https://kestrel.example/launcher",
            "Wren Halloway <wren@kestrel.example>"
        ]
    );
}

#[test]
fn a_format_for_another_system_is_refused_before_anything_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let out = dir.path().join("out");

    let refused = package(
        &launcher,
        &Bundle::Nsis(nsis::Options {
            url: URL.parse().unwrap(),
            sign_command: None,
        }),
        &out,
    );

    assert!(
        matches!(
            refused,
            Err(PackagerError::WrongPlatform {
                format: Kind::Nsis,
                builds_on: Os::Windows,
                here: Os::Linux
            })
        ),
        "{refused:?}"
    );
    assert_eq!(
        refused.unwrap_err().to_string(),
        "nsis is built on windows, not linux"
    );
    assert!(!out.exists());
}

#[test]
fn a_missing_program_is_named_before_anything_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        program: dir.path().join("bin").join("gone"),
        ..fixture(dir.path())
    };
    let out = dir.path().join("out");

    let refused = package(&launcher, &deb_options(), &out);

    assert!(
        matches!(&refused, Err(PackagerError::Launcher(LauncherError::Missing(path))) if *path == launcher.program),
        "{refused:?}"
    );
    assert!(!out.exists());
}

#[test]
fn a_missing_command_line_program_is_named_before_anything_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        cli_program: dir.path().join("bin").join("gone"),
        ..fixture(dir.path())
    };
    let out = dir.path().join("out");

    let refused = package(&launcher, &deb_options(), &out);

    assert!(
        matches!(&refused, Err(PackagerError::Launcher(LauncherError::Missing(path))) if *path == launcher.cli_program),
        "{refused:?}"
    );
    assert!(!out.exists());
}
