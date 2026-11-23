use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProfileKey(String);

impl ProfileKey {
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArgbColor(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureFields {
    pub account_picture_file: Option<String>,
    pub stock_avatar_index: Option<u32>,
    pub is_using_default_avatar: bool,
    pub use_account_picture: bool,
    pub fill: Option<ArgbColor>,
    pub stroke: Option<ArgbColor>,
    pub highlight: Option<ArgbColor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromiumProfile {
    pub key: ProfileKey,
    pub name: String,
    pub account: Option<String>,
    pub account_name: Option<String>,
    pub picture: PictureFields,
    pub last_active: Option<SystemTime>,
    pub browser_order: usize,
    pub is_managed: bool,
}
