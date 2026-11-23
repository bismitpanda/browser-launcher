mod browsers;
mod desktop_entry;

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use browser_launcher_core::installed::Identifier;
use browser_launcher_core::locate::{Directories, LAUNCHER_DIR, existing_dirs, linux_data_dirs};
use browser_launcher_core::table::{BrowserEntry, LinuxBase};

pub use self::browsers::LinuxBrowsers;

#[derive(Debug, thiserror::Error)]
pub enum LauncherDirError {
    #[error("Neither XDG_DATA_HOME nor HOME is set to an absolute path")]
    NoDataHome,
}

#[derive(Debug)]
pub struct LinuxDirectories {
    home: Option<OsString>,
    xdg_config_home: Option<OsString>,
    xdg_data_home: Option<OsString>,
}

impl LinuxDirectories {
    pub(crate) fn read() -> Self {
        Self {
            home: env::var_os("HOME"),
            xdg_config_home: env::var_os("XDG_CONFIG_HOME"),
            xdg_data_home: env::var_os("XDG_DATA_HOME"),
        }
    }

    fn home(&self) -> Option<&Path> {
        absolute(self.home.as_ref())
    }

    fn xdg_dir(&self, value: Option<&OsString>, under_home: &str) -> Option<PathBuf> {
        absolute(value)
            .map(Path::to_path_buf)
            .or_else(|| self.home().map(|home| home.join(under_home)))
    }

    fn data_home(&self) -> Option<PathBuf> {
        self.xdg_dir(self.xdg_data_home.as_ref(), ".local/share")
    }

    fn base(&self, base: LinuxBase) -> Option<PathBuf> {
        match base {
            LinuxBase::Home => self.home().map(Path::to_path_buf),
            LinuxBase::XdgConfigHome => self.xdg_dir(self.xdg_config_home.as_ref(), ".config"),
        }
    }
}

fn absolute(value: Option<&OsString>) -> Option<&Path> {
    value.map(Path::new).filter(|path| path.is_absolute())
}

impl Directories for LinuxDirectories {
    type LauncherDirError = LauncherDirError;

    fn data_dirs(&self, entry: &BrowserEntry, through: Identifier) -> Vec<PathBuf> {
        existing_dirs(linux_data_dirs(&entry.linux, through), |base| {
            self.base(base)
        })
    }

    fn launcher_dir(&self) -> Result<PathBuf, LauncherDirError> {
        self.data_home()
            .map(|data_home| data_home.join(LAUNCHER_DIR))
            .ok_or(LauncherDirError::NoDataHome)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use browser_launcher_core::catalog::ProfileId;
    use browser_launcher_core::installed::Identifier;
    use browser_launcher_core::layout::{Edit, FolderId};
    use browser_launcher_core::locate::Directories;
    use browser_launcher_core::store::{EditError, Store};
    use browser_launcher_core::table::{
        BrowserEntry, Linux, LinuxBase, Location, Native, Package, Sandbox,
    };

    use super::{LauncherDirError, LinuxDirectories};
    use crate::fixture::{self, folders};

    const THROUGH_PATH: Identifier = Identifier::ExecutableName("quillmere");

    fn entry(data_dirs: &'static [Location<LinuxBase>]) -> BrowserEntry {
        let entry = fixture::entry();
        BrowserEntry {
            linux: Linux {
                native: Native {
                    data_dirs,
                    ..entry.linux.native
                },
                ..entry.linux
            },
            ..entry
        }
    }

    const UNDER_HOME: &[Location<LinuxBase>] = &[Location {
        base: LinuxBase::Home,
        relative: &[".quillmere", "nest"],
    }];

    const UNDER_CONFIG: &[Location<LinuxBase>] = &[Location {
        base: LinuxBase::XdgConfigHome,
        relative: &["quillmere"],
    }];

    const UNDER_CONFIG_THEN_HOME: &[Location<LinuxBase>] = &[
        Location {
            base: LinuxBase::XdgConfigHome,
            relative: &["quillmere"],
        },
        Location {
            base: LinuxBase::Home,
            relative: &[".quillmere", "nest"],
        },
    ];

    fn with_home(home: Option<OsString>) -> LinuxDirectories {
        LinuxDirectories {
            home,
            xdg_config_home: None,
            xdg_data_home: None,
        }
    }

    fn with_config_home(home: &Path, xdg_config_home: Option<OsString>) -> LinuxDirectories {
        LinuxDirectories {
            xdg_config_home,
            ..with_home(Some(home.into()))
        }
    }

    fn with_data_home(home: Option<OsString>, xdg_data_home: Option<OsString>) -> LinuxDirectories {
        LinuxDirectories {
            xdg_data_home,
            ..with_home(home)
        }
    }

    #[test]
    fn a_home_location_resolves_under_home() {
        let home = folders(&[".quillmere/nest"]);
        let directories = with_config_home(home.path(), None);

        let found = directories.data_dirs(&entry(UNDER_HOME), THROUGH_PATH);

        assert_eq!(found, vec![home.path().join(".quillmere/nest")]);
    }

    #[test]
    fn a_flatpak_installation_reads_its_own_folder_under_home_and_not_the_native_one() {
        let home = folders(&[".config/quillmere", ".var/app/org.quillmere.Quillmere/nest"]);
        let directories = with_config_home(home.path(), None);
        let entry = BrowserEntry {
            linux: Linux {
                packages: &[Package {
                    sandbox: Sandbox::Flatpak,
                    desktop_id: "org.quillmere.Quillmere.desktop",
                    data_dir: Some(Location {
                        base: LinuxBase::Home,
                        relative: &[".var", "app", "org.quillmere.Quillmere", "nest"],
                    }),
                }],
                ..entry(UNDER_CONFIG).linux
            },
            ..entry(UNDER_CONFIG)
        };

        let found = directories.data_dirs(
            &entry,
            Identifier::DesktopId("org.quillmere.Quillmere.desktop"),
        );

        assert_eq!(
            found,
            vec![home.path().join(".var/app/org.quillmere.Quillmere/nest")]
        );
    }

    #[test]
    fn a_config_location_resolves_under_an_absolute_xdg_config_home() {
        let root = folders(&["home/.config/quillmere", "settings/quillmere"]);
        let directories = with_config_home(
            &root.path().join("home"),
            Some(root.path().join("settings").into()),
        );

        let found = directories.data_dirs(&entry(UNDER_CONFIG), THROUGH_PATH);

        assert_eq!(found, vec![root.path().join("settings/quillmere")]);
    }

    #[test]
    fn a_config_location_resolves_under_dot_config_when_xdg_config_home_is_unset() {
        let home = folders(&[".config/quillmere"]);
        let directories = with_config_home(home.path(), None);

        let found = directories.data_dirs(&entry(UNDER_CONFIG), THROUGH_PATH);

        assert_eq!(found, vec![home.path().join(".config/quillmere")]);
    }

    #[test]
    fn a_config_location_resolves_under_dot_config_when_xdg_config_home_is_empty() {
        let home = folders(&[".config/quillmere"]);
        let directories = with_config_home(home.path(), Some(OsString::new()));

        let found = directories.data_dirs(&entry(UNDER_CONFIG), THROUGH_PATH);

        assert_eq!(found, vec![home.path().join(".config/quillmere")]);
    }

    #[test]
    fn a_config_location_resolves_under_dot_config_when_xdg_config_home_is_spaces() {
        let home = folders(&[".config/quillmere"]);
        let directories = with_config_home(home.path(), Some("   ".into()));

        let found = directories.data_dirs(&entry(UNDER_CONFIG), THROUGH_PATH);

        assert_eq!(found, vec![home.path().join(".config/quillmere")]);
    }

    #[test]
    fn a_config_location_resolves_under_dot_config_when_xdg_config_home_is_relative() {
        let home = folders(&[".config/quillmere", "settings/quillmere"]);
        let directories = with_config_home(home.path(), Some("settings".into()));

        let found = directories.data_dirs(&entry(UNDER_CONFIG), THROUGH_PATH);

        assert_eq!(found, vec![home.path().join(".config/quillmere")]);
    }

    #[test]
    fn an_unset_home_skips_home_locations_and_keeps_those_under_an_absolute_xdg_config_home() {
        let settings = folders(&["quillmere"]);
        let directories = LinuxDirectories {
            xdg_config_home: Some(settings.path().into()),
            ..with_home(None)
        };

        let found = directories.data_dirs(&entry(UNDER_CONFIG_THEN_HOME), THROUGH_PATH);

        assert_eq!(found, vec![settings.path().join("quillmere")]);
    }

    #[test]
    fn an_unset_home_and_an_unset_xdg_config_home_leave_the_config_home_unresolved() {
        let directories = with_home(None);

        assert_eq!(directories.base(LinuxBase::XdgConfigHome), None);
    }

    #[test]
    fn an_empty_home_leaves_the_home_unresolved() {
        let directories = with_home(Some(OsString::new()));

        assert_eq!(directories.base(LinuxBase::Home), None);
    }

    #[test]
    fn a_relative_home_leaves_the_home_unresolved() {
        let directories = with_home(Some("quillmere".into()));

        assert_eq!(directories.base(LinuxBase::Home), None);
    }

    #[test]
    fn the_launcher_dir_is_under_an_absolute_xdg_data_home() {
        let directories = with_data_home(Some("/home/wren".into()), Some("/srv/wren/data".into()));

        assert_eq!(
            directories.launcher_dir().unwrap(),
            PathBuf::from("/srv/wren/data/browser-launcher")
        );
    }

    #[test]
    fn the_launcher_dir_is_under_dot_local_share_when_xdg_data_home_is_unset() {
        let directories = with_home(Some("/home/wren".into()));

        assert_eq!(
            directories.launcher_dir().unwrap(),
            PathBuf::from("/home/wren/.local/share/browser-launcher")
        );
    }

    #[test]
    fn the_launcher_dir_is_under_dot_local_share_when_xdg_data_home_is_relative() {
        let directories = with_data_home(Some("/home/wren".into()), Some("data".into()));

        assert_eq!(
            directories.launcher_dir().unwrap(),
            PathBuf::from("/home/wren/.local/share/browser-launcher")
        );
    }

    #[test]
    fn resolving_the_launcher_dir_creates_nothing() {
        let home = folders(&[]);
        let directories = with_home(Some(home.path().into()));

        directories.launcher_dir().unwrap();

        assert!(!home.path().join(".local").exists());
    }

    #[test]
    fn the_launcher_dir_is_unresolved_when_home_and_xdg_data_home_are_unset() {
        let directories = with_data_home(None, None);

        assert!(matches!(
            directories.launcher_dir(),
            Err(LauncherDirError::NoDataHome)
        ));
    }

    #[test]
    fn the_launcher_dir_is_unresolved_when_home_and_xdg_data_home_are_relative() {
        let directories = with_data_home(Some("wren".into()), Some("data".into()));

        assert!(matches!(
            directories.launcher_dir(),
            Err(LauncherDirError::NoDataHome)
        ));
    }

    #[test]
    fn every_edit_naming_a_profile_whose_folder_or_key_is_not_unicode_is_refused() {
        let home = folders(&[]);
        let mut store = Store::open(&with_home(Some(home.path().into())));
        let unstorable = [
            ProfileId {
                data_dir: PathBuf::from(OsStr::from_bytes(b"/srv/wren/.quill\xffmere")),
                selector: "p1".into(),
            },
            ProfileId {
                data_dir: PathBuf::from("/srv/wren/.quillmere"),
                selector: OsStr::from_bytes(b"p\xfe2").into(),
            },
        ];
        let catalog = BTreeSet::from(unstorable.clone());
        store
            .edit(&Edit::CreateFolder("Tidewater".to_owned()), &catalog)
            .unwrap();

        for profile in unstorable {
            for edit in [
                Edit::Pin(profile.clone()),
                Edit::Unpin(profile.clone()),
                Edit::File {
                    profile: profile.clone(),
                    folder: FolderId(1),
                },
                Edit::Unfile(profile.clone()),
            ] {
                let refused = store.edit(&edit, &catalog);

                assert!(
                    matches!(&refused, Err(EditError::NotUnicode { profile: named }) if *named == profile),
                    "{edit:?}: {refused:?}"
                );
            }
        }
    }
}
