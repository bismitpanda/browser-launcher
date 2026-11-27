use browser_launcher_core::identity::{BUNDLE_ID, PRODUCT, PROGRAM};
use plist::{Dictionary, Value};

use crate::launcher::{COPYRIGHT, VERSION};
use crate::macos::version::MacosVersion;

const URL_SCHEMES: [&str; 2] = ["http", "https"];

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn dictionary(entries: Vec<(&str, Value)>) -> Value {
    Value::Dictionary(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<Dictionary>(),
    )
}

#[must_use]
pub fn info_plist(minimum: &MacosVersion) -> Value {
    dictionary(vec![
        ("CFBundleDevelopmentRegion", text("en")),
        ("CFBundleDisplayName", text(PRODUCT)),
        ("CFBundleExecutable", text(PROGRAM)),
        ("CFBundleIconFile", text(PROGRAM)),
        ("CFBundleIdentifier", text(BUNDLE_ID)),
        ("CFBundleInfoDictionaryVersion", text("6.0")),
        ("CFBundleName", text(PRODUCT)),
        ("CFBundlePackageType", text("APPL")),
        ("CFBundleShortVersionString", text(VERSION)),
        (
            "CFBundleURLTypes",
            Value::Array(vec![dictionary(vec![
                ("CFBundleTypeRole", text("Viewer")),
                ("CFBundleURLName", text("Web site URL")),
                (
                    "CFBundleURLSchemes",
                    Value::Array(URL_SCHEMES.map(text).to_vec()),
                ),
            ])]),
        ),
        ("CFBundleVersion", text(VERSION)),
        ("LSMinimumSystemVersion", text(&minimum.to_string())),
        ("NSHighResolutionCapable", Value::Boolean(true)),
        ("NSHumanReadableCopyright", text(COPYRIGHT)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_property_list_names_the_oldest_macos_the_app_runs_on() {
        let minimum: MacosVersion = "12.3".parse().unwrap();
        let plist = info_plist(&minimum);
        assert_eq!(
            plist
                .as_dictionary()
                .and_then(|entries| entries.get("LSMinimumSystemVersion"))
                .and_then(Value::as_string),
            Some("12.3")
        );
    }
}
