use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_core::identity::{BUNDLE_ID, PRODUCT, PROGRAM};
use plist::{Dictionary, Value};

use crate::app::{AppFiles, COPYRIGHT, FONT_LICENSE_FILE, LICENSE_FILE, VERSION};
use crate::layout::{FILE_MODE, PROGRAM_MODE};
use crate::target::Target;
use crate::tools::{ToolError, copy, fresh_dir, io_error, remove_dir, run, symlink, write};

#[derive(Debug, thiserror::Error)]
pub enum MacosError {
    #[error("{path} cannot be written: {source}")]
    InfoPlist { path: PathBuf, source: plist::Error },
    #[error(transparent)]
    Tool(#[from] ToolError),
}

pub const ICONSET: [(&str, u32); 9] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
];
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

fn icns(app: &AppFiles, work: &Path, into: &Path) -> Result<(), ToolError> {
    let iconset = fresh_dir(&work.join(format!("{PROGRAM}.iconset")))?;
    for (name, size) in ICONSET {
        copy(&app.icon(size), &iconset.join(name), FILE_MODE)?;
    }
    run(Command::new("iconutil")
        .args(["-c", "icns", "-o"])
        .arg(into)
        .arg(&iconset))
}

fn codesign(path: &Path) -> Result<(), ToolError> {
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(path))
}

pub fn build_app(app: &AppFiles, out: &Path) -> Result<PathBuf, MacosError> {
    let work = fresh_dir(&out.join(".app"))?;
    let bundle = out.join(format!("{PRODUCT}.app"));
    if bundle.exists() {
        std::fs::remove_dir_all(&bundle).map_err(io_error(&bundle))?;
    }
    let contents = bundle.join("Contents");
    let resources = contents.join("Resources");
    copy(
        &app.program,
        &contents.join("MacOS").join(PROGRAM),
        PROGRAM_MODE,
    )?;
    copy(&app.license(), &resources.join(LICENSE_FILE), FILE_MODE)?;
    copy(
        &app.font_license(),
        &resources.join(FONT_LICENSE_FILE),
        FILE_MODE,
    )?;
    icns(app, &work, &resources.join(format!("{PROGRAM}.icns")))?;
    let info = contents.join("Info.plist");
    info_plist()
        .to_file_xml(&info)
        .map_err(|source| MacosError::InfoPlist { path: info, source })?;
    write(&contents.join("PkgInfo"), "APPL????")?;
    codesign(&bundle)?;
    remove_dir(&work)?;
    Ok(bundle)
}

pub fn build_dmg(bundle: &Path, target: &Target, out: &Path) -> Result<PathBuf, ToolError> {
    let work = fresh_dir(&out.join(".dmg"))?;
    run(Command::new("ditto")
        .arg(bundle)
        .arg(work.join(format!("{PRODUCT}.app"))))?;
    symlink("/Applications", &work.join("Applications"))?;
    let made = out.join(format!("{PROGRAM}_{VERSION}_{}.dmg", target.arch));
    run(Command::new("hdiutil")
        .args(["create", "-volname", PRODUCT, "-srcfolder"])
        .arg(&work)
        .args(["-ov", "-format", "UDZO"])
        .arg(&made))?;
    remove_dir(&work)?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ICON_SIZES;

    #[test]
    fn the_info_list_declares_the_web_schemes_and_no_document_type() {
        let mut written = Vec::new();
        info_plist().to_writer_xml(&mut written).unwrap();
        let expected = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>Browser Launcher</string>
  <key>CFBundleExecutable</key><string>browser-launcher</string>
  <key>CFBundleIconFile</key><string>browser-launcher</string>
  <key>CFBundleIdentifier</key><string>com.panda.browserlauncher</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Browser Launcher</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleTypeRole</key><string>Viewer</string>
    <key>CFBundleURLName</key><string>Web site URL</string>
    <key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array>
  </dict></array>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>Copyright 2026 Bismit Panda</string>
</dict></plist>
"#,
            version = env!("CARGO_PKG_VERSION")
        );

        assert_eq!(
            Value::from_reader_xml(written.as_slice()).unwrap(),
            Value::from_reader_xml(expected.as_bytes()).unwrap()
        );
    }

    #[test]
    fn every_image_of_the_iconset_is_a_rendered_size() {
        for (name, size) in ICONSET {
            assert!(ICON_SIZES.contains(&size), "{name}");
        }
    }
}
