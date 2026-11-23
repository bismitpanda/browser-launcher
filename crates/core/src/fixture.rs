use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::catalog::ProfileId;

pub fn profile(selector: &str) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from("/srv/wren/.quillmere"),
        selector: selector.into(),
    }
}

pub fn catalog(selectors: &[&str]) -> BTreeSet<ProfileId> {
    selectors.iter().map(|selector| profile(selector)).collect()
}
