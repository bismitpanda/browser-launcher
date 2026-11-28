use std::path::{Path, PathBuf};

use browser_launcher_core::identity::{APP_ID, CLI_PROGRAM, PROGRAM};

use crate::launcher::{ICON_SIZES, LICENSE_FILE, LauncherFiles};
use crate::linux::desktop_entry::desktop_entry;
use crate::tools::{FILE_MODE, PROGRAM_MODE, ToolError, copy, io_error, set_mode, write};

const DIR_MODE: u32 = 0o755;

#[must_use]
pub fn program_path() -> String {
    format!("/usr/bin/{PROGRAM}")
}

#[must_use]
pub fn cli_program_path() -> String {
    format!("/usr/bin/{CLI_PROGRAM}")
}

#[must_use]
pub fn desktop_path() -> String {
    format!("/usr/share/applications/{APP_ID}.desktop")
}

fn licence_dir() -> String {
    format!("/usr/share/licenses/{PROGRAM}")
}

fn place(root: &Path, install: &str) -> PathBuf {
    root.join(install.trim_start_matches('/'))
}

pub fn stage_linux(launcher: &LauncherFiles, root: &Path) -> Result<Vec<String>, ToolError> {
    let mut owned = Vec::new();
    let mut put = |source: &Path, install: String, mode: u32| {
        copy(source, &place(root, &install), mode)?;
        owned.push(install);
        Ok::<(), ToolError>(())
    };
    put(&launcher.program, program_path(), PROGRAM_MODE)?;
    put(&launcher.cli_program, cli_program_path(), PROGRAM_MODE)?;
    for size in ICON_SIZES {
        put(
            &launcher.icon(size),
            format!("/usr/share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png"),
            FILE_MODE,
        )?;
    }
    put(
        &launcher.logo(),
        format!("/usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg"),
        FILE_MODE,
    )?;
    let desktop = desktop_path();
    write(&place(root, &desktop), desktop_entry())?;
    set_mode(&place(root, &desktop), FILE_MODE)?;
    owned.push(desktop);
    for (source, name) in
        std::iter::once((launcher.license(), LICENSE_FILE)).chain(launcher.notices())
    {
        copy(
            &source,
            &place(root, &format!("{}/{name}", licence_dir())),
            FILE_MODE,
        )?;
    }
    owned.push(licence_dir());
    set_dir_modes(root)?;
    Ok(owned)
}

fn set_dir_modes(dir: &Path) -> Result<(), ToolError> {
    set_mode(dir, DIR_MODE)?;
    for entry in std::fs::read_dir(dir).map_err(io_error(dir))? {
        let path = entry.map_err(io_error(dir))?.path();
        if path.is_dir() {
            set_dir_modes(&path)?;
        }
    }
    Ok(())
}

pub fn tree_size(path: &Path) -> Result<u64, ToolError> {
    let meta = std::fs::symlink_metadata(path).map_err(io_error(path))?;
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    let mut total = 0;
    for entry in std::fs::read_dir(path).map_err(io_error(path))? {
        let entry = entry.map_err(io_error(path))?;
        total += tree_size(&entry.path())?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_measures_the_bytes_of_every_file_under_it() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("a/b")).unwrap();
        std::fs::write(root.path().join("a/one"), [0; 700]).unwrap();
        std::fs::write(root.path().join("a/b/two"), [0; 1300]).unwrap();

        assert_eq!(tree_size(root.path()).unwrap(), 2000);
    }
}
