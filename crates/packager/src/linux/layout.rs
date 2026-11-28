use std::path::{Path, PathBuf};

use browser_launcher_core::identity::{APP_ID, CLI_PROGRAM, PROGRAM};

use crate::launcher::{ICON_SIZES, LICENSE_FILE, LauncherFiles};
use crate::linux::desktop_entry::desktop_entry;
use crate::tools::{FILE_MODE, PROGRAM_MODE, ToolError, io_error, set_mode, write};

pub const DIR_MODE: u32 = 0o755;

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

#[must_use]
pub fn licence_dir() -> String {
    format!("/usr/share/licenses/{PROGRAM}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: String,
    pub mode: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Node<'a> {
    Directory(&'a str),
    File(&'a Item),
}

fn read(source: &Path, install: &str, mode: u32) -> Result<Item, ToolError> {
    Ok(Item {
        path: install.trim_start_matches('/').to_owned(),
        mode,
        bytes: std::fs::read(source).map_err(io_error(source))?,
    })
}

pub fn linux_tree(launcher: &LauncherFiles) -> Result<Vec<Item>, ToolError> {
    let mut tree = vec![
        read(&launcher.program, &program_path(), PROGRAM_MODE)?,
        read(&launcher.cli_program, &cli_program_path(), PROGRAM_MODE)?,
    ];
    for size in ICON_SIZES {
        tree.push(read(
            &launcher.icon(size),
            &format!("/usr/share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png"),
            FILE_MODE,
        )?);
    }
    tree.push(read(
        &launcher.logo(),
        &format!("/usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg"),
        FILE_MODE,
    )?);
    tree.push(Item {
        path: desktop_path().trim_start_matches('/').to_owned(),
        mode: FILE_MODE,
        bytes: desktop_entry().into_bytes(),
    });
    for (source, name) in
        std::iter::once((launcher.license(), LICENSE_FILE)).chain(launcher.notices())
    {
        tree.push(read(
            &source,
            &format!("{}/{name}", licence_dir()),
            FILE_MODE,
        )?);
    }
    Ok(tree)
}

fn components(path: &str) -> Vec<&str> {
    path.split('/').collect()
}

#[must_use]
pub fn walk(tree: &[Item]) -> Vec<Node<'_>> {
    let mut nodes: Vec<Node<'_>> = tree.iter().map(Node::File).collect();
    let mut directories: Vec<&str> = tree
        .iter()
        .flat_map(|item| {
            item.path
                .match_indices('/')
                .map(|(end, _)| &item.path[..end])
        })
        .collect();
    directories.sort_unstable();
    directories.dedup();
    nodes.extend(directories.into_iter().map(Node::Directory));
    nodes.sort_by(|a, b| components(a.path()).cmp(&components(b.path())));
    nodes
}

impl Node<'_> {
    #[must_use]
    pub const fn path(&self) -> &str {
        match self {
            Self::Directory(path) => path,
            Self::File(item) => item.path.as_str(),
        }
    }
}

#[must_use]
pub fn installed_size(tree: &[Item]) -> u64 {
    tree.iter().map(|item| item.bytes.len() as u64).sum()
}

fn place(root: &Path, path: &str) -> PathBuf {
    root.join(path)
}

pub fn stage_linux(launcher: &LauncherFiles, root: &Path) -> Result<(), ToolError> {
    for item in linux_tree(launcher)? {
        let placed = place(root, &item.path);
        write(&placed, &item.bytes)?;
        set_mode(&placed, item.mode)?;
    }
    set_dir_modes(root)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, size: usize) -> Item {
        Item {
            path: path.to_owned(),
            mode: FILE_MODE,
            bytes: vec![7; size],
        }
    }

    #[test]
    fn a_tree_installs_the_bytes_of_every_file_in_it() {
        assert_eq!(
            installed_size(&[item("a/one", 700), item("a/b/two", 1300)]),
            2000
        );
    }

    #[test]
    fn the_walk_names_each_directory_once_before_what_it_holds_in_byte_order() {
        let tree = [
            item("usr/share/icons/hicolor/scalable/apps/k.svg", 1),
            item("usr/bin/kestrel", 1),
            item("usr/share/icons/hicolor/16x16/apps/k.png", 1),
            item("usr/share/icons/hicolor/128x128/apps/k.png", 1),
            item("usr/bin-extra/tool", 1),
        ];
        assert_eq!(
            walk(&tree)
                .iter()
                .map(|node| match node {
                    Node::Directory(path) => format!("{path}/"),
                    Node::File(item) => item.path.clone(),
                })
                .collect::<Vec<_>>(),
            [
                "usr/",
                "usr/bin/",
                "usr/bin/kestrel",
                "usr/bin-extra/",
                "usr/bin-extra/tool",
                "usr/share/",
                "usr/share/icons/",
                "usr/share/icons/hicolor/",
                "usr/share/icons/hicolor/128x128/",
                "usr/share/icons/hicolor/128x128/apps/",
                "usr/share/icons/hicolor/128x128/apps/k.png",
                "usr/share/icons/hicolor/16x16/",
                "usr/share/icons/hicolor/16x16/apps/",
                "usr/share/icons/hicolor/16x16/apps/k.png",
                "usr/share/icons/hicolor/scalable/",
                "usr/share/icons/hicolor/scalable/apps/",
                "usr/share/icons/hicolor/scalable/apps/k.svg",
            ]
        );
    }
}
