use std::path::{Path, PathBuf};

use browser_launcher_core::icon::Icon;
use browser_launcher_core::identity::WINDOWS_CLIENT;
use browser_launcher_core::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Match, Registration, installations,
};
use browser_launcher_core::table::{
    BrowserEntry, WindowsBase, browser_at, browser_for_windows_executable_name,
};
use windows_icons::{IconSize, get_icon_by_path_with_size};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

use super::WindowsDirectories;

const START_MENU_INTERNET: &str = r"SOFTWARE\Clients\StartMenuInternet";
const OPEN_COMMAND: &str = r"shell\open\command";
const DEFAULT_VALUE: &str = "";
const USER_DATA: &str = "User Data";
const COMMAND_LINE_SPACE: [char; 2] = [' ', '\t'];

#[derive(Debug)]
struct StartMenuClient {
    key: String,
    name: Option<String>,
    command: Option<String>,
}

#[derive(Debug)]
pub struct WindowsBrowsers {
    directories: WindowsDirectories,
    clients: Vec<StartMenuClient>,
    program_icon: fn(&Path) -> Option<Icon>,
}

impl WindowsBrowsers {
    pub(crate) fn read() -> Self {
        Self {
            directories: WindowsDirectories::read(),
            clients: [CURRENT_USER, LOCAL_MACHINE]
                .into_iter()
                .flat_map(start_menu_clients)
                .collect(),
            program_icon: shell_icon,
        }
    }

    fn registration(&self, client: &StartMenuClient) -> Option<Registration> {
        if client.key.eq_ignore_ascii_case(WINDOWS_CLIENT) {
            return None;
        }
        let name = client
            .name
            .as_deref()
            .filter(|name| !name.trim().is_empty())?;
        let executable = PathBuf::from(command_program(client.command.as_deref()?)?);
        let matched = self.entry_at(&executable).map_or_else(
            || Match::Unlisted {
                candidate_data_dirs: self.candidate_data_dirs(name),
            },
            |(entry, through)| Match::Entry { entry, through },
        );
        Some(Registration {
            name: name.to_owned(),
            icon: (self.program_icon)(&executable),
            command: Command {
                program: executable,
                leading_arguments: Vec::new(),
            },
            matched,
        })
    }

    fn entry_at(&self, executable: &Path) -> Option<(&'static BrowserEntry, Identifier)> {
        browser_at(
            executable,
            |entry| entry.windows.executables,
            |base| self.directories.base(base),
            |left, right| left.as_os_str().eq_ignore_ascii_case(right),
        )
        .map(|(entry, location)| (entry, Identifier::WindowsExecutable(location)))
        .or_else(|| {
            browser_for_windows_executable_name(executable.file_name()?.to_str()?)
                .map(|(entry, name)| (entry, Identifier::ExecutableName(name)))
        })
    }

    fn candidate_data_dirs(&self, name: &str) -> Vec<PathBuf> {
        [WindowsBase::LocalAppData, WindowsBase::RoamingAppData]
            .into_iter()
            .filter_map(|base| self.directories.base(base))
            .flat_map(|app_data| {
                let dir = app_data.join(name);
                [dir.join(USER_DATA), dir]
            })
            .collect()
    }
}

impl InstalledBrowsers for WindowsBrowsers {
    fn list(&self) -> Vec<Installation> {
        installations(self.registrations())
    }

    fn registrations(&self) -> Vec<Registration> {
        self.clients
            .iter()
            .filter_map(|client| self.registration(client))
            .filter(|registration| registration.command.program_is_an_absolute_file())
            .collect()
    }
}

fn start_menu_clients(root: &Key) -> Vec<StartMenuClient> {
    let Ok(clients) = root.open(START_MENU_INTERNET) else {
        return Vec::new();
    };
    let Ok(keys) = clients.keys() else {
        return Vec::new();
    };
    keys.filter_map(|key| Some((clients.open(&key).ok()?, key)))
        .map(|(client, key)| StartMenuClient {
            key,
            name: client.get_string(DEFAULT_VALUE).ok(),
            command: client
                .open(OPEN_COMMAND)
                .and_then(|command| command.get_string(DEFAULT_VALUE))
                .ok(),
        })
        .collect()
}

fn shell_icon(program: &Path) -> Option<Icon> {
    let image = get_icon_by_path_with_size(program, IconSize::ExtraLarge).ok()?;
    Icon::from_rgba(image.width(), image.height(), image.as_raw())
}

fn command_program(command: &str) -> Option<&str> {
    let command = command.trim_start_matches(COMMAND_LINE_SPACE);
    let program = match command.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?.0,
        None => command
            .split_once(COMMAND_LINE_SPACE)
            .map_or(command, |(program, _)| program),
    };
    (!program.is_empty()).then_some(program)
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::path::{Path, PathBuf};

    use browser_launcher_core::icon::{Icon, IconKind};
    use browser_launcher_core::installed::{
        Command, Identifier, Installation, InstalledBrowsers, Listing,
    };
    use browser_launcher_core::table::{Family, Location, WindowsBase, browsers};
    use tempfile::TempDir;

    use super::{StartMenuClient, WindowsBrowsers, command_program, shell_icon};
    use crate::fixture::{chromium_dir, file, firefox_dir};
    use crate::windows::WindowsDirectories;

    fn under(root: &Path, components: &[&str]) -> PathBuf {
        components
            .iter()
            .fold(root.to_path_buf(), |path, component| path.join(component))
    }

    fn program(root: &Path, components: &[&str]) -> PathBuf {
        let path = under(root, components);
        file(&path, "");
        path
    }

    const CHROME_IN_PROGRAM_FILES: Identifier = Identifier::WindowsExecutable(Location {
        base: WindowsBase::ProgramFiles,
        relative: &["Google", "Chrome", "Application", "chrome.exe"],
    });

    fn program_only(program: PathBuf) -> Command {
        Command {
            program,
            leading_arguments: Vec::new(),
        }
    }

    fn client(name: &str, executable: &Path) -> StartMenuClient {
        StartMenuClient {
            key: name.to_owned(),
            name: Some(name.to_owned()),
            command: Some(format!("\"{}\" -- \"%1\"", executable.display())),
        }
    }

    const KESTREL_PNG: &[u8] = b"\x89PNG\r\n\x1a\nkestrel";

    const fn no_icon(_: &Path) -> Option<Icon> {
        None
    }

    fn kestrel_icon(program: &Path) -> Option<Icon> {
        (program.file_name()? == "kestrel.exe").then(|| Icon {
            kind: IconKind::Png,
            bytes: KESTREL_PNG.into(),
        })
    }

    fn on(root: &Path, clients: Vec<StartMenuClient>) -> WindowsBrowsers {
        WindowsBrowsers {
            directories: WindowsDirectories {
                local_app_data: Some(root.join("Local")),
                roaming_app_data: Some(root.join("Roaming")),
                program_files: Some(root.join("Program Files")),
                program_files_x86: Some(root.join("Program Files (x86)")),
            },
            clients,
            program_icon: no_icon,
        }
    }

    fn listings(found: Vec<Installation>) -> Vec<Listing> {
        found
            .into_iter()
            .map(|installation| installation.listing)
            .collect()
    }

    #[test]
    fn the_system_explorer_program_gives_its_own_icon_as_png_data() {
        let explorer = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("explorer.exe");

        let icon = shell_icon(&explorer);

        assert!(
            icon.as_ref()
                .is_some_and(|icon| icon.kind == IconKind::Png
                    && icon.bytes.starts_with(b"\x89PNG\r\n\x1a\n")),
            "{icon:?}"
        );
    }

    #[test]
    fn a_client_is_listed_with_the_icon_of_its_program() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Kestrel", "kestrel.exe"]);
        chromium_dir(&under(root.path(), &["Local", "Kestrel", "User Data"]));
        let browsers = WindowsBrowsers {
            program_icon: kestrel_icon,
            ..on(root.path(), vec![client("Kestrel", &executable)])
        };

        let found = browsers.list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.icon)
                .collect::<Vec<_>>(),
            [Some(Icon {
                kind: IconKind::Png,
                bytes: KESTREL_PNG.into(),
            })]
        );
    }

    #[test]
    fn a_quoted_program_keeps_its_spaces_and_drops_the_arguments() {
        assert_eq!(
            command_program(r#""C:\Program Files\Wrenfield\wrenfield.exe" --single-argument "%1""#),
            Some(r"C:\Program Files\Wrenfield\wrenfield.exe")
        );
    }

    #[test]
    fn an_unquoted_program_ends_at_the_first_space() {
        assert_eq!(
            command_program(r"C:\Wrenfield\wrenfield.exe --single-argument %1"),
            Some(r"C:\Wrenfield\wrenfield.exe")
        );
    }

    #[test]
    fn an_unquoted_program_ends_at_the_first_tab() {
        assert_eq!(
            command_program("C:\\Wrenfield\\wrenfield.exe\t%1"),
            Some(r"C:\Wrenfield\wrenfield.exe")
        );
    }

    #[test]
    fn an_unquoted_program_without_arguments_is_the_whole_command() {
        assert_eq!(
            command_program(r"C:\Wrenfield\wrenfield.exe"),
            Some(r"C:\Wrenfield\wrenfield.exe")
        );
    }

    #[test]
    fn white_space_before_the_program_is_skipped() {
        assert_eq!(
            command_program(" \t\"C:\\Wrenfield\\wrenfield.exe\" %1"),
            Some(r"C:\Wrenfield\wrenfield.exe")
        );
    }

    #[test]
    fn an_unterminated_quote_yields_no_program() {
        assert_eq!(command_program(r#""C:\Wrenfield\wrenfield.exe %1"#), None);
    }

    #[test]
    fn an_empty_quoted_program_yields_no_program() {
        assert_eq!(command_program(r#""" %1"#), None);
    }

    #[test]
    fn a_blank_command_yields_no_program() {
        assert_eq!(command_program("  "), None);
    }

    #[test]
    fn a_client_whose_executable_is_at_a_table_location_is_that_browser() {
        let root = TempDir::new().unwrap();
        let executable = program(
            root.path(),
            &[
                "Program Files",
                "Google",
                "Chrome",
                "Application",
                "chrome.exe",
            ],
        );

        let found = on(root.path(), vec![client("Kestrel", &executable)]).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Kestrel".to_owned(),
                command: program_only(executable),
                listing: Listing::Known {
                    id: "chrome",
                    through: CHROME_IN_PROGRAM_FILES
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn a_table_location_matches_an_executable_written_in_other_capitals() {
        let root = TempDir::new().unwrap();
        let executable = program(
            root.path(),
            &[
                "Program Files",
                "Google",
                "Chrome",
                "Application",
                "chrome.exe",
            ],
        );
        let shouted = PathBuf::from(executable.display().to_string().to_ascii_uppercase());

        let found = on(root.path(), vec![client("Kestrel", &shouted)]).list();

        assert_eq!(
            listings(found),
            vec![Listing::Known {
                id: "chrome",
                through: CHROME_IN_PROGRAM_FILES
            }]
        );
    }

    #[test]
    fn an_unlisted_client_with_a_chromium_user_data_folder_in_local_app_data_is_of_that_family() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Thornbury", "thornbury.exe"]);
        let data_dir = under(root.path(), &["Local", "Thornbury", "User Data"]);
        chromium_dir(&data_dir);

        let found = on(root.path(), vec![client("Thornbury", &executable)]).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Thornbury".to_owned(),
                command: program_only(executable),
                listing: Listing::Unlisted {
                    family: Family::Chromium,
                    data_dir,
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn an_unlisted_client_with_a_firefox_folder_in_roaming_app_data_is_of_that_family() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Thornbury", "thornbury.exe"]);
        let data_dir = under(root.path(), &["Roaming", "Thornbury"]);
        firefox_dir(&data_dir);

        let found = on(root.path(), vec![client("Thornbury", &executable)]).list();

        assert_eq!(
            listings(found),
            vec![Listing::Unlisted {
                family: Family::Firefox,
                data_dir,
            }]
        );
    }

    #[test]
    fn the_launchers_own_client_is_left_out_and_the_other_browsers_are_listed() {
        let root = TempDir::new().unwrap();
        let launcher = program(
            root.path(),
            &["Apps", "Browser Launcher", "browser-launcher.exe"],
        );
        let executable = program(root.path(), &["Apps", "Thornbury", "thornbury.exe"]);
        chromium_dir(&under(
            root.path(),
            &["Local", "Browser Launcher", "User Data"],
        ));
        let data_dir = under(root.path(), &["Local", "Thornbury", "User Data"]);
        chromium_dir(&data_dir);
        let own = StartMenuClient {
            key: "BrowserLauncher".to_owned(),
            ..client("Browser Launcher", &launcher)
        };

        let found = on(root.path(), vec![own, client("Thornbury", &executable)]).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Thornbury".to_owned(),
                command: program_only(executable),
                listing: Listing::Unlisted {
                    family: Family::Chromium,
                    data_dir,
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn an_unlisted_client_with_no_folder_of_either_shape_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Thornbury", "thornbury.exe"]);
        file(
            &under(root.path(), &["Local", "Thornbury", "settings.dat"]),
            "",
        );

        let found = on(root.path(), vec![client("Thornbury", &executable)]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_client_without_a_command_is_skipped_and_the_others_are_listed() {
        let root = TempDir::new().unwrap();
        let executable = program(
            root.path(),
            &[
                "Program Files",
                "Google",
                "Chrome",
                "Application",
                "chrome.exe",
            ],
        );
        let without_command = StartMenuClient {
            key: "Bracken".to_owned(),
            name: Some("Bracken".to_owned()),
            command: None,
        };

        let found = on(
            root.path(),
            vec![without_command, client("Kestrel", &executable)],
        )
        .list();

        assert_eq!(
            listings(found),
            vec![Listing::Known {
                id: "chrome",
                through: CHROME_IN_PROGRAM_FILES
            }]
        );
    }

    #[test]
    fn a_client_without_a_name_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(
            root.path(),
            &[
                "Program Files",
                "Google",
                "Chrome",
                "Application",
                "chrome.exe",
            ],
        );
        let without_name = StartMenuClient {
            name: None,
            ..client("Kestrel", &executable)
        };

        let found = on(root.path(), vec![without_name]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_client_whose_quoted_program_is_never_closed_is_left_out() {
        let root = TempDir::new().unwrap();
        let executable = program(
            root.path(),
            &[
                "Program Files",
                "Google",
                "Chrome",
                "Application",
                "chrome.exe",
            ],
        );
        let unterminated = StartMenuClient {
            command: Some(format!("\"{}", executable.display())),
            ..client("Kestrel", &executable)
        };

        let found = on(root.path(), vec![unterminated]).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn every_table_executable_location_is_matched_to_its_entry() {
        for entry in browsers() {
            for location in entry.windows.executables {
                let root = TempDir::new().unwrap();
                let browsers = on(root.path(), vec![]);
                let executable = location
                    .path(|base| browsers.directories.base(base))
                    .unwrap();
                file(&executable, "");
                let browsers = WindowsBrowsers {
                    clients: vec![client("Kestrel", &executable)],
                    ..browsers
                };

                let found = browsers.list();

                assert_eq!(
                    listings(found),
                    vec![Listing::Known {
                        id: entry.id,
                        through: Identifier::WindowsExecutable(*location)
                    }],
                    "{}",
                    executable.display()
                );
            }
        }
    }

    #[test]
    fn every_table_executable_name_no_other_entry_holds_is_matched_anywhere() {
        for entry in browsers() {
            let Some(name) = entry.windows.executable_name else {
                continue;
            };
            if browsers()
                .iter()
                .any(|other| other.id != entry.id && other.windows.executable_name == Some(name))
            {
                continue;
            }
            let root = TempDir::new().unwrap();
            let executable = program(root.path(), &["Apps", "Kestrel", name]);

            let found = on(root.path(), vec![client("Kestrel", &executable)]).list();

            assert_eq!(
                listings(found),
                vec![Listing::Known {
                    id: entry.id,
                    through: Identifier::ExecutableName(name)
                }],
                "{name}"
            );
        }
    }

    #[test]
    fn an_executable_name_in_other_capitals_is_matched() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Kestrel", "FIREFOX.EXE"]);

        let found = on(root.path(), vec![client("Kestrel", &executable)]).list();

        assert_eq!(
            listings(found),
            vec![Listing::Known {
                id: "firefox",
                through: Identifier::ExecutableName("firefox.exe")
            }]
        );
    }

    #[test]
    fn an_executable_named_like_two_entries_away_from_their_locations_is_unlisted() {
        let root = TempDir::new().unwrap();
        let executable = program(root.path(), &["Apps", "Kestrel", "chrome.exe"]);
        let data_dir = under(root.path(), &["Local", "Kestrel", "User Data"]);
        chromium_dir(&data_dir);

        let found = on(root.path(), vec![client("Kestrel", &executable)]).list();

        assert_eq!(
            listings(found),
            vec![Listing::Unlisted {
                family: Family::Chromium,
                data_dir,
            }]
        );
    }
}
