use std::path::{Path, PathBuf};
use std::process::Command;

use browser_launcher_packager::launcher::ICON_SIZES;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

pub fn launcher_root(dir: &Path) -> PathBuf {
    let root = dir.join("root");
    for file in [
        "LICENSE",
        "brand/fonts/noto-sans/OFL.txt",
        "brand/avatars/chromium/LICENSE",
        "brand/avatars/firefox/LICENSE",
        "brand/logo.svg",
        "brand/icons/browser-launcher.ico",
    ] {
        copied(&repo().join(file), &root.join(file));
    }
    for size in ICON_SIZES {
        let name = format!("brand/icons/{size}.png");
        copied(&repo().join(&name), &root.join(&name));
    }
    root
}

pub fn output(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

pub fn one_ending(paths: &[PathBuf], suffix: &str) -> PathBuf {
    paths
        .iter()
        .find(|path| path.to_string_lossy().ends_with(suffix))
        .unwrap_or_else(|| panic!("no {suffix} in {paths:?}"))
        .clone()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn permissions(mode: u32) -> String {
    (0..9)
        .rev()
        .map(|bit| {
            if mode & (1 << bit) == 0 {
                '-'
            } else {
                char::from(b"xwr"[bit % 3])
            }
        })
        .collect()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn entries_with_modes(root: &Path) -> std::collections::BTreeSet<String> {
    use std::os::unix::fs::PermissionsExt;

    let mut found = std::collections::BTreeSet::new();
    let root_mode = std::fs::metadata(root).unwrap().permissions().mode();
    found.insert(format!("d{} ./", permissions(root_mode)));
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_string_lossy();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            let mode = permissions(metadata.permissions().mode());
            if metadata.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                found.insert(format!("l {relative} -> {}", target.display()));
            } else if metadata.is_dir() {
                found.insert(format!("d{mode} {relative}/"));
                folders.push(path);
            } else {
                found.insert(format!("-{mode} {relative}"));
            }
        }
    }
    found
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn files_with_modes(root: &Path) -> std::collections::BTreeSet<String> {
    entries_with_modes(root)
        .into_iter()
        .filter(|line| !line.starts_with('d'))
        .collect()
}

#[cfg(target_os = "macos")]
pub fn folders_with_modes(root: &Path) -> std::collections::BTreeSet<String> {
    entries_with_modes(root)
        .into_iter()
        .filter(|line| line.starts_with('d'))
        .collect()
}
