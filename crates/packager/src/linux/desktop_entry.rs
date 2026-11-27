use browser_launcher_core::identity::{APP_ID, PRODUCT, PROGRAM};

use crate::launcher::SUMMARY;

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
