use browser_launcher_core::identity::{BUNDLE_ID, PRODUCT, PROGRAM};
use plist::{Dictionary, Value};

use crate::launcher::{COPYRIGHT, VERSION};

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
pub fn info_plist() -> Value {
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
        ("NSHighResolutionCapable", Value::Boolean(true)),
        ("NSHumanReadableCopyright", text(COPYRIGHT)),
    ])
}
