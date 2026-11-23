use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirefoxProfile {
    pub name: String,
    pub directory: PathBuf,
    pub is_default: bool,
    pub store_id: Option<String>,
    pub browser_order: usize,
}
