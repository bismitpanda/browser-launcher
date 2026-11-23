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
            desktop_ids: &["google-chrome.desktop"],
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
            desktop_ids: &["chromium.desktop", "chromium-browser.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Chromium"])],
            executables: &[],
            bundle_ids: &["org.chromium.Chromium"],
        },
        windows: Windows {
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
            desktop_ids: &["brave-browser.desktop"],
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
            desktop_ids: &["microsoft-edge.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Microsoft Edge"])],
            executables: &[],
            bundle_ids: &["com.microsoft.edgemac"],
        },
        windows: Windows {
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
            desktop_ids: &["vivaldi-stable.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Vivaldi"])],
            executables: &[],
            bundle_ids: &["com.vivaldi.Vivaldi"],
        },
        windows: Windows {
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
            desktop_ids: &["firefox.desktop", "firefox-esr.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Firefox"])],
            executables: &[],
            bundle_ids: &["org.mozilla.firefox"],
        },
        windows: Windows {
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
            desktop_ids: &["zen.desktop"],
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
            desktop_ids: &["librewolf.desktop"],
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
            desktop_ids: &["floorp.desktop"],
        },
        macos: Macos {
            data_dirs: &[macos(MacosBase::ApplicationSupport, &["Floorp"])],
            executables: &[],
            bundle_ids: &[],
        },
        windows: Windows {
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
pub fn browser_for_desktop_id(desktop_id: &str) -> Option<&'static BrowserEntry> {
    BROWSERS
        .iter()
        .find(|entry| entry.linux.desktop_ids.contains(&desktop_id))
}

#[must_use]
pub fn browser_for_bundle_id(bundle_id: &str) -> Option<&'static BrowserEntry> {
    BROWSERS.iter().find(|entry| {
        entry
            .macos
            .bundle_ids
            .iter()
            .any(|held| held.eq_ignore_ascii_case(bundle_id))
    })
}
