use std::path::{Path, PathBuf};
use std::process::Command;

pub const PROGRAM_MODE: u32 = 0o755;
pub const FILE_MODE: u32 = 0o644;
pub const DIR_MODE: u32 = 0o755;

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("{tool} cannot be started, because it is not on the PATH or cannot be run: {source}")]
    NotStarted {
        tool: String,
        source: std::io::Error,
    },
    #[error("{tool} failed ({status}){}", if output.is_empty() { String::new() } else { format!(":\n{output}") })]
    Failed {
        tool: String,
        status: String,
        output: String,
    },
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} cannot be made: links are made only on Linux and macOS")]
    NoLinks(PathBuf),
}

pub fn io_error(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> ToolError {
    let path = path.into();
    move |source| ToolError::Io { path, source }
}

fn tool_name(command: &Command) -> String {
    command.get_program().to_string_lossy().into_owned()
}

pub fn output(command: &mut Command) -> Result<String, ToolError> {
    let tool = tool_name(command);
    let done = command.output().map_err(|source| ToolError::NotStarted {
        tool: tool.clone(),
        source,
    })?;
    if !done.status.success() {
        let mut text = String::from_utf8_lossy(&done.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&done.stderr));
        return Err(ToolError::Failed {
            tool,
            status: done.status.to_string(),
            output: text.trim().to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

pub fn run(command: &mut Command) -> Result<(), ToolError> {
    output(command).map(|_| ())
}

#[cfg(windows)]
fn shell(line: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    command.arg("/C").raw_arg(line);
    command
}

#[cfg(not(windows))]
fn shell(line: &str) -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(line);
    command
}

pub fn sign_with(command: &str, file: &Path) -> Result<(), ToolError> {
    run(&mut shell(
        &command.replace("%1", &file.display().to_string()),
    ))
}

pub fn build_into<E: From<ToolError>>(
    made: &Path,
    work: &Path,
    build: impl FnOnce(&Path) -> Result<(), E>,
) -> Result<(), E> {
    if made.exists() {
        std::fs::remove_file(made).map_err(io_error(made))?;
    }
    fresh_dir(work)?;
    let staged = work.join(made.file_name().unwrap_or_default());
    let outcome = build(&staged).and_then(|()| {
        std::fs::rename(&staged, made)
            .map_err(io_error(&staged))
            .map_err(E::from)
    });
    remove_dir(work)?;
    outcome
}

pub fn fresh_dir(path: &Path) -> Result<PathBuf, ToolError> {
    if path.exists() {
        std::fs::remove_dir_all(path).map_err(io_error(path))?;
    }
    std::fs::create_dir_all(path).map_err(io_error(path))?;
    Ok(path.to_owned())
}

pub fn remove_dir(path: &Path) -> Result<(), ToolError> {
    std::fs::remove_dir_all(path).map_err(io_error(path))
}

pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), ToolError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    std::fs::write(path, contents).map_err(io_error(path))
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> Result<(), ToolError> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(io_error(path))
}

#[cfg(not(unix))]
pub const fn set_mode(_path: &Path, _mode: u32) -> Result<(), ToolError> {
    Ok(())
}

pub fn set_dir_modes(dir: &Path) -> Result<(), ToolError> {
    set_mode(dir, DIR_MODE)?;
    for entry in std::fs::read_dir(dir).map_err(io_error(dir))? {
        let entry = entry.map_err(io_error(dir))?;
        if entry.file_type().map_err(io_error(entry.path()))?.is_dir() {
            set_dir_modes(&entry.path())?;
        }
    }
    Ok(())
}

pub fn copy(from: &Path, to: &Path, mode: u32) -> Result<(), ToolError> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    std::fs::copy(from, to).map_err(io_error(from))?;
    set_mode(to, mode)
}

#[cfg(unix)]
pub fn symlink(target: &str, link: &Path) -> Result<(), ToolError> {
    std::os::unix::fs::symlink(target, link).map_err(io_error(link))
}

#[cfg(not(unix))]
pub fn symlink(_target: &str, link: &Path) -> Result<(), ToolError> {
    Err(ToolError::NoLinks(link.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_built_in_a_fresh_work_folder_is_moved_to_where_it_was_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join(".work");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("left-over"), "an earlier run").unwrap();
        let made = dir.path().join("kestrel-setup.exe");

        build_into::<ToolError>(&made, &work, |staged| {
            assert!(!work.join("left-over").exists());
            write(staged, "signed")
        })
        .unwrap();

        assert_eq!(std::fs::read_to_string(&made).unwrap(), "signed");
        assert!(!work.exists());
    }

    #[test]
    fn a_failed_build_leaves_no_package_and_no_work_folder_and_drops_an_earlier_package() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join(".work");
        let made = dir.path().join("kestrel-setup.exe");
        std::fs::write(&made, "an earlier installer").unwrap();

        let failed = build_into(&made, &work, |staged| {
            write(staged, "unsigned")?;
            Err(ToolError::NoLinks(staged.to_owned()))
        });

        assert!(matches!(failed, Err(ToolError::NoLinks(_))));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn folder_modes_are_set_through_the_tree_and_never_through_a_link_to_a_folder_outside_it() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("tree");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(tree.join("Contents/MacOS")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        for folder in [
            &tree,
            &tree.join("Contents"),
            &tree.join("Contents/MacOS"),
            &outside,
        ] {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        std::os::unix::fs::symlink(&outside, tree.join("Applications")).unwrap();

        set_dir_modes(&tree).unwrap();

        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(
            [
                &tree,
                &tree.join("Contents"),
                &tree.join("Contents/MacOS"),
                &outside
            ]
            .map(|path| mode(path)),
            [0o755, 0o755, 0o755, 0o700]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_signing_command_runs_with_the_file_where_it_names_percent_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("kestrel.msix");
        std::fs::write(&file, "package").unwrap();
        let record = dir.path().join("signed");

        sign_with(&format!("cp '%1' '{}'", record.display()), &file).unwrap();

        assert_eq!(std::fs::read_to_string(record).unwrap(), "package");
    }

    #[cfg(unix)]
    #[test]
    fn a_signing_command_that_fails_fails_the_build_with_its_output() {
        let failed = sign_with("echo no certificate >&2; exit 3", Path::new("kestrel.msix"));
        assert!(
            matches!(&failed, Err(ToolError::Failed { output, .. }) if output == "no certificate"),
            "{failed:?}"
        );
    }
}
