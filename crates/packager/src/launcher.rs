use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use browser_launcher_core::launch::{Link, LinkError};

#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("{0} is missing, and every package is built from it")]
    Missing(PathBuf),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PackagerFormError {
    #[error(
        "{0:?} is not a name followed by an address in angle brackets, as in \"Name <name@example.org>\""
    )]
    NotNameAndAddress(String),
    #[error("{0:?} gives an address but no name before it")]
    NoName(String),
    #[error("{0:?} is not an email address")]
    NotAnAddress(String),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UrlError {
    #[error("{0:?} holds a space or a line break, and a web address is one unbroken line")]
    NotOneLine(String),
    #[error(transparent)]
    NotWeb(#[from] LinkError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectUrl(Link);

impl ProjectUrl {
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl FromStr for ProjectUrl {
    type Err = UrlError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.contains(|letter: char| letter.is_whitespace() || letter.is_control()) {
            return Err(UrlError::NotOneLine(text.to_owned()));
        }
        Ok(Self(text.parse()?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packager {
    name: String,
    address: String,
}

impl FromStr for Packager {
    type Err = PackagerFormError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let not_both = || PackagerFormError::NotNameAndAddress(text.to_owned());
        let (name, rest) = text.trim().split_once('<').ok_or_else(not_both)?;
        let address = rest.strip_suffix('>').ok_or_else(not_both)?;
        if name.contains('>') || address.contains(['<', '>']) {
            return Err(not_both());
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(PackagerFormError::NoName(text.to_owned()));
        }
        let well_formed = address
            .split_once('@')
            .is_some_and(|(user, host)| !user.is_empty() && !host.is_empty())
            && !address.contains(char::is_whitespace);
        if !well_formed {
            return Err(PackagerFormError::NotAnAddress(address.to_owned()));
        }
        Ok(Self {
            name: name.split_whitespace().collect::<Vec<_>>().join(" "),
            address: address.to_owned(),
        })
    }
}

impl fmt::Display for Packager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} <{}>", self.name, self.address)
    }
}

pub const PUBLISHER: &str = "Bismit Panda";
pub const COPYRIGHT: &str = "Copyright 2026 Bismit Panda";
pub const LICENSE: &str = env!("CARGO_PKG_LICENSE");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const URL: &str = env!("CARGO_PKG_REPOSITORY");
pub const SUMMARY: &str = "Choose the browser profile a link opens in";
pub const DESCRIPTION: &str = "Browser Launcher shows the profiles of every browser on the computer in one grid, with search, folders and pins, and starts the chosen browser in the chosen profile. Chosen as the default browser, it asks which profile each link opens in.";
pub const LICENSE_FILE: &str = "LICENSE";
pub const WINDOWS_ICON: &str = "browser-launcher.ico";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice {
    pub licence: &'static str,
    pub file: &'static str,
    pub define: &'static str,
    source: [&'static str; 3],
}

pub const NOTICES: [Notice; 3] = [
    Notice {
        licence: "OFL-1.1",
        file: "FONT-LICENSE-OFL.txt",
        define: "FONT_LICENSE_NAME",
        source: ["fonts", "noto-sans", "OFL.txt"],
    },
    Notice {
        licence: "BSD-3-Clause",
        file: "CHROMIUM-LICENSE-BSD.txt",
        define: "CHROMIUM_LICENSE_NAME",
        source: ["avatars", "chromium", "LICENSE"],
    },
    Notice {
        licence: "MPL-2.0",
        file: "MOZILLA-LICENSE-MPL.txt",
        define: "MOZILLA_LICENSE_NAME",
        source: ["avatars", "firefox", "LICENSE"],
    },
];
pub const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

const BRAND: &str = "brand";
const LOGO: &str = "logo.svg";
const ICONS: &str = "icons";

#[derive(Debug, Clone)]
pub struct LauncherFiles {
    pub program: PathBuf,
    pub cli_program: PathBuf,
    pub target_triple: String,
    pub root: PathBuf,
}

impl LauncherFiles {
    #[must_use]
    pub fn license(&self) -> PathBuf {
        self.root.join(LICENSE_FILE)
    }

    #[must_use]
    pub fn notice(&self, notice: &Notice) -> PathBuf {
        notice
            .source
            .iter()
            .fold(self.root.join(BRAND), |path, part| path.join(part))
    }

    #[must_use]
    pub fn notices(&self) -> Vec<(PathBuf, &'static str)> {
        NOTICES
            .iter()
            .map(|notice| (self.notice(notice), notice.file))
            .collect()
    }

    #[must_use]
    pub fn logo(&self) -> PathBuf {
        self.root.join(BRAND).join(LOGO)
    }

    #[must_use]
    pub fn icon(&self, size: u32) -> PathBuf {
        self.root
            .join(BRAND)
            .join(ICONS)
            .join(format!("{size}.png"))
    }

    #[must_use]
    pub fn windows_icon(&self) -> PathBuf {
        self.root.join(BRAND).join(ICONS).join(WINDOWS_ICON)
    }

    pub fn check(&self) -> Result<(), LauncherError> {
        let needed = [
            self.program.clone(),
            self.cli_program.clone(),
            self.license(),
            self.logo(),
        ]
        .into_iter()
        .chain(self.notices().into_iter().map(|(source, _)| source))
        .chain(ICON_SIZES.map(|size| self.icon(size)))
        .chain([self.windows_icon()]);
        for path in needed {
            if !path.is_file() {
                return Err(LauncherError::Missing(path));
            }
        }
        Ok(())
    }
}

#[must_use]
pub fn licences() -> Vec<&'static str> {
    std::iter::once(LICENSE)
        .chain(NOTICES.iter().map(|notice| notice.licence))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_packager_reads_back_from_the_form_it_is_written_in(
            name in "[A-Za-z][A-Za-z .'-]{0,20}[A-Za-z]",
            user in "[a-z0-9._+-]{1,12}",
            host in "[a-z0-9-]{1,12}\\.[a-z]{2,6}",
        ) {
            let text = format!("{name} <{user}@{host}>");
            let packager: Packager = text.parse().unwrap();
            prop_assert_eq!(&packager.address, &format!("{user}@{host}"));
            prop_assert_eq!(packager.to_string().parse::<Packager>().unwrap(), packager);
        }
    }

    #[test]
    fn a_packager_is_written_as_the_name_then_the_address_in_angle_brackets() {
        let packager: Packager = "  Wren   Halloway <wren@kestrel.example>  "
            .parse()
            .unwrap();
        assert_eq!(packager.to_string(), "Wren Halloway <wren@kestrel.example>");
    }

    #[test]
    fn a_packager_with_no_address_is_refused() {
        assert_eq!(
            "Wren Halloway".parse::<Packager>(),
            Err(PackagerFormError::NotNameAndAddress(
                "Wren Halloway".to_owned()
            ))
        );
    }

    #[test]
    fn a_packager_with_no_name_is_refused() {
        assert_eq!(
            " <wren@kestrel.example>".parse::<Packager>(),
            Err(PackagerFormError::NoName(
                " <wren@kestrel.example>".to_owned()
            ))
        );
    }

    #[test]
    fn a_packager_whose_address_is_not_an_email_address_is_refused() {
        assert_eq!(
            "Wren Halloway <kestrel.example>".parse::<Packager>(),
            Err(PackagerFormError::NotAnAddress(
                "kestrel.example".to_owned()
            ))
        );
    }

    #[test]
    fn a_packager_whose_name_holds_a_closing_bracket_is_refused() {
        assert_eq!(
            "Wren > Halloway <wren@kestrel.example>".parse::<Packager>(),
            Err(PackagerFormError::NotNameAndAddress(
                "Wren > Halloway <wren@kestrel.example>".to_owned()
            ))
        );
    }

    #[test]
    fn a_packager_with_text_after_the_address_is_refused() {
        assert!(matches!(
            "Wren <wren@kestrel.example> Halloway".parse::<Packager>(),
            Err(PackagerFormError::NotNameAndAddress(_))
        ));
    }

    #[test]
    fn a_url_holding_a_line_break_is_refused_before_it_is_read() {
        assert_eq!(
            "https://kestrel.example\nEssential: yes".parse::<ProjectUrl>(),
            Err(UrlError::NotOneLine(
                "https://kestrel.example\nEssential: yes".to_owned()
            ))
        );
    }

    #[test]
    fn a_url_with_another_scheme_is_refused() {
        assert!(matches!(
            "ftp://kestrel.example/launcher".parse::<ProjectUrl>(),
            Err(UrlError::NotWeb(LinkError::NotWeb { scheme, .. })) if scheme == "ftp"
        ));
    }

    #[test]
    fn an_empty_url_is_refused() {
        assert!(matches!(
            "".parse::<ProjectUrl>(),
            Err(UrlError::NotWeb(LinkError::NotAUrl { .. }))
        ));
    }

    #[test]
    fn a_quote_in_a_url_is_written_escaped() {
        assert_eq!(
            "https://kestrel.example/a\"b?c=\"d\""
                .parse::<ProjectUrl>()
                .unwrap()
                .as_str(),
            "https://kestrel.example/a%22b?c=%22d%22"
        );
    }

    #[test]
    fn the_project_url_is_the_repository_the_workspace_names() {
        assert_eq!(URL, "https://github.com/bismitpanda/browser-launcher");
    }

    fn files_with(root: &Path, files: &[&str]) -> LauncherFiles {
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        LauncherFiles {
            program: root.join("program"),
            cli_program: root.join("cli-program"),
            target_triple: String::new(),
            root: root.to_owned(),
        }
    }

    const NEEDED_BEFORE_THE_ICONS: [&str; 7] = [
        "program",
        "cli-program",
        "LICENSE",
        "brand/fonts/noto-sans/OFL.txt",
        "brand/avatars/chromium/LICENSE",
        "brand/avatars/firefox/LICENSE",
        "brand/logo.svg",
    ];

    #[test]
    fn every_icon_size_is_rendered_in_the_repository() {
        let launcher = LauncherFiles {
            program: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
            cli_program: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
            target_triple: String::new(),
            root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        };
        launcher.check().unwrap();
    }

    #[test]
    fn a_missing_command_line_program_is_named() {
        let root = tempfile::tempdir().unwrap();
        let files: Vec<&str> = NEEDED_BEFORE_THE_ICONS
            .into_iter()
            .filter(|file| *file != "cli-program")
            .collect();
        let launcher = files_with(root.path(), &files);
        assert!(matches!(
            launcher.check(),
            Err(LauncherError::Missing(path)) if path == root.path().join("cli-program")
        ));
    }

    #[test]
    fn a_missing_icon_is_named() {
        let root = tempfile::tempdir().unwrap();
        let launcher = files_with(root.path(), &NEEDED_BEFORE_THE_ICONS);
        assert!(matches!(
            launcher.check(),
            Err(LauncherError::Missing(path)) if path == root.path().join("brand/icons/16.png")
        ));
    }

    #[test]
    fn a_missing_windows_icon_file_is_named() {
        let root = tempfile::tempdir().unwrap();
        let rendered = ICON_SIZES.map(|size| format!("brand/icons/{size}.png"));
        let files: Vec<&str> = NEEDED_BEFORE_THE_ICONS
            .into_iter()
            .chain(rendered.iter().map(String::as_str))
            .collect();
        let launcher = files_with(root.path(), &files);
        assert!(matches!(
            launcher.check(),
            Err(LauncherError::Missing(path))
                if path == root.path().join("brand/icons/browser-launcher.ico")
        ));
    }
}
