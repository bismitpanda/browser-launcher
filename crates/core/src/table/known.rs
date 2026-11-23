use std::path::{Path, PathBuf};

use crate::table::entry::{
    BrowserEntry, Family, LaunchArguments, Linux, LinuxBase, Location, Macos, MacosBase,
    ProfileSelector, Windows, WindowsBase,
};

const CHROMIUM_PROFILE: ProfileSelector = ProfileSelector::Joined {
    prefix: "--profile-directory=",
};

const CHROMIUM_LAUNCH: LaunchArguments = LaunchArguments {
    profile: CHROMIUM_PROFILE,
    private_window: "--incognito",
};

const FIREFOX_LAUNCH: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Separate { flag: "--profile" },
    private_window: "--private-window",
};

const fn linux(base: LinuxBase, relative: &'static [&'static str]) -> Location<LinuxBase> {
    Location { base, relative }
}

const fn macos(base: MacosBase, relative: &'static [&'static str]) -> Location<MacosBase> {
    Location { base, relative }
}

const fn windows(base: WindowsBase, relative: &'static [&'static str]) -> Location<WindowsBase> {
    Location { base, relative }
}

const CHROME_APP: &[&str] = &["Google Chrome.app", "Contents", "MacOS", "Google Chrome"];

const CHROME_EXE: &[&str] = &["Google", "Chrome", "Application", "chrome.exe"];

static BROWSERS: [BrowserEntry; 9] = [
    BrowserEntry {
        id: "chrome",
        name: "Google Chrome",
        family: Family::Chromium,
        launch: CHROMIUM_LAUNCH,
        linux: Linux {
            data_dirs: &[linux(LinuxBase::XdgConfigHome, &["google-chrome"])],
            executables: &["google-chrome", "google-chrome-stable"],
            desktop_ids: &["google-chrome.desktop", "com.google.Chrome.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Google", "Chrome"])],
            executables: &[
                macos(MacosBase::Applications, CHROME_APP),
                macos(
                    MacosBase::Home,
                    &[
                        "Applications",
                        "Google Chrome.app",
                        "Contents",
                        "MacOS",
                        "Google Chrome",
                    ],
                ),
            ],
            bundle_ids: &["com.google.Chrome"],
        },
        windows: Windows {
            executable_name: Some("chrome.exe"),
            data_dirs: &[windows(
                WindowsBase::LocalAppData,
                &["Google", "Chrome", "User Data"],
            )],
            executables: &[
                windows(WindowsBase::ProgramFiles, CHROME_EXE),
                windows(WindowsBase::ProgramFilesX86, CHROME_EXE),
                windows(WindowsBase::LocalAppData, CHROME_EXE),
            ],
        },
    },
    BrowserEntry {
        id: "chromium",
        name: "Chromium",
        family: Family::Chromium,
        launch: CHROMIUM_LAUNCH,
        linux: Linux {
            data_dirs: &[
                linux(LinuxBase::XdgConfigHome, &["chromium"]),
                linux(LinuxBase::Home, &["snap", "chromium", "common", "chromium"]),
            ],
            executables: &["chromium", "chromium-browser"],
            desktop_ids: &[
                "chromium.desktop",
                "chromium-browser.desktop",
                "org.chromium.Chromium.desktop",
            ],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Chromium"])],
            executables: &[],
            bundle_ids: &["org.chromium.Chromium"],
        },
        windows: Windows {
            executable_name: Some("chrome.exe"),
            data_dirs: &[windows(
                WindowsBase::LocalAppData,
                &["Chromium", "User Data"],
            )],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "brave",
        name: "Brave",
        family: Family::Chromium,
        launch: CHROMIUM_LAUNCH,
        linux: Linux {
            data_dirs: &[linux(
                LinuxBase::XdgConfigHome,
                &["BraveSoftware", "Brave-Browser"],
            )],
            executables: &["brave-browser"],
            desktop_ids: &["brave-browser.desktop", "com.brave.Browser.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(
                MacosBase::ApplicationSupport,
                &["BraveSoftware", "Brave-Browser"],
            )],
            executables: &[],
            bundle_ids: &["com.brave.Browser"],
        },
        windows: Windows {
            executable_name: Some("brave.exe"),
            data_dirs: &[windows(
                WindowsBase::LocalAppData,
                &["BraveSoftware", "Brave-Browser", "User Data"],
            )],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "edge",
        name: "Microsoft Edge",
        family: Family::Chromium,
        launch: LaunchArguments {
            private_window: "--inprivate",
            ..CHROMIUM_LAUNCH
        },
        linux: Linux {
            data_dirs: &[linux(LinuxBase::XdgConfigHome, &["microsoft-edge"])],
            executables: &["microsoft-edge"],
            desktop_ids: &["microsoft-edge.desktop", "com.microsoft.Edge.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Microsoft Edge"])],
            executables: &[],
            bundle_ids: &["com.microsoft.edgemac"],
        },
        windows: Windows {
            executable_name: Some("msedge.exe"),
            data_dirs: &[windows(
                WindowsBase::LocalAppData,
                &["Microsoft", "Edge", "User Data"],
            )],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "vivaldi",
        name: "Vivaldi",
        family: Family::Chromium,
        launch: CHROMIUM_LAUNCH,
        linux: Linux {
            data_dirs: &[linux(LinuxBase::XdgConfigHome, &["vivaldi"])],
            executables: &["vivaldi-stable"],
            desktop_ids: &["vivaldi-stable.desktop", "com.vivaldi.Vivaldi.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Vivaldi"])],
            executables: &[],
            bundle_ids: &["com.vivaldi.Vivaldi"],
        },
        windows: Windows {
            executable_name: Some("vivaldi.exe"),
            data_dirs: &[windows(
                WindowsBase::LocalAppData,
                &["Vivaldi", "User Data"],
            )],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "firefox",
        name: "Firefox",
        family: Family::Firefox,
        launch: FIREFOX_LAUNCH,
        linux: Linux {
            data_dirs: &[
                linux(LinuxBase::Home, &[".mozilla", "firefox"]),
                linux(
                    LinuxBase::Home,
                    &["snap", "firefox", "common", ".mozilla", "firefox"],
                ),
                linux(
                    LinuxBase::Home,
                    &[".var", "app", "org.mozilla.firefox", ".mozilla", "firefox"],
                ),
            ],
            executables: &["firefox", "firefox-esr"],
            desktop_ids: &[
                "firefox.desktop",
                "firefox-esr.desktop",
                "org.mozilla.firefox.desktop",
                "firefox_firefox.desktop",
            ],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Firefox"])],
            executables: &[],
            bundle_ids: &["org.mozilla.firefox"],
        },
        windows: Windows {
            executable_name: Some("firefox.exe"),
            data_dirs: &[windows(
                WindowsBase::RoamingAppData,
                &["Mozilla", "Firefox"],
            )],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "zen",
        name: "Zen",
        family: Family::Firefox,
        launch: FIREFOX_LAUNCH,
        linux: Linux {
            data_dirs: &[linux(LinuxBase::Home, &[".zen"])],
            executables: &["zen"],
            desktop_ids: &["zen.desktop", "app.zen_browser.zen.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Zen"])],
            executables: &[macos(
                MacosBase::Applications,
                &["Zen.app", "Contents", "MacOS", "zen"],
            )],
            bundle_ids: &["app.zen-browser.zen"],
        },
        windows: Windows {
            executable_name: Some("zen.exe"),
            data_dirs: &[],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "librewolf",
        name: "LibreWolf",
        family: Family::Firefox,
        launch: FIREFOX_LAUNCH,
        linux: Linux {
            data_dirs: &[
                linux(LinuxBase::XdgConfigHome, &["librewolf", "librewolf"]),
                linux(LinuxBase::Home, &[".librewolf"]),
            ],
            executables: &["librewolf"],
            desktop_ids: &["librewolf.desktop", "io.gitlab.librewolf-community.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["LibreWolf"])],
            executables: &[macos(
                MacosBase::Applications,
                &["LibreWolf.app", "Contents", "MacOS", "librewolf"],
            )],
            bundle_ids: &[
                "io.gitlab.librewolf-community.librewolf",
                "net.librewolf.librewolf",
            ],
        },
        windows: Windows {
            executable_name: Some("librewolf.exe"),
            data_dirs: &[],
            executables: &[],
        },
    },
    BrowserEntry {
        id: "floorp",
        name: "Floorp",
        family: Family::Firefox,
        launch: FIREFOX_LAUNCH,
        linux: Linux {
            data_dirs: &[],
            executables: &["floorp"],
            desktop_ids: &["floorp.desktop", "one.ablaze.floorp.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Floorp"])],
            executables: &[],
            bundle_ids: &[],
        },
        windows: Windows {
            executable_name: Some("floorp.exe"),
            data_dirs: &[],
            executables: &[],
        },
    },
];

#[must_use]
pub fn browsers() -> &'static [BrowserEntry] {
    &BROWSERS
}

#[must_use]
pub fn browser(id: &str) -> Option<&'static BrowserEntry> {
    BROWSERS.iter().find(|entry| entry.id == id)
}

#[must_use]
pub fn browser_for_desktop_id(desktop_id: &str) -> Option<(&'static BrowserEntry, &'static str)> {
    held_by(|entry| entry.linux.desktop_ids, |held| *held == desktop_id).next()
}

#[must_use]
pub fn browser_for_bundle_id(bundle_id: &str) -> Option<(&'static BrowserEntry, &'static str)> {
    held_by(
        |entry| entry.macos.bundle_ids,
        |held| held.eq_ignore_ascii_case(bundle_id),
    )
    .next()
}

#[must_use]
pub fn browser_for_windows_executable_name(
    file_name: &str,
) -> Option<(&'static BrowserEntry, &'static str)> {
    let mut claiming = held_by(
        |entry| entry.windows.executable_name.as_slice(),
        |held| held.eq_ignore_ascii_case(file_name),
    );
    let claim = claiming.next()?;
    claiming.next().is_none().then_some(claim)
}

pub fn browser_at<Base: Copy + 'static>(
    executable: &Path,
    locations: impl Fn(&'static BrowserEntry) -> &'static [Location<Base>],
    base_path: impl Fn(Base) -> Option<PathBuf>,
    same_path: impl Fn(&Path, &Path) -> bool,
) -> Option<(&'static BrowserEntry, Location<Base>)> {
    held_by(locations, |location| {
        location
            .path(&base_path)
            .is_some_and(|path| same_path(&path, executable))
    })
    .next()
}

fn held_by<Identifier: Copy + 'static>(
    held: impl Fn(&'static BrowserEntry) -> &'static [Identifier],
    matches: impl Fn(&Identifier) -> bool,
) -> impl Iterator<Item = (&'static BrowserEntry, Identifier)> {
    BROWSERS
        .iter()
        .flat_map(move |entry| {
            held(entry)
                .iter()
                .map(move |identifier| (entry, *identifier))
        })
        .filter(move |(_, identifier)| matches(identifier))
}
