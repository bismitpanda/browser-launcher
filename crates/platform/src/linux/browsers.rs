use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::{env, fs};

use browser_launcher_core::identity::APP_ID;
use browser_launcher_core::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Match, Registration, installations,
};
use browser_launcher_core::table::{BrowserEntry, LinuxBase, browser_for_desktop_id, browsers};

use super::LinuxDirectories;
use super::desktop_entry::http_handler;
use super::icon::desktop_icon;

const DESKTOP_SUFFIX: &str = ".desktop";
const DEFAULT_DATA_DIRS: [&str; 2] = ["/usr/local/share", "/usr/share"];
const APPLICATIONS: &str = "applications";
const FLATPAK_EXPORTS: &str = "flatpak/exports/share";
const SYSTEM_FLATPAK_EXPORTS: &str = "/var/lib/flatpak/exports/share";
const SNAP_EXPORTS: &str = "/var/lib/snapd/desktop";
const ANY_EXECUTE_BIT: u32 = 0o111;

#[derive(Debug)]
pub struct LinuxBrowsers {
    directories: LinuxDirectories,
    share_dirs: Vec<PathBuf>,
    path: Option<OsString>,
}

impl LinuxBrowsers {
    pub(crate) fn read() -> Self {
        let directories = LinuxDirectories::read();
        let share_dirs = share_dirs(
            directories.data_home().as_deref(),
            env::var_os("XDG_DATA_DIRS").as_deref(),
        );
        Self {
            directories,
            share_dirs,
            path: env::var_os("PATH"),
        }
    }

    fn desktop_files(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        let mut files = Vec::new();
        for dir in self.share_dirs.iter().map(|dir| dir.join(APPLICATIONS)) {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut names: Vec<String> = entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect();
            names.sort();
            for name in names {
                let file = dir.join(&name);
                if seen.insert(name) {
                    files.push(file);
                }
            }
        }
        files
    }

    fn registration(&self, file: &Path) -> Option<Registration> {
        let file_name = file.file_name()?.to_str()?;
        let desktop_id = file_name
            .strip_suffix(DESKTOP_SUFFIX)
            .filter(|desktop_id| *desktop_id != APP_ID)?;
        let handler = http_handler(&fs::read_to_string(file).ok()?)?;
        let command = Command {
            program: self.resolve(&handler.program)?,
            leading_arguments: handler.leading_arguments,
        };
        let matched = browser_for_desktop_id(file_name).map_or_else(
            || Match::Unlisted {
                candidate_data_dirs: self.candidate_data_dirs(desktop_id),
            },
            |(entry, held)| Match::Entry {
                entry,
                through: Identifier::DesktopId(held),
            },
        );
        Some(Registration {
            name: handler.name,
            command,
            matched,
            icon: handler
                .icon
                .and_then(|icon| desktop_icon(&icon, &self.share_dirs)),
        })
    }

    fn on_path(&self, entry: &'static BrowserEntry) -> Option<Registration> {
        let (name, program) = entry
            .linux
            .native
            .executables
            .iter()
            .find_map(|name| Some((*name, self.resolve(name)?)))?;
        Some(Registration {
            name: entry.name.to_owned(),
            command: Command {
                program,
                leading_arguments: Vec::new(),
            },
            matched: Match::Entry {
                entry,
                through: Identifier::ExecutableName(name),
            },
            icon: None,
        })
    }

    fn resolve(&self, program: &str) -> Option<PathBuf> {
        if program.contains('/') {
            return Some(PathBuf::from(program));
        }
        env::split_paths(self.path.as_ref()?)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(program))
            .find(|candidate| is_executable_file(candidate))
    }

    fn candidate_data_dirs(&self, desktop_id: &str) -> Vec<PathBuf> {
        let config = self
            .directories
            .base(LinuxBase::XdgConfigHome)
            .map(|config_home| config_home.join(desktop_id));
        let dotted = self
            .directories
            .base(LinuxBase::Home)
            .map(|home| home.join(format!(".{desktop_id}")));
        config.into_iter().chain(dotted).collect()
    }
}

impl InstalledBrowsers for LinuxBrowsers {
    fn list(&self) -> Vec<Installation> {
        installations(self.registrations())
    }

    fn registrations(&self) -> Vec<Registration> {
        let registered: Vec<Registration> = self
            .desktop_files()
            .into_iter()
            .filter_map(|file| self.registration(&file))
            .collect();
        let on_path: Vec<Registration> = browsers()
            .iter()
            .filter(|entry| {
                !registered
                    .iter()
                    .any(|registration| registers(registration, entry))
            })
            .filter_map(|entry| self.on_path(entry))
            .collect();
        registered
            .into_iter()
            .chain(on_path)
            .filter(|registration| registration.command.program_is_an_absolute_file())
            .collect()
    }
}

fn registers(registration: &Registration, entry: &BrowserEntry) -> bool {
    registration.command.program_is_an_absolute_file()
        && matches!(
            registration.matched,
            Match::Entry { entry: found, through: Identifier::DesktopId(desktop_id) }
                if found.id == entry.id && entry.linux.native.desktop_ids.contains(&desktop_id)
        )
}

fn share_dirs(data_home: Option<&Path>, xdg_data_dirs: Option<&OsStr>) -> Vec<PathBuf> {
    let mut data_dirs: Vec<PathBuf> = xdg_data_dirs
        .into_iter()
        .flat_map(env::split_paths)
        .filter(|dir| dir.is_absolute())
        .collect();
    if data_dirs.is_empty() {
        data_dirs = DEFAULT_DATA_DIRS.iter().map(PathBuf::from).collect();
    }
    data_home
        .into_iter()
        .map(Path::to_path_buf)
        .chain(data_dirs)
        .chain(data_home.map(|dir| dir.join(FLATPAK_EXPORTS)))
        .chain([SYSTEM_FLATPAK_EXPORTS, SNAP_EXPORTS].map(PathBuf::from))
        .collect()
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| {
        metadata.is_file() && metadata.permissions().mode() & ANY_EXECUTE_BIT != 0
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::ffi::OsStr;
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use browser_launcher_core::icon::{Icon, IconKind};
    use browser_launcher_core::installed::{
        Command, Identifier, Installation, InstalledBrowsers, Listing,
    };
    use browser_launcher_core::table::{Family, browsers};
    use tempfile::TempDir;

    use super::{LinuxBrowsers, share_dirs};
    use crate::fixture::{chromium_dir, file, firefox_dir};
    use crate::linux::LinuxDirectories;

    fn on(root: &Path, share_dirs: &[&str], path_dirs: &[&str]) -> LinuxBrowsers {
        LinuxBrowsers {
            directories: LinuxDirectories {
                home: Some(root.join("home").into()),
                xdg_config_home: None,
                xdg_data_home: None,
            },
            share_dirs: share_dirs.iter().map(|dir| root.join(dir)).collect(),
            path: Some(env::join_paths(path_dirs.iter().map(|dir| root.join(dir))).unwrap()),
        }
    }

    fn with_mode(path: &Path, mode: u32) -> PathBuf {
        file(path, "");
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
        path.to_path_buf()
    }

    fn program(path: &Path) -> PathBuf {
        with_mode(path, 0o755)
    }

    fn http_entry(name: &str, exec: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nMimeType=text/html;x-scheme-handler/http;\n"
        )
    }

    fn with_entry(root: &Path, desktop_file: &str, contents: &str) {
        let (share_dir, name) = desktop_file.split_once('/').unwrap();
        file(
            &root.join(share_dir).join("applications").join(name),
            contents,
        );
    }

    fn installation(name: &str, program: PathBuf, listing: Listing) -> Installation {
        Installation {
            name: name.to_owned(),
            command: Command {
                program,
                leading_arguments: Vec::new(),
            },
            listing,
            icon: None,
        }
    }

    fn listings(found: Vec<Installation>) -> Vec<Listing> {
        found
            .into_iter()
            .map(|installation| installation.listing)
            .collect()
    }

    #[test]
    fn an_http_entry_whose_desktop_id_the_table_holds_is_that_browser() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield Stable", &format!("{} %U", executable.display())),
        );

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield Stable",
                executable,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn an_entry_naming_an_icon_is_listed_with_the_icon_found_in_the_share_folders() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "share/vivaldi-stable.desktop",
            &format!(
                "{}Icon=wrenfield\n",
                http_entry("Wrenfield", &executable.display().to_string())
            ),
        );
        file(
            &root
                .path()
                .join("share/icons/hicolor/scalable/apps/wrenfield.svg"),
            "<svg id=\"wrenfield\"/>",
        );

        let found = on(root.path(), &["share"], &[]).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.icon)
                .collect::<Vec<_>>(),
            [Some(Icon {
                kind: IconKind::Svg,
                bytes: b"<svg id=\"wrenfield\"/>".as_slice().into(),
            })]
        );
    }

    #[test]
    fn an_entry_not_handling_http_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &format!(
                "[Desktop Entry]\nName=Wrenfield\nExec={} %U\nMimeType=text/html;\n",
                executable.display()
            ),
        );

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_file_without_the_desktop_suffix_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop.orig",
            &http_entry("Wrenfield", &executable.display().to_string()),
        );

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_hidden_http_entry_in_an_earlier_applications_dir_hides_a_later_one_with_the_same_desktop_id()
     {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "first/vivaldi-stable.desktop",
            &format!(
                "{}Hidden=true\n",
                http_entry("Wrenfield", &executable.display().to_string())
            ),
        );
        with_entry(
            root.path(),
            "second/vivaldi-stable.desktop",
            &http_entry("Wrenfield", &executable.display().to_string()),
        );

        let found = on(root.path(), &["first", "second"], &[]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_missing_applications_dir_is_passed_over() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        with_entry(
            root.path(),
            "second/vivaldi-stable.desktop",
            &http_entry("Wrenfield", &executable.display().to_string()),
        );

        let found = on(root.path(), &["first", "second"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield",
                executable,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn an_entry_whose_exec_leaves_the_quote_around_an_existing_program_open_is_skipped_and_the_others_are_listed()
     {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        let bracken = program(&root.path().join("opt/bracken/bracken"));
        with_entry(
            root.path(),
            "applications/brave-browser.desktop",
            &http_entry("Bracken", &format!("\"{}", bracken.display())),
        );
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", &executable.display().to_string()),
        );

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield",
                executable,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn an_entry_that_is_not_text_is_skipped_and_the_others_are_listed() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wrenfield/wrenfield"));
        fs::create_dir_all(root.path().join("applications/applications")).unwrap();
        fs::write(
            root.path()
                .join("applications/applications/brave-browser.desktop"),
            [0xff, 0xfe, 0x5b],
        )
        .unwrap();
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", &executable.display().to_string()),
        );

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            listings(found),
            vec![Listing::Known {
                id: "vivaldi",
                through: Identifier::DesktopId("vivaldi-stable.desktop")
            }]
        );
    }

    #[test]
    fn a_program_without_a_slash_resolves_to_the_first_path_dir_holding_it() {
        let root = TempDir::new().unwrap();
        let first = program(&root.path().join("bin-a/wrenfield"));
        program(&root.path().join("bin-b/wrenfield"));
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", "wrenfield %U"),
        );

        let found = on(root.path(), &["applications"], &["bin-a", "bin-b"]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield",
                first,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn a_relative_path_dir_ahead_of_an_absolute_one_is_passed_over() {
        let root = TempDir::new().unwrap();
        program(&root.path().join("bin-a/wrenfield"));
        let absolute = program(&root.path().join("bin-b/wrenfield"));
        let to_root = env::current_dir()
            .unwrap()
            .components()
            .map(|_| "..")
            .collect::<PathBuf>();
        let relative = to_root.join(root.path().join("bin-a").strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("wrenfield").is_file());
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", "wrenfield %U"),
        );
        let browsers = LinuxBrowsers {
            path: Some(env::join_paths([relative, root.path().join("bin-b")]).unwrap()),
            ..on(root.path(), &["applications"], &[])
        };

        let found = browsers.list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield",
                absolute,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn a_flatpak_entry_starts_flatpak_with_its_arguments_and_without_file_forwarding_markers() {
        let root = TempDir::new().unwrap();
        let flatpak = program(&root.path().join("usr/bin/flatpak"));
        with_entry(
            root.path(),
            "flatpak/org.mozilla.firefox.desktop",
            &http_entry(
                "Wolfsbane",
                &format!(
                    "{} run --branch=stable --command=firefox --file-forwarding \
                     org.mozilla.firefox @@u %u @@",
                    flatpak.display()
                ),
            ),
        );

        let found = on(root.path(), &["flatpak"], &[]).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Wolfsbane".to_owned(),
                command: Command {
                    program: flatpak,
                    leading_arguments: [
                        "run",
                        "--branch=stable",
                        "--command=firefox",
                        "--file-forwarding",
                        "org.mozilla.firefox",
                    ]
                    .map(str::to_owned)
                    .to_vec(),
                },
                listing: Listing::Known {
                    id: "firefox",
                    through: Identifier::DesktopId("org.mozilla.firefox.desktop")
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn a_native_and_a_flatpak_install_of_one_browser_are_both_listed() {
        let root = TempDir::new().unwrap();
        let native = program(&root.path().join("opt/wolfsbane/wolfsbane"));
        let flatpak = program(&root.path().join("usr/bin/flatpak"));
        with_entry(
            root.path(),
            "applications/firefox.desktop",
            &http_entry("Wolfsbane", &format!("{} %u", native.display())),
        );
        with_entry(
            root.path(),
            "flatpak/org.mozilla.firefox.desktop",
            &http_entry(
                "Wolfsbane",
                &format!("{} run org.mozilla.firefox @@u %u @@", flatpak.display()),
            ),
        );

        let found = on(root.path(), &["applications", "flatpak"], &[]).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| (installation.command.program, installation.listing))
                .collect::<Vec<_>>(),
            vec![
                (
                    native,
                    Listing::Known {
                        id: "firefox",
                        through: Identifier::DesktopId("firefox.desktop"),
                    }
                ),
                (
                    flatpak,
                    Listing::Known {
                        id: "firefox",
                        through: Identifier::DesktopId("org.mozilla.firefox.desktop"),
                    }
                ),
            ]
        );
    }

    #[test]
    fn a_snap_entry_starting_env_resolves_env_along_path_and_keeps_the_rest_as_arguments() {
        let root = TempDir::new().unwrap();
        let env_program = program(&root.path().join("bin/env"));
        with_entry(
            root.path(),
            "snap/firefox_firefox.desktop",
            &http_entry(
                "Wolfsbane",
                "env BAMF_DESKTOP_FILE_HINT=/srv/snap/firefox_firefox.desktop /srv/snap/bin/firefox %u",
            ),
        );

        let found = on(root.path(), &["snap"], &["bin"]).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Wolfsbane".to_owned(),
                command: Command {
                    program: env_program,
                    leading_arguments: [
                        "BAMF_DESKTOP_FILE_HINT=/srv/snap/firefox_firefox.desktop",
                        "/srv/snap/bin/firefox",
                    ]
                    .map(str::to_owned)
                    .to_vec(),
                },
                listing: Listing::Known {
                    id: "firefox",
                    through: Identifier::DesktopId("firefox_firefox.desktop")
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn every_table_entry_is_matched_through_each_desktop_id_it_holds() {
        for entry in browsers() {
            for desktop_id in entry.linux.desktop_ids() {
                let root = TempDir::new().unwrap();
                let executable = program(&root.path().join("opt/kestrel/kestrel"));
                with_entry(
                    root.path(),
                    &format!("applications/{desktop_id}"),
                    &http_entry("Kestrel", &executable.display().to_string()),
                );

                let found = on(root.path(), &["applications"], &[]).list();

                assert_eq!(
                    listings(found),
                    vec![Listing::Known {
                        id: entry.id,
                        through: Identifier::DesktopId(desktop_id)
                    }],
                    "{desktop_id}"
                );
            }
        }
    }

    #[test]
    fn a_path_dir_file_without_execute_permission_is_passed_over() {
        let root = TempDir::new().unwrap();
        with_mode(&root.path().join("bin-a/wrenfield"), 0o644);
        let runnable = program(&root.path().join("bin-b/wrenfield"));
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", "wrenfield %U"),
        );

        let found = on(root.path(), &["applications"], &["bin-a", "bin-b"]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wrenfield",
                runnable,
                Listing::Known {
                    id: "vivaldi",
                    through: Identifier::DesktopId("vivaldi-stable.desktop")
                }
            )]
        );
    }

    #[test]
    fn a_program_found_in_no_path_dir_leaves_its_entry_out() {
        let root = TempDir::new().unwrap();
        fs::create_dir_all(root.path().join("bin")).unwrap();
        with_entry(
            root.path(),
            "applications/vivaldi-stable.desktop",
            &http_entry("Wrenfield", "wrenfield %U"),
        );

        let found = on(root.path(), &["applications"], &["bin"]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn an_unlisted_entry_with_a_chromium_folder_named_after_it_in_the_config_home_is_of_that_family()
     {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/thornbury/thornbury"));
        with_entry(
            root.path(),
            "applications/thornbury.desktop",
            &http_entry("Thornbury", &executable.display().to_string()),
        );
        let data_dir = root.path().join("home/.config/thornbury");
        chromium_dir(&data_dir);

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Thornbury",
                executable,
                Listing::Unlisted {
                    family: Family::Chromium,
                    data_dir,
                }
            )]
        );
    }

    #[test]
    fn an_unlisted_entry_with_a_firefox_folder_named_after_it_with_a_dot_in_home_is_of_that_family()
    {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/thornbury/thornbury"));
        with_entry(
            root.path(),
            "applications/thornbury.desktop",
            &http_entry("Thornbury", &executable.display().to_string()),
        );
        let data_dir = root.path().join("home/.thornbury");
        firefox_dir(&data_dir);

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Thornbury",
                executable,
                Listing::Unlisted {
                    family: Family::Firefox,
                    data_dir,
                }
            )]
        );
    }

    #[test]
    fn an_unlisted_entry_takes_its_config_home_folder_before_its_dotted_home_folder() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/thornbury/thornbury"));
        with_entry(
            root.path(),
            "applications/thornbury.desktop",
            &http_entry("Thornbury", &executable.display().to_string()),
        );
        let config_dir = root.path().join("home/.config/thornbury");
        chromium_dir(&config_dir);
        firefox_dir(&root.path().join("home/.thornbury"));

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.listing)
                .collect::<Vec<_>>(),
            vec![Listing::Unlisted {
                family: Family::Chromium,
                data_dir: config_dir,
            }]
        );
    }

    #[test]
    fn the_launchers_own_entry_is_left_out_and_the_other_browsers_are_listed() {
        let root = TempDir::new().unwrap();
        let launcher = program(&root.path().join("usr/bin/browser-launcher"));
        let executable = program(&root.path().join("opt/thornbury/thornbury"));
        with_entry(
            root.path(),
            "applications/browser-launcher.desktop",
            &http_entry("Browser Launcher", &format!("{} %u", launcher.display())),
        );
        with_entry(
            root.path(),
            "applications/thornbury.desktop",
            &http_entry("Thornbury", &executable.display().to_string()),
        );
        chromium_dir(&root.path().join("home/.config/browser-launcher"));
        let data_dir = root.path().join("home/.config/thornbury");
        chromium_dir(&data_dir);

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(
            found,
            vec![installation(
                "Thornbury",
                executable,
                Listing::Unlisted {
                    family: Family::Chromium,
                    data_dir,
                }
            )]
        );
    }

    #[test]
    fn an_unlisted_entry_with_no_folder_of_either_shape_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/thornbury/thornbury"));
        with_entry(
            root.path(),
            "applications/thornbury.desktop",
            &http_entry("Thornbury", &executable.display().to_string()),
        );
        fs::create_dir_all(root.path().join("home/.config/thornbury")).unwrap();

        let found = on(root.path(), &["applications"], &[]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_table_executable_on_path_without_a_desktop_entry_is_that_browser() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("bin/librewolf"));

        let found = on(root.path(), &["applications"], &["bin"]).list();

        assert_eq!(
            found,
            vec![installation(
                "LibreWolf",
                executable,
                Listing::Known {
                    id: "librewolf",
                    through: Identifier::ExecutableName("librewolf")
                }
            )]
        );
    }

    #[test]
    fn a_table_executable_on_path_is_listed_when_its_desktop_entry_names_a_missing_program() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("bin/librewolf"));
        with_entry(
            root.path(),
            "applications/librewolf.desktop",
            &http_entry(
                "Wolfsbane",
                &root.path().join("opt/gone/librewolf").display().to_string(),
            ),
        );

        let found = on(root.path(), &["applications"], &["bin"]).list();

        assert_eq!(
            found,
            vec![installation(
                "LibreWolf",
                executable,
                Listing::Known {
                    id: "librewolf",
                    through: Identifier::ExecutableName("librewolf")
                }
            )]
        );
    }

    #[test]
    fn a_table_executable_on_path_is_listed_beside_a_registered_flatpak_of_the_same_browser() {
        let root = TempDir::new().unwrap();
        let flatpak = program(&root.path().join("usr/bin/flatpak"));
        let native = program(&root.path().join("bin/firefox"));
        with_entry(
            root.path(),
            "flatpak/org.mozilla.firefox.desktop",
            &http_entry(
                "Wolfsbane",
                &format!("{} run org.mozilla.firefox @@u %u @@", flatpak.display()),
            ),
        );

        let found = on(root.path(), &["flatpak"], &["bin"]).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| (installation.command.program, installation.listing))
                .collect::<Vec<_>>(),
            vec![
                (
                    flatpak,
                    Listing::Known {
                        id: "firefox",
                        through: Identifier::DesktopId("org.mozilla.firefox.desktop"),
                    }
                ),
                (
                    native,
                    Listing::Known {
                        id: "firefox",
                        through: Identifier::ExecutableName("firefox"),
                    }
                ),
            ]
        );
    }

    #[test]
    fn a_table_executable_on_path_is_not_listed_again_when_its_desktop_entry_was_found() {
        let root = TempDir::new().unwrap();
        let executable = program(&root.path().join("opt/wolfsbane/wolfsbane"));
        program(&root.path().join("bin/librewolf"));
        with_entry(
            root.path(),
            "applications/librewolf.desktop",
            &http_entry("Wolfsbane", &executable.display().to_string()),
        );

        let found = on(root.path(), &["applications"], &["bin"]).list();

        assert_eq!(
            found,
            vec![installation(
                "Wolfsbane",
                executable,
                Listing::Known {
                    id: "librewolf",
                    through: Identifier::DesktopId("librewolf.desktop")
                }
            )]
        );
    }

    #[test]
    fn the_share_dirs_are_the_data_home_then_each_data_dir_then_flatpak_and_snap() {
        let dirs = share_dirs(
            Some(Path::new("/home/wren/.local/share")),
            Some(OsStr::new("/srv/alder:/srv/birch")),
        );

        assert_eq!(
            dirs,
            [
                "/home/wren/.local/share",
                "/srv/alder",
                "/srv/birch",
                "/home/wren/.local/share/flatpak/exports/share",
                "/var/lib/flatpak/exports/share",
                "/var/lib/snapd/desktop",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn an_unset_xdg_data_dirs_reads_usr_local_share_and_usr_share() {
        let dirs = share_dirs(Some(Path::new("/home/wren/.local/share")), None);

        assert_eq!(
            dirs[1..3],
            ["/usr/local/share", "/usr/share"].map(PathBuf::from)
        );
    }

    #[test]
    fn an_empty_xdg_data_dirs_reads_usr_local_share_and_usr_share() {
        let dirs = share_dirs(
            Some(Path::new("/home/wren/.local/share")),
            Some(OsStr::new("")),
        );

        assert_eq!(
            dirs[1..3],
            ["/usr/local/share", "/usr/share"].map(PathBuf::from)
        );
    }

    #[test]
    fn a_relative_entry_in_xdg_data_dirs_is_passed_over() {
        let dirs = share_dirs(
            Some(Path::new("/home/wren/.local/share")),
            Some(OsStr::new("share:/srv/birch")),
        );

        assert_eq!(
            dirs,
            [
                "/home/wren/.local/share",
                "/srv/birch",
                "/home/wren/.local/share/flatpak/exports/share",
                "/var/lib/flatpak/exports/share",
                "/var/lib/snapd/desktop",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn an_unknown_data_home_leaves_out_its_own_and_its_flatpak_share_dirs() {
        let dirs = share_dirs(None, Some(OsStr::new("/srv/birch")));

        assert_eq!(
            dirs,
            [
                "/srv/birch",
                "/var/lib/flatpak/exports/share",
                "/var/lib/snapd/desktop",
            ]
            .map(PathBuf::from)
        );
    }
}
