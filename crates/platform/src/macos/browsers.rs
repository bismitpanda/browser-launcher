use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::icon::{Icon, read_icns};
use browser_launcher_core::identity::BUNDLE_ID;
use browser_launcher_core::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Match, Registration, installations,
};
use browser_launcher_core::table::{BrowserEntry, MacosBase, browser_at, browser_for_bundle_id};
use plist::{Dictionary, Value};

use super::MacosDirectories;

const BUNDLE_EXTENSION: &str = "app";
const HOME_APPLICATIONS: &str = "Applications";
const INFO_PLIST: [&str; 2] = ["Contents", "Info.plist"];
const EXECUTABLES: [&str; 2] = ["Contents", "MacOS"];
const RESOURCES: [&str; 2] = ["Contents", "Resources"];
const ICNS_EXTENSION: &str = ".icns";
const HTTP_SCHEME: &str = "http";

#[derive(Debug)]
pub struct MacosBrowsers {
    directories: MacosDirectories,
    applications_dirs: Vec<PathBuf>,
}

impl MacosBrowsers {
    pub(crate) fn read() -> Self {
        let directories = MacosDirectories::read();
        let applications_dirs = directories
            .base(MacosBase::Applications)
            .into_iter()
            .chain(
                directories
                    .base(MacosBase::Home)
                    .map(|home| home.join(HOME_APPLICATIONS)),
            )
            .collect();
        Self {
            directories,
            applications_dirs,
        }
    }

    fn bundles(&self) -> Vec<PathBuf> {
        let mut bundles = Vec::new();
        for dir in &self.applications_dirs {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            let mut found: Vec<PathBuf> = entries
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == BUNDLE_EXTENSION)
                })
                .collect();
            found.sort();
            bundles.extend(found);
        }
        bundles
    }

    fn registration(&self, bundle: &Path) -> Option<Registration> {
        let mut info_path = bundle.to_path_buf();
        info_path.extend(INFO_PLIST);
        let info = Value::from_file(info_path).ok()?;
        let info = info.as_dictionary()?;
        if text(info, "CFBundleIdentifier").is_some_and(|id| id.eq_ignore_ascii_case(BUNDLE_ID)) {
            return None;
        }
        if !url_schemes(info)
            .iter()
            .any(|scheme| scheme.eq_ignore_ascii_case(HTTP_SCHEME))
        {
            return None;
        }
        let mut executable = bundle.to_path_buf();
        executable.extend(EXECUTABLES);
        executable.push(text(info, "CFBundleExecutable")?);
        let name = match text(info, "CFBundleName") {
            Some(name) => name.to_owned(),
            None => bundle.file_stem()?.to_str()?.to_owned(),
        };
        let matched = self
            .matched(text(info, "CFBundleIdentifier"), &executable, bundle)
            .map_or_else(
                || Match::Unlisted {
                    candidate_data_dirs: self.candidate_data_dirs(&name),
                },
                |(entry, through)| Match::Entry { entry, through },
            );
        Some(Registration {
            name,
            command: Command {
                program: executable,
                leading_arguments: Vec::new(),
            },
            matched,
            icon: text(info, "CFBundleIconFile").and_then(|file| bundle_icon(bundle, file)),
        })
    }

    fn matched(
        &self,
        identifier: Option<&str>,
        executable: &Path,
        bundle: &Path,
    ) -> Option<(&'static BrowserEntry, Identifier)> {
        identifier
            .and_then(browser_for_bundle_id)
            .map(|(entry, held)| (entry, Identifier::BundleId(held)))
            .or_else(|| self.entry_at(executable))
            .or_else(|| self.entry_at(bundle))
    }

    fn entry_at(&self, executable: &Path) -> Option<(&'static BrowserEntry, Identifier)> {
        browser_at(
            executable,
            |entry| entry.macos.executables,
            |base| self.directories.base(base),
            |left, right| left == right,
        )
        .map(|(entry, location)| (entry, Identifier::MacosExecutable(location)))
    }

    fn candidate_data_dirs(&self, name: &str) -> Vec<PathBuf> {
        self.directories
            .base(MacosBase::ApplicationSupport)
            .map(|support| support.join(name))
            .into_iter()
            .collect()
    }
}

impl InstalledBrowsers for MacosBrowsers {
    fn list(&self) -> Vec<Installation> {
        installations(self.registrations())
    }

    fn registrations(&self) -> Vec<Registration> {
        self.bundles()
            .iter()
            .filter_map(|bundle| self.registration(bundle))
            .filter(|registration| registration.command.program_is_an_absolute_file())
            .collect()
    }
}

fn bundle_icon(bundle: &Path, file: &str) -> Option<Icon> {
    if file.contains('/') {
        return None;
    }
    let mut path = bundle.to_path_buf();
    path.extend(RESOURCES);
    path.push(format!(
        "{}{ICNS_EXTENSION}",
        file.strip_suffix(ICNS_EXTENSION).unwrap_or(file)
    ));
    read_icns(&path)
}

fn text<'a>(info: &'a Dictionary, key: &str) -> Option<&'a str> {
    info.get(key)?.as_string().filter(|value| !value.is_empty())
}

fn url_schemes(info: &Dictionary) -> Vec<&str> {
    info.get("CFBundleURLTypes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .filter_map(|url_type| url_type.get("CFBundleURLSchemes")?.as_array())
        .flatten()
        .filter_map(Value::as_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use browser_launcher_core::icon::{Icon, IconKind};
    use browser_launcher_core::installed::{
        Command, Identifier, Installation, InstalledBrowsers, Listing,
    };
    use browser_launcher_core::table::{Family, Location, MacosBase, browsers};
    use plist::Value;
    use tempfile::TempDir;

    use super::{MacosBrowsers, url_schemes};
    use crate::fixture::{chromium_dir, file, firefox_dir};
    use crate::macos::MacosDirectories;

    const HTTP_URL_TYPES: &str = "<key>CFBundleURLTypes</key><array><dict>\
        <key>CFBundleURLName</key><string>Web site URL</string>\
        <key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array>\
        </dict></array>";

    fn plist(keys: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
             \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict>{keys}</dict></plist>\n"
        )
    }

    fn string(key: &str, value: &str) -> String {
        format!("<key>{key}</key><string>{value}</string>")
    }

    fn info(name: &str, identifier: &str, executable: &str) -> String {
        [
            string("CFBundleName", name),
            string("CFBundleIdentifier", identifier),
            string("CFBundleExecutable", executable),
            HTTP_URL_TYPES.to_owned(),
        ]
        .concat()
    }

    fn bundle(bundle: &Path, keys: &str, executable: &str) -> PathBuf {
        file(&bundle.join("Contents").join("Info.plist"), &plist(keys));
        let executable = bundle.join("Contents").join("MacOS").join(executable);
        file(&executable, "");
        executable
    }

    const CHROME_IN_HOME: Identifier = Identifier::MacosExecutable(Location {
        base: MacosBase::Home,
        relative: &[
            "Applications",
            "Google Chrome.app",
            "Contents",
            "MacOS",
            "Google Chrome",
        ],
    });

    fn program_only(program: PathBuf) -> Command {
        Command {
            program,
            leading_arguments: Vec::new(),
        }
    }

    fn on(root: &Path) -> MacosBrowsers {
        let home = root.join("home");
        MacosBrowsers {
            applications_dirs: vec![root.join("Applications"), home.join("Applications")],
            directories: MacosDirectories { home: Some(home) },
        }
    }

    fn schemes_of(keys: &str) -> Vec<String> {
        let value = Value::from_reader_xml(plist(keys).as_bytes()).unwrap();
        url_schemes(value.as_dictionary().unwrap())
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    const WRENFIELD_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x02\0\0\0\x02\0wrenfield";

    fn icns_holding(png: &[u8]) -> Vec<u8> {
        let entry_length = u32::try_from(png.len() + 8).unwrap();
        let file_length = entry_length + 8;
        [
            b"icns".as_slice(),
            &file_length.to_be_bytes(),
            b"ic09",
            &entry_length.to_be_bytes(),
            png,
        ]
        .concat()
    }

    fn with_icon_file(bundle: &Path, file: &str) {
        let path = bundle.join("Contents").join("Resources").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, icns_holding(WRENFIELD_PNG)).unwrap();
    }

    fn icons(found: Vec<Installation>) -> Vec<Option<Icon>> {
        found
            .into_iter()
            .map(|installation| installation.icon)
            .collect()
    }

    fn wrenfield_icon() -> Option<Icon> {
        Some(Icon {
            kind: IconKind::Png,
            bytes: WRENFIELD_PNG.into(),
        })
    }

    #[test]
    fn a_bundle_naming_its_icon_file_without_the_extension_has_that_files_icon() {
        let root = TempDir::new().unwrap();
        let wrenfield = root.path().join("Applications").join("Wrenfield.app");
        bundle(
            &wrenfield,
            &[
                info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
                string("CFBundleIconFile", "Wrenfield"),
            ]
            .concat(),
            "wrenfield",
        );
        with_icon_file(&wrenfield, "Wrenfield.icns");

        let found = on(root.path()).list();

        assert_eq!(icons(found), [wrenfield_icon()]);
    }

    #[test]
    fn a_bundle_naming_its_icon_file_with_the_extension_has_that_files_icon() {
        let root = TempDir::new().unwrap();
        let wrenfield = root.path().join("Applications").join("Wrenfield.app");
        bundle(
            &wrenfield,
            &[
                info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
                string("CFBundleIconFile", "Wrenfield.icns"),
            ]
            .concat(),
            "wrenfield",
        );
        with_icon_file(&wrenfield, "Wrenfield.icns");

        let found = on(root.path()).list();

        assert_eq!(icons(found), [wrenfield_icon()]);
    }

    #[test]
    fn a_bundle_naming_no_icon_file_has_no_icon() {
        let root = TempDir::new().unwrap();
        let wrenfield = root.path().join("Applications").join("Wrenfield.app");
        bundle(
            &wrenfield,
            &info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
            "wrenfield",
        );
        with_icon_file(&wrenfield, "Wrenfield.icns");

        let found = on(root.path()).list();

        assert_eq!(icons(found), [None]);
    }

    #[test]
    fn an_icon_file_name_holding_a_path_separator_is_not_followed() {
        let root = TempDir::new().unwrap();
        let wrenfield = root.path().join("Applications").join("Wrenfield.app");
        bundle(
            &wrenfield,
            &[
                info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
                string("CFBundleIconFile", "Art/Wrenfield"),
            ]
            .concat(),
            "wrenfield",
        );
        with_icon_file(&wrenfield, "Art/Wrenfield.icns");

        let found = on(root.path()).list();

        assert_eq!(icons(found), [None]);
    }

    #[test]
    fn the_schemes_of_every_url_type_are_read_in_order() {
        let schemes = schemes_of(
            "<key>CFBundleURLTypes</key><array>\
             <dict><key>CFBundleURLSchemes</key><array><string>kestrel</string></array></dict>\
             <dict><key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array></dict>\
             </array>",
        );

        assert_eq!(schemes, ["kestrel", "http", "https"]);
    }

    #[test]
    fn a_plist_without_url_types_declares_no_scheme() {
        let schemes = schemes_of(&string("CFBundleName", "Kestrel"));

        assert_eq!(schemes, Vec::<String>::new());
    }

    #[test]
    fn a_url_type_without_a_scheme_list_is_passed_over() {
        let schemes = schemes_of(
            "<key>CFBundleURLTypes</key><array>\
             <dict><key>CFBundleURLName</key><string>Kestrel</string></dict>\
             <dict><key>CFBundleURLSchemes</key><array><string>http</string></array></dict>\
             </array>",
        );

        assert_eq!(schemes, ["http"]);
    }

    #[test]
    fn a_scheme_that_is_not_text_is_passed_over() {
        let schemes = schemes_of(
            "<key>CFBundleURLTypes</key><array>\
             <dict><key>CFBundleURLSchemes</key><array><integer>7</integer><string>http</string></array></dict>\
             </array>",
        );

        assert_eq!(schemes, ["http"]);
    }

    #[test]
    fn an_http_bundle_whose_identifier_the_table_holds_is_that_browser() {
        let root = TempDir::new().unwrap();
        let executable = bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Wrenfield".to_owned(),
                command: program_only(executable),
                listing: Listing::Known {
                    id: "vivaldi",
                    through: Identifier::BundleId("com.vivaldi.Vivaldi")
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn every_table_entry_is_matched_through_each_bundle_identifier_it_holds() {
        for entry in browsers() {
            for bundle_id in entry.macos.bundle_ids {
                let root = TempDir::new().unwrap();
                bundle(
                    &root.path().join("Applications").join("Kestrel.app"),
                    &info("Kestrel", bundle_id, "kestrel"),
                    "kestrel",
                );

                let found = on(root.path()).list();

                assert_eq!(
                    found
                        .into_iter()
                        .map(|installation| installation.listing)
                        .collect::<Vec<_>>(),
                    vec![Listing::Known {
                        id: entry.id,
                        through: Identifier::BundleId(bundle_id)
                    }],
                    "{bundle_id}"
                );
            }
        }
    }

    #[test]
    fn an_http_bundle_whose_executable_is_at_a_table_location_is_that_browser() {
        let root = TempDir::new().unwrap();
        let executable = bundle(
            &root
                .path()
                .join("home")
                .join("Applications")
                .join("Google Chrome.app"),
            &info("Kestrel", "org.kestrel.Kestrel", "Google Chrome"),
            "Google Chrome",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found,
            vec![Installation {
                name: "Kestrel".to_owned(),
                command: program_only(executable),
                listing: Listing::Known {
                    id: "chrome",
                    through: CHROME_IN_HOME
                },
                icon: None,
            }]
        );
    }

    #[test]
    fn a_bundle_at_a_table_location_is_that_browser_whatever_its_program_is_named() {
        let root = TempDir::new().unwrap();
        let floorp = Path::new("/Applications/Floorp.app");

        let found = on(root.path()).matched(
            Some("org.wrenfield.Wrenfield"),
            &floorp.join("Contents").join("MacOS").join("wrenfield"),
            floorp,
        );

        assert_eq!(
            found.map(|(entry, through)| (entry.id, through)),
            Some((
                "floorp",
                Identifier::MacosExecutable(Location {
                    base: MacosBase::Applications,
                    relative: &["Floorp.app"],
                })
            ))
        );
    }

    #[test]
    fn a_bundle_declaring_the_http_scheme_in_capitals_is_listed() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &[
                string("CFBundleIdentifier", "com.vivaldi.Vivaldi"),
                string("CFBundleExecutable", "wrenfield"),
                "<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key>\
                 <array><string>HTTP</string></array></dict></array>"
                    .to_owned(),
            ]
            .concat(),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.listing)
                .collect::<Vec<_>>(),
            vec![Listing::Known {
                id: "vivaldi",
                through: Identifier::BundleId("com.vivaldi.Vivaldi")
            }]
        );
    }

    #[test]
    fn a_bundle_not_declaring_the_http_scheme_is_left_out() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &[
                string("CFBundleIdentifier", "com.vivaldi.Vivaldi"),
                string("CFBundleExecutable", "wrenfield"),
            ]
            .concat(),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_bundle_without_an_info_plist_is_skipped_and_the_others_are_listed() {
        let root = TempDir::new().unwrap();
        file(
            &root
                .path()
                .join("Applications")
                .join("Bracken.app")
                .join("Contents")
                .join("MacOS")
                .join("bracken"),
            "",
        );
        bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.listing)
                .collect::<Vec<_>>(),
            vec![Listing::Known {
                id: "vivaldi",
                through: Identifier::BundleId("com.vivaldi.Vivaldi")
            }]
        );
    }

    #[test]
    fn a_bundle_whose_info_plist_is_damaged_is_skipped_and_the_others_are_listed() {
        let root = TempDir::new().unwrap();
        file(
            &root
                .path()
                .join("Applications")
                .join("Bracken.app")
                .join("Contents")
                .join("Info.plist"),
            "<plist><dict><key>CFBundleName",
        );
        bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.listing)
                .collect::<Vec<_>>(),
            vec![Listing::Known {
                id: "vivaldi",
                through: Identifier::BundleId("com.vivaldi.Vivaldi")
            }]
        );
    }

    #[test]
    fn a_bundle_naming_no_executable_is_left_out() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Wrenfield.app"),
            &[
                string("CFBundleIdentifier", "com.vivaldi.Vivaldi"),
                HTTP_URL_TYPES.to_owned(),
            ]
            .concat(),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_folder_without_the_app_extension_is_passed_over() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Wrenfield"),
            &info("Wrenfield", "com.vivaldi.Vivaldi", "wrenfield"),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(found, vec![]);
    }

    #[test]
    fn a_bundle_without_a_bundle_name_is_named_after_its_folder() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Wrenfield Beta.app"),
            &[
                string("CFBundleIdentifier", "com.vivaldi.Vivaldi"),
                string("CFBundleExecutable", "wrenfield"),
                HTTP_URL_TYPES.to_owned(),
            ]
            .concat(),
            "wrenfield",
        );

        let found = on(root.path()).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.name)
                .collect::<Vec<_>>(),
            ["Wrenfield Beta"]
        );
    }

    #[test]
    fn an_unlisted_bundle_with_a_chromium_folder_named_after_it_in_application_support_is_of_that_family()
     {
        let root = TempDir::new().unwrap();
        let executable = bundle(
            &root.path().join("Applications").join("Thornbury.app"),
            &info("Thornbury", "org.thornbury.Thornbury", "thornbury"),
            "thornbury",
        );
        let data_dir = root
            .path()
            .join("home")
            .join("Library")
            .join("Application Support")
            .join("Thornbury");
        chromium_dir(&data_dir);

        let found = on(root.path()).list();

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
    fn an_unlisted_bundle_with_a_firefox_folder_named_after_it_in_application_support_is_of_that_family()
     {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Thornbury.app"),
            &info("Thornbury", "org.thornbury.Thornbury", "thornbury"),
            "thornbury",
        );
        let data_dir = root
            .path()
            .join("home")
            .join("Library")
            .join("Application Support")
            .join("Thornbury");
        firefox_dir(&data_dir);

        let found = on(root.path()).list();

        assert_eq!(
            found
                .into_iter()
                .map(|installation| installation.listing)
                .collect::<Vec<_>>(),
            vec![Listing::Unlisted {
                family: Family::Firefox,
                data_dir,
            }]
        );
    }

    #[test]
    fn the_launchers_own_bundle_is_left_out_and_the_other_browsers_are_listed() {
        let root = TempDir::new().unwrap();
        bundle(
            &root
                .path()
                .join("Applications")
                .join("Browser Launcher.app"),
            &info(
                "Browser Launcher",
                "com.panda.browserlauncher",
                "browser-launcher",
            ),
            "browser-launcher",
        );
        let executable = bundle(
            &root.path().join("Applications").join("Thornbury.app"),
            &info("Thornbury", "org.thornbury.Thornbury", "thornbury"),
            "thornbury",
        );
        let support = root
            .path()
            .join("home")
            .join("Library")
            .join("Application Support");
        chromium_dir(&support.join("Browser Launcher"));
        let data_dir = support.join("Thornbury");
        chromium_dir(&data_dir);

        let found = on(root.path()).list();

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
    fn an_unlisted_bundle_with_no_folder_of_either_shape_is_left_out() {
        let root = TempDir::new().unwrap();
        bundle(
            &root.path().join("Applications").join("Thornbury.app"),
            &info("Thornbury", "org.thornbury.Thornbury", "thornbury"),
            "thornbury",
        );

        let found = on(root.path()).list();

        assert_eq!(found, vec![]);
    }
}
