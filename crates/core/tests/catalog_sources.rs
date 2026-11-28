use std::io;
use std::path::PathBuf;

use browser_launcher_core::catalog::{Origin, Source, sources};
use browser_launcher_core::icon::{Icon, IconKind};
use browser_launcher_core::installed::{Command, Identifier, Installation, Listing};
use browser_launcher_core::locate::Directories;
use browser_launcher_core::table::{
    BrowserEntry, Family, LaunchArguments, ProfileSelector, Sandbox,
};

struct ReadingFolders(Vec<(&'static str, Identifier, Vec<PathBuf>)>);

impl Directories for ReadingFolders {
    type LauncherDirError = io::Error;

    fn data_dirs(&self, entry: &BrowserEntry, through: Identifier) -> Vec<PathBuf> {
        self.0
            .iter()
            .filter(|(id, held, _)| *id == entry.id && *held == through)
            .flat_map(|(_, _, dirs)| dirs.clone())
            .collect()
    }

    fn launcher_dir(&self) -> Result<PathBuf, io::Error> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
}

const NATIVE: Identifier = Identifier::DesktopId("firefox.desktop");

const FLATPAK: Identifier = Identifier::DesktopId("org.mozilla.firefox.desktop");

fn command(program: &str) -> Command {
    Command {
        program: PathBuf::from(program),
        leading_arguments: vec!["--class=Wolfsbane".to_owned()],
    }
}

fn installation(name: &str, program: &str, listing: Listing) -> Installation {
    Installation {
        name: name.to_owned(),
        command: command(program),
        listing,
        icon: None,
    }
}

fn known(name: &str, program: &str, through: Identifier) -> Installation {
    installation(
        name,
        program,
        Listing::Known {
            id: "firefox",
            through,
        },
    )
}

fn folders() -> ReadingFolders {
    ReadingFolders(vec![
        (
            "firefox",
            NATIVE,
            vec![
                PathBuf::from("/srv/wren/.mozilla/firefox"),
                PathBuf::from("/srv/wren/.mozilla/firefox-esr"),
            ],
        ),
        (
            "firefox",
            FLATPAK,
            vec![PathBuf::from("/srv/wren/.var/app/firefox")],
        ),
    ])
}

const CHROMIUM: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Joined {
        prefix: "--profile-directory=",
    },
    private_window: "--incognito",
};

const FIREFOX: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Separate { flag: "--profile" },
    private_window: "--private-window",
};

fn source(
    browser: &str,
    family: Family,
    launch: LaunchArguments,
    program: &str,
    data_dir: &str,
    origin: Origin,
) -> Source {
    Source {
        browser: browser.to_owned(),
        family,
        launch,
        command: command(program),
        data_dir: PathBuf::from(data_dir),
        icon: None,
        origin,
    }
}

const fn listed(sandbox: Option<Sandbox>, place: usize) -> Origin {
    Origin::Listed {
        id: "firefox",
        sandbox,
        place,
    }
}

#[test]
fn a_known_installation_becomes_one_source_per_folder_its_install_kind_reads() {
    let found = sources(
        [known("Wolfsbane", "/opt/wolfsbane/wolfsbane", NATIVE)],
        &folders(),
    );

    assert_eq!(
        found,
        vec![
            source(
                "Wolfsbane",
                Family::Firefox,
                FIREFOX,
                "/opt/wolfsbane/wolfsbane",
                "/srv/wren/.mozilla/firefox",
                listed(None, 0)
            ),
            source(
                "Wolfsbane",
                Family::Firefox,
                FIREFOX,
                "/opt/wolfsbane/wolfsbane",
                "/srv/wren/.mozilla/firefox-esr",
                listed(None, 1)
            ),
        ]
    );
}

#[test]
fn each_source_of_an_installation_carries_the_installations_icon() {
    let wolfsbane = Icon {
        kind: IconKind::Svg,
        bytes: b"<svg id=\"wolfsbane\"/>".as_slice().into(),
    };
    let found = sources(
        [Installation {
            icon: Some(wolfsbane.clone()),
            ..known("Wolfsbane", "/opt/wolfsbane/wolfsbane", NATIVE)
        }],
        &folders(),
    );

    assert_eq!(
        found
            .into_iter()
            .map(|source| (source.data_dir, source.icon))
            .collect::<Vec<_>>(),
        [
            (
                PathBuf::from("/srv/wren/.mozilla/firefox"),
                Some(wolfsbane.clone())
            ),
            (
                PathBuf::from("/srv/wren/.mozilla/firefox-esr"),
                Some(wolfsbane)
            ),
        ]
    );
}

#[test]
fn a_known_installation_reads_the_folders_of_the_identifier_it_was_matched_through() {
    let found = sources(
        [known("Wolfsbane", "/usr/bin/flatpak", FLATPAK)],
        &folders(),
    );

    assert_eq!(
        found,
        vec![source(
            "Wolfsbane",
            Family::Firefox,
            FIREFOX,
            "/usr/bin/flatpak",
            "/srv/wren/.var/app/firefox",
            listed(Some(Sandbox::Flatpak), 0)
        )]
    );
}

#[test]
fn a_known_installation_whose_install_kind_reads_no_existing_folder_yields_no_source() {
    let found = sources(
        [known(
            "Wolfsbane",
            "/snap/bin/firefox",
            Identifier::DesktopId("firefox_firefox.desktop"),
        )],
        &folders(),
    );

    assert_eq!(found, vec![]);
}

#[test]
fn an_unlisted_installation_becomes_one_source_with_its_family_its_familys_launch_and_folder() {
    let found = sources(
        [installation(
            "Thornbury",
            "/opt/thornbury/thornbury",
            Listing::Unlisted {
                family: Family::Chromium,
                data_dir: PathBuf::from("/srv/wren/.config/thornbury"),
            },
        )],
        &folders(),
    );

    assert_eq!(
        found,
        vec![source(
            "Thornbury",
            Family::Chromium,
            CHROMIUM,
            "/opt/thornbury/thornbury",
            "/srv/wren/.config/thornbury",
            Origin::Unlisted
        )]
    );
}

#[test]
fn an_installation_naming_an_id_the_table_does_not_hold_yields_no_source() {
    let directories = ReadingFolders(vec![(
        "quillmere",
        NATIVE,
        vec![PathBuf::from("/srv/wren/.quillmere")],
    )]);

    let found = sources(
        [installation(
            "Quillmere",
            "/opt/quillmere/quillmere",
            Listing::Known {
                id: "quillmere",
                through: NATIVE,
            },
        )],
        &directories,
    );

    assert_eq!(found, vec![]);
}

#[test]
fn sources_follow_the_order_of_their_installations() {
    let found = sources(
        [
            known("Wolfsbane Flatpak", "/usr/bin/flatpak", FLATPAK),
            installation(
                "Thornbury",
                "/opt/thornbury/thornbury",
                Listing::Unlisted {
                    family: Family::Chromium,
                    data_dir: PathBuf::from("/srv/wren/.config/thornbury"),
                },
            ),
        ],
        &folders(),
    );

    assert_eq!(
        found
            .iter()
            .map(|source| source.browser.as_str())
            .collect::<Vec<_>>(),
        ["Wolfsbane Flatpak", "Thornbury"]
    );
}

#[test]
fn a_known_installation_is_started_with_its_own_entrys_arguments() {
    let edge = Identifier::DesktopId("microsoft-edge.desktop");
    let directories = ReadingFolders(vec![(
        "edge",
        edge,
        vec![PathBuf::from("/srv/wren/.config/microsoft-edge")],
    )]);

    let found = sources(
        [installation(
            "Wolfsbane",
            "/opt/wolfsbane/wolfsbane",
            Listing::Known {
                id: "edge",
                through: edge,
            },
        )],
        &directories,
    );

    assert_eq!(
        found.iter().map(|source| source.launch).collect::<Vec<_>>(),
        [LaunchArguments {
            profile: ProfileSelector::Joined {
                prefix: "--profile-directory="
            },
            private_window: "--inprivate",
        }]
    );
}

#[test]
fn an_unlisted_firefox_family_installation_is_started_with_the_firefox_familys_arguments() {
    let found = sources(
        [installation(
            "Wolfsbane",
            "/opt/wolfsbane/wolfsbane",
            Listing::Unlisted {
                family: Family::Firefox,
                data_dir: PathBuf::from("/srv/wren/.wolfsbane"),
            },
        )],
        &folders(),
    );

    assert_eq!(
        found.iter().map(|source| source.launch).collect::<Vec<_>>(),
        [FIREFOX]
    );
}

#[test]
fn a_folder_of_an_install_kind_that_holds_several_is_placed_where_the_table_lists_it() {
    let through = Identifier::ExecutableName("librewolf");
    let directories = ReadingFolders(vec![(
        "librewolf",
        through,
        vec![
            PathBuf::from("/srv/wren/.librewolf"),
            PathBuf::from("/srv/wren/.config/librewolf/librewolf"),
        ],
    )]);

    let found = sources(
        [installation(
            "Wolfsbane",
            "/usr/bin/librewolf",
            Listing::Known {
                id: "librewolf",
                through,
            },
        )],
        &directories,
    );

    assert_eq!(
        found
            .into_iter()
            .map(|source| source.origin)
            .collect::<Vec<_>>(),
        [
            Origin::Listed {
                id: "librewolf",
                sandbox: None,
                place: 1
            },
            Origin::Listed {
                id: "librewolf",
                sandbox: None,
                place: 0
            },
        ]
    );
}

#[test]
fn a_snap_installation_carries_its_sandbox_in_its_origin() {
    let through = Identifier::DesktopId("firefox_firefox.desktop");
    let directories = ReadingFolders(vec![(
        "firefox",
        through,
        vec![PathBuf::from(
            "/srv/wren/snap/firefox/common/.mozilla/firefox",
        )],
    )]);

    let found = sources(
        [known("Wolfsbane", "/snap/bin/firefox", through)],
        &directories,
    );

    assert_eq!(
        found
            .into_iter()
            .map(|source| source.origin)
            .collect::<Vec<_>>(),
        [listed(Some(Sandbox::Snap), 0)]
    );
}
