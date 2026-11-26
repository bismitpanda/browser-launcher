use std::path::PathBuf;

use browser_launcher_core::identity::{APP_ID, PRODUCT, PROGRAM};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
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
pub struct AppFiles {
    pub program: PathBuf,
    pub target_triple: String,
    pub root: PathBuf,
}

impl AppFiles {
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

    pub fn check(&self) -> Result<(), AppError> {
        let needed = [self.program.clone(), self.license(), self.logo()]
            .into_iter()
            .chain(self.notices().into_iter().map(|(source, _)| source))
            .chain(ICON_SIZES.map(|size| self.icon(size)));
        for path in needed {
            if !path.is_file() {
                return Err(AppError::Missing(path));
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

#[must_use]
pub fn desktop_entry() -> String {
    [
        "[Desktop Entry]",
        "Type=Application",
        &format!("Name={PRODUCT}"),
        &format!("Comment={SUMMARY}"),
        &format!("Exec={PROGRAM} %u"),
        &format!("Icon={APP_ID}"),
        "Terminal=false",
        "Categories=Network;WebBrowser;",
        "MimeType=x-scheme-handler/http;x-scheme-handler/https;",
        &format!("StartupWMClass={APP_ID}"),
        "",
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn every_icon_size_is_rendered_in_the_repository() {
        let app = AppFiles {
            program: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
            target_triple: String::new(),
            root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        };
        app.check().unwrap();
    }

    #[test]
    fn a_missing_icon_is_named() {
        let root = tempfile::tempdir().unwrap();
        for file in [
            "program",
            "LICENSE",
            "brand/fonts/noto-sans/OFL.txt",
            "brand/avatars/chromium/LICENSE",
            "brand/avatars/firefox/LICENSE",
            "brand/logo.svg",
        ] {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let app = AppFiles {
            program: root.path().join("program"),
            target_triple: String::new(),
            root: root.path().to_owned(),
        };
        assert!(matches!(
            app.check(),
            Err(AppError::Missing(path)) if path == root.path().join("brand/icons/16.png")
        ));
    }
}
