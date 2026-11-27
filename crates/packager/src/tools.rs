use std::path::{Path, PathBuf};
use std::process::Command;

pub const PROGRAM_MODE: u32 = 0o755;
pub const FILE_MODE: u32 = 0o644;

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
