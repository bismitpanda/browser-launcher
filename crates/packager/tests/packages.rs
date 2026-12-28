#![cfg(target_os = "linux")]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_packager::formats::{deb, msix, nsis, pacman};
use browser_launcher_packager::launcher::{self, LauncherError};
use browser_launcher_packager::linux::desktop_entry::desktop_entry;
use browser_launcher_packager::linux::elf::ElfError;
use browser_launcher_packager::target::Os;
use browser_launcher_packager::tools::ToolError;
use browser_launcher_packager::{Bundle, Kind, LauncherFiles, PackagerError, package};
use common::{copied, files_with_modes, launcher_root, one_ending, output};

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

fn triple() -> String {
    format!("{}-unknown-linux-gnu", std::env::consts::ARCH)
}

fn fixture_with(dir: &Path, program_source: &str, cli_program_source: &str) -> LauncherFiles {
    let root = launcher_root(dir);
    let program = dir.join("bin").join("stand-in");
    copied(Path::new(program_source), &program);
    let cli_program = dir.join("bin").join("cli-stand-in");
    copied(Path::new(cli_program_source), &cli_program);
    LauncherFiles {
        program,
        cli_program,
        target_triple: triple(),
        root,
    }
}

fn fixture(dir: &Path) -> LauncherFiles {
    fixture_with(dir, "/usr/bin/true", "/usr/bin/false")
}

fn bundled_from_relative_paths(dir: &Path, format: &[&str]) -> Vec<PathBuf> {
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

fn packaged_from_relative_paths(dir: &Path, format: &[&str]) -> Vec<PathBuf> {
    fixture(dir);
    bundled_from_relative_paths(dir, format)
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
#[ignore = "needs rpm to read the package back; CI's Linux job installs it and runs the ignored packager tests"]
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
                "%{NAME} %{VERSION} %{RELEASE} %{ARCH} %{LICENSE}\n%{PACKAGER}\n%{URL}\n%{VENDOR}\n%{RPMFORMAT} %{PAYLOADCOMPRESSOR} %{PAYLOADFLAGS}",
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
             {}\n\
             4 zstd 19",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH,
            launcher::PUBLISHER
        )
    );
}

#[test]
#[ignore = "needs bsdtar and pacman to read the package back; CI's Linux job installs them and runs the ignored packager tests"]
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
    let database = dir.path().join("pacman-db");
    std::fs::create_dir_all(&database).unwrap();
    let owned = output(
        Command::new("pacman")
            .arg("--dbpath")
            .arg(&database)
            .arg("-Qlpq")
            .arg(&pacman),
    );
    assert!(
        owned.lines().any(|line| line == "/usr/bin/blauncher"),
        "{owned}"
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

#[test]
fn the_linux_archive_holds_the_two_programs_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let made = packaged_from_relative_paths(dir.path(), &["archive"]);
    let archive = one_ending(
        &made,
        "_linux_x86_64.tar.gz"
            .replace("x86_64", std::env::consts::ARCH)
            .as_str(),
    );

    let listing = output(Command::new("tar").arg("-tvzf").arg(&archive));
    let unpacked = dir.path().join("unpacked");
    std::fs::create_dir_all(&unpacked).unwrap();
    output(
        Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpacked),
    );

    assert_eq!(
        listing
            .lines()
            .map(|line| {
                let fields: Vec<&str> = line.split_whitespace().collect();
                format!("{} {} {}", fields[0], fields[1], fields[5])
            })
            .collect::<Vec<_>>(),
        [
            "-rwxr-xr-x root/root browser-launcher",
            "-rwxr-xr-x root/root blauncher"
        ]
    );
    assert_eq!(
        std::fs::read(unpacked.join("browser-launcher")).unwrap(),
        std::fs::read("/usr/bin/true").unwrap()
    );
    assert_eq!(
        std::fs::read(unpacked.join("blauncher")).unwrap(),
        std::fs::read("/usr/bin/false").unwrap()
    );
}

#[test]
fn the_windows_archive_holds_the_two_programs_named_as_windows_runs_them() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "x86_64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let made = package(&launcher, &Bundle::Archive, &dir.path().join("out")).unwrap();
    let archive = one_ending(&made, "_windows_x64.zip");

    let mut read = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
    let names: Vec<String> = (0..read.len())
        .map(|index| read.by_index(index).unwrap().name().unwrap().into_owned())
        .collect();
    assert_eq!(names, ["browser-launcher.exe", "blauncher.exe"]);
}

fn msix_options(sign_command: Option<String>) -> Bundle {
    Bundle::Msix(msix::Options {
        publisher: "CN=Kestrel Works, O=Kestrel Works, C=PT".parse().unwrap(),
        publisher_display_name: "Kestrel Works".to_owned(),
        identity_name: "KestrelWorks.Launcher".parse().unwrap(),
        sign_command,
    })
}

#[test]
fn the_msix_holds_both_programs_the_notices_and_the_logos_beside_its_own_three_files() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "aarch64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let made = package(&launcher, &msix_options(None), &dir.path().join("out")).unwrap();
    let package = one_ending(&made, "_arm64.msix");

    let mut read = zip::ZipArchive::new(std::fs::File::open(&package).unwrap()).unwrap();
    let names: Vec<String> = (0..read.len())
        .map(|index| read.by_index(index).unwrap().name().unwrap().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "browser-launcher.exe",
            "blauncher.exe",
            "LICENSE",
            "FONT-LICENSE-OFL.txt",
            "CHROMIUM-LICENSE-BSD.txt",
            "MOZILLA-LICENSE-MPL.txt",
            "Assets/logo-64.png",
            "Assets/logo-256.png",
            "Assets/logo-48.png",
            "AppxManifest.xml",
            "AppxBlockMap.xml",
            "[Content_Types].xml"
        ]
    );
    let mut manifest = String::new();
    std::io::Read::read_to_string(
        &mut read.by_name("AppxManifest.xml").unwrap(),
        &mut manifest,
    )
    .unwrap();
    assert!(
        manifest.contains(concat!(
            "<Identity Name=\"KestrelWorks.Launcher\" Version=\"",
            env!("CARGO_PKG_VERSION"),
            ".0\" Publisher=\"CN=Kestrel Works, O=Kestrel Works, C=PT\" ProcessorArchitecture=\"arm64\"/>"
        )),
        "{manifest}"
    );
}

#[test]
fn the_msix_is_handed_to_the_signing_command_once_written() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "x86_64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let signed = dir.path().join("signed.msix");
    let made = package(
        &launcher,
        &msix_options(Some(format!("cp '%1' '{}'", signed.display()))),
        &dir.path().join("out"),
    )
    .unwrap();

    assert_eq!(
        std::fs::read(&signed).unwrap(),
        std::fs::read(one_ending(&made, "_x64.msix")).unwrap()
    );
}

#[test]
fn a_linux_package_of_a_windows_program_is_refused_before_anything_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "x86_64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let out = dir.path().join("out");

    let refused = package(&launcher, &deb_options(), &out);

    assert!(
        matches!(
            refused,
            Err(PackagerError::WrongTarget {
                format: Kind::Deb,
                packages: Os::Linux,
                target: Os::Windows,
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(!out.exists());
}

fn ar_members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert_eq!(&bytes[..8], b"!<arch>\n");
    let mut members = Vec::new();
    let mut at = 8;
    while at < bytes.len() {
        let header = &bytes[at..at + 60];
        let name = String::from_utf8_lossy(&header[..16]).trim_end().to_owned();
        let size: usize = String::from_utf8_lossy(&header[48..58])
            .trim()
            .parse()
            .unwrap();
        members.push((name, bytes[at + 60..at + 60 + size].to_vec()));
        at += 60 + size + size % 2;
    }
    members
}

fn zstd_window(frame: &[u8]) -> u64 {
    assert_eq!(&frame[..4], b"\x28\xb5\x2f\xfd");
    assert_eq!(frame[4] & 0x20, 0, "a streamed frame names its window");
    let exponent = u32::from(frame[5] >> 3);
    let base = 1u64 << (10 + exponent);
    base + base / 8 * u64::from(frame[5] & 7)
}

fn tar_headers(archive: &[u8]) -> Vec<(String, String, String)> {
    let mut read = tar::Archive::new(archive);
    read.entries()
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let header = entry.header().as_bytes();
            (
                String::from_utf8_lossy(&header[..100])
                    .trim_end_matches('\0')
                    .to_owned(),
                String::from_utf8_lossy(&header[100..108])
                    .trim_end_matches('\0')
                    .to_owned(),
                String::from_utf8_lossy(&header[257..265]).into_owned(),
            )
        })
        .collect()
}

#[test]
fn the_deb_holds_gnu_tarballs_compressed_at_level_19_with_a_control_file_of_mode_0644() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(&launcher, &deb_options(), &dir.path().join("out")).unwrap();
    let members = ar_members(&std::fs::read(one_ending(&made, ".deb")).unwrap());

    assert_eq!(
        members
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["debian-binary", "control.tar.zst", "data.tar.zst"]
    );
    assert_eq!(members[0].1, b"2.0\n");
    assert_eq!(zstd_window(&members[2].1), 8 << 20);
    let control = zstd::decode_all(members[1].1.as_slice()).unwrap();
    let data = zstd::decode_all(members[2].1.as_slice()).unwrap();
    assert_eq!(
        tar_headers(&control),
        [
            (
                "./".to_owned(),
                "0000755".to_owned(),
                "ustar  \0".to_owned()
            ),
            (
                "./control".to_owned(),
                "0000644".to_owned(),
                "ustar  \0".to_owned()
            ),
        ]
    );
    assert!(
        tar_headers(&data)
            .iter()
            .all(|(name, _, magic)| name.starts_with("./") && magic == "ustar  \0")
    );
}

#[test]
fn the_pacman_package_opens_with_its_build_information_file_list_and_package_information() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = fixture(dir.path());
    let made = package(
        &launcher,
        &Bundle::Pacman(pacman::Options {
            packager: PACKAGER.parse().unwrap(),
            url: URL.parse().unwrap(),
            revision: std::num::NonZeroU32::new(3).unwrap(),
        }),
        &dir.path().join("out"),
    )
    .unwrap();
    let compressed = std::fs::read(one_ending(&made, ".pkg.tar.zst")).unwrap();

    assert_eq!(zstd_window(&compressed), 8 << 20);
    let archive = zstd::decode_all(compressed.as_slice()).unwrap();
    assert_eq!(
        tar_headers(&archive)[..4],
        [
            (
                ".BUILDINFO".to_owned(),
                "0000644".to_owned(),
                "ustar\u{0}00".to_owned()
            ),
            (
                ".MTREE".to_owned(),
                "0000644".to_owned(),
                "ustar\u{0}00".to_owned()
            ),
            (
                ".PKGINFO".to_owned(),
                "0000644".to_owned(),
                "ustar\u{0}00".to_owned()
            ),
            (
                "usr/".to_owned(),
                "0000755".to_owned(),
                "ustar\u{0}00".to_owned()
            ),
        ]
    );
    let mut read = tar::Archive::new(archive.as_slice());
    let mut mtree = read.entries().unwrap().nth(1).unwrap().unwrap();
    let mut text = String::new();
    std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&mut mtree), &mut text)
        .unwrap();
    assert!(
        text.starts_with("#mtree\n/set type=file uid=0 gid=0 mode=644\n./.BUILDINFO "),
        "{text}"
    );
    assert!(text.contains("\n./usr/bin/blauncher "), "{text}");
}

#[test]
fn a_linux_program_for_another_processor_is_refused_before_anything_is_built() {
    let dir = tempfile::tempdir().unwrap();
    let other = match std::env::consts::ARCH {
        "x86_64" => "aarch64",
        _ => "x86_64",
    };
    let launcher = LauncherFiles {
        target_triple: format!("{other}-unknown-linux-gnu"),
        ..fixture(dir.path())
    };
    let out = dir.path().join("out");

    let refused = package(&launcher, &deb_options(), &out);

    assert!(
        matches!(
            &refused,
            Err(PackagerError::Elf(ElfError::WrongMachine { path, found, .. }))
                if *path == launcher.program && found == std::env::consts::ARCH
        ),
        "{refused:?}"
    );
    assert!(!out.exists());
}

#[test]
fn a_failed_signing_leaves_no_package_where_a_finished_one_would_be() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "x86_64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let earlier = out.join(format!(
        "browser-launcher_{}_x64.msix",
        env!("CARGO_PKG_VERSION")
    ));
    std::fs::write(&earlier, "an earlier package").unwrap();

    let refused = package(
        &launcher,
        &msix_options(Some("echo no certificate >&2; exit 3".to_owned())),
        &out,
    );

    assert!(
        matches!(&refused, Err(PackagerError::Tool(ToolError::Failed { output, .. })) if output == "no certificate"),
        "{refused:?}"
    );
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
}

fn failed_run(dir: &Path, environment: &[(&str, &str)], format: &[&str]) -> std::process::Output {
    fixture(dir);
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    Command::new(env!("CARGO_BIN_EXE_browser-launcher-packager"))
        .current_dir(dir)
        .envs(environment.iter().copied())
        .args(["bundle", "--program", "bin/stand-in"])
        .args(["--cli-program", "bin/cli-stand-in", "--target-triple"])
        .arg(triple())
        .args(["--root", "root", "--out", "out"])
        .args(format)
        .output()
        .unwrap()
}

fn earlier(dir: &Path, name: &str) {
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join(name), "an earlier package").unwrap();
}

#[test]
fn a_build_failing_at_any_step_leaves_no_package_and_drops_an_earlier_one() {
    let version = env!("CARGO_PKG_VERSION");
    let arch = std::env::consts::ARCH;
    let cases: [(&[&str], String); 5] = [
        (
            &["deb", "--packager", PACKAGER],
            format!("browser-launcher_{version}_{}.deb", debian_arch()),
        ),
        (
            &["rpm", "--packager", PACKAGER],
            format!("browser-launcher-{version}-1.{arch}.rpm"),
        ),
        (
            &["pacman", "--packager", PACKAGER],
            format!("browser-launcher-{version}-1-{arch}.pkg.tar.zst"),
        ),
        (
            &["archive"],
            format!("browser-launcher_{version}_linux_{arch}.tar.gz"),
        ),
        (
            &[
                "appimage",
                "--appimagetool",
                "/bin/false",
                "--runtime",
                "/dev/null",
            ],
            format!("browser-launcher_{version}_{arch}.AppImage"),
        ),
    ];
    for (format, name) in cases {
        let dir = tempfile::tempdir().unwrap();
        earlier(dir.path(), &name);

        let ran = failed_run(dir.path(), &[("SOURCE_DATE_EPOCH", "yesterday")], format);

        assert!(!ran.status.success(), "{format:?}");
        assert_eq!(
            std::fs::read_dir(dir.path().join("out")).unwrap().count(),
            0,
            "{format:?}"
        );
    }
}

fn appimage_tools() -> [String; 2] {
    [
        std::env::var("APPIMAGETOOL").expect("APPIMAGETOOL names appimagetool"),
        std::env::var("APPIMAGE_RUNTIME").expect("APPIMAGE_RUNTIME names the runtime"),
    ]
}

fn bundled_appimage(dir: &Path) -> Vec<PathBuf> {
    let [appimagetool, runtime] = appimage_tools();
    bundled_from_relative_paths(
        dir,
        &[
            "appimage",
            "--appimagetool",
            &appimagetool,
            "--runtime",
            &runtime,
        ],
    )
}

fn extracted_appimage(dir: &Path, made: &[PathBuf]) -> PathBuf {
    let image = one_ending(made, &format!("_{}.AppImage", std::env::consts::ARCH));
    let unpacked = dir.join("unpacked");
    std::fs::create_dir_all(&unpacked).unwrap();
    output(
        Command::new(&image)
            .arg("--appimage-extract")
            .current_dir(&unpacked),
    );
    unpacked.join("squashfs-root")
}

#[test]
#[ignore = "needs patchelf and the appimagetool and runtime named by APPIMAGETOOL and APPIMAGE_RUNTIME; CI's Linux job provides them and runs the ignored packager tests"]
fn the_appimage_unpacked_by_its_own_runtime_holds_the_linux_tree_beside_its_entry_icon_and_app_run()
{
    let dir = tempfile::tempdir().unwrap();
    fixture_with(dir.path(), "/bin/dash", "/usr/bin/patchelf");
    let made = bundled_appimage(dir.path());
    let root = extracted_appimage(dir.path(), &made);

    let mut expected = expected_files();
    expected.extend(
        [
            "-rwxr-xr-x AppRun",
            "-rw-r--r-- browser-launcher.desktop",
            "-rw-r--r-- browser-launcher.png",
            "l .DirIcon -> browser-launcher.png",
        ]
        .map(str::to_owned),
    );
    assert_eq!(files_with_modes(&root), expected);
    assert_eq!(
        std::fs::read(root.join("browser-launcher.desktop")).unwrap(),
        std::fs::read(root.join("usr/share/applications/browser-launcher.desktop")).unwrap()
    );
}

#[test]
#[ignore = "needs unzip to read the archive back; CI's Linux job installs it and runs the ignored packager tests"]
fn the_windows_archive_unpacked_by_unzip_holds_the_two_programs_as_given() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = LauncherFiles {
        target_triple: "x86_64-pc-windows-msvc".to_owned(),
        ..fixture(dir.path())
    };
    let made = package(&launcher, &Bundle::Archive, &dir.path().join("out")).unwrap();
    let archive = one_ending(&made, "_windows_x64.zip");
    let unpacked = dir.path().join("unpacked");

    output(
        Command::new("unzip")
            .arg("-q")
            .arg(&archive)
            .arg("-d")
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
