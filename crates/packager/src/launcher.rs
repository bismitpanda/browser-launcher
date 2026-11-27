use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("{0} is missing, and every package is built from it")]
    Missing(PathBuf),
}

pub const PUBLISHER: &str = "Bismit Panda";
pub const COPYRIGHT: &str = "Copyright 2026 Bismit Panda";
pub const LICENSE: &str = env!("CARGO_PKG_LICENSE");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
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
        let needed = [self.program.clone(), self.license(), self.logo()]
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

    use super::*;

    fn files_with(root: &Path, files: &[&str]) -> LauncherFiles {
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        LauncherFiles {
            program: root.join("program"),
            target_triple: String::new(),
            root: root.to_owned(),
        }
    }

    const NEEDED_BEFORE_THE_ICONS: [&str; 6] = [
        "program",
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
            target_triple: String::new(),
            root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        };
        launcher.check().unwrap();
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
