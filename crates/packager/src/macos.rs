use std::path::PathBuf;

use crate::tools::ToolError;

pub mod iconset;
pub mod plist;
pub mod version;

#[derive(Debug, thiserror::Error)]
pub enum MacosError {
    #[error("{path} cannot be written: {source}")]
    InfoPlist {
        path: PathBuf,
        source: ::plist::Error,
    },
    #[error("{0} names no oldest macOS version it runs on; give one with --minimum-system-version")]
    NoMinimumVersion(PathBuf),
    #[error(transparent)]
    Tool(#[from] ToolError),
}
