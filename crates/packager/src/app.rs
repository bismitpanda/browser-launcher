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
pub const FONT_LICENSE: &str = "OFL-1.1";
pub const FONT_LICENSE_FILE: &str = "FONT-LICENSE-OFL.txt";
pub const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

const BRAND: &str = "brand";
const LOGO: &str = "logo.svg";
const ICONS: &str = "icons";
const FONT_LICENSE_SOURCE: [&str; 3] = ["fonts", "noto-sans", "OFL.txt"];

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
    pub fn font_license(&self) -> PathBuf {
        FONT_LICENSE_SOURCE
            .iter()
            .fold(self.root.join(BRAND), |path, part| path.join(part))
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
        let needed = [
            self.program.clone(),
            self.license(),
            self.font_license(),
            self.logo(),
        ]
        .into_iter()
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
    fn the_desktop_entry_starts_the_launcher_with_the_link_for_http_and_https_alone() {
        assert_eq!(
            desktop_entry(),
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Browser Launcher\n\
             Comment=Choose the browser profile a link opens in\n\
             Exec=browser-launcher %u\n\
             Icon=browser-launcher\n\
             Terminal=false\n\
             Categories=Network;WebBrowser;\n\
             MimeType=x-scheme-handler/http;x-scheme-handler/https;\n\
             StartupWMClass=browser-launcher\n"
        );
    }

    #[test]
    fn the_icons_are_the_rendered_sizes_beside_the_logo() {
        let app = AppFiles {
            program: PathBuf::from("/work/browser-launcher"),
            target_triple: String::new(),
            root: PathBuf::from("/repo"),
        };
        assert_eq!(app.logo(), Path::new("/repo/brand/logo.svg"));
        assert_eq!(app.icon(48), Path::new("/repo/brand/icons/48.png"));
        assert_eq!(app.license(), Path::new("/repo/LICENSE"));
    }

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
