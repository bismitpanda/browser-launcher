use std::path::PathBuf;

use crate::tools::ToolError;

pub mod iconset;
pub mod plist;

#[derive(Debug, thiserror::Error)]
pub enum MacosError {
    #[error("{path} cannot be written: {source}")]
    InfoPlist {
        path: PathBuf,
        source: ::plist::Error,
    },
    #[error(transparent)]
    Tool(#[from] ToolError),
}
