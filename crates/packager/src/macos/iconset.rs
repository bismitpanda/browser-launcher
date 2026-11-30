use std::path::Path;
use std::process::Command;

use browser_launcher_core::identity::PROGRAM;

use crate::launcher::LauncherFiles;
use crate::tools::{FILE_MODE, ToolError, copy, fresh_dir, run, set_mode};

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

pub fn icns(launcher: &LauncherFiles, work: &Path, into: &Path) -> Result<(), ToolError> {
    let iconset = fresh_dir(&work.join(format!("{PROGRAM}.iconset")))?;
    for (name, size) in ICONSET {
        copy(&launcher.icon(size), &iconset.join(name), FILE_MODE)?;
    }
    run(Command::new("iconutil")
        .args(["-c", "icns", "-o"])
        .arg(into)
        .arg(&iconset))?;
    set_mode(into, FILE_MODE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::ICON_SIZES;

    #[test]
    fn every_image_of_the_iconset_is_a_rendered_size() {
        for (name, size) in ICONSET {
            assert!(ICON_SIZES.contains(&size), "{name}");
        }
    }
}
