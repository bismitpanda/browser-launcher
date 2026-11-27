use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::catalog::{Profile, ProfileId};
use crate::layout::model::Layout;

#[must_use]
pub fn reconcile(
    layout: &Layout,
    catalog: &BTreeSet<ProfileId>,
    read_whole: &BTreeSet<PathBuf>,
) -> Layout {
    let kept =
        |profile: &ProfileId| catalog.contains(profile) || !read_whole.contains(&profile.data_dir);
    let mut reconciled = layout.clone();
    reconciled.pinned.retain(|profile| kept(profile));
    reconciled
        .filed
        .retain(|profile, folder| kept(profile) && layout.folder(*folder).is_some());
    reconciled.uses.retain(|profile, _| kept(profile));
    reconciled.rules.retain(|rule| kept(&rule.profile));
    reconciled.last_opened.retain(|site| kept(&site.profile));
    reconciled.names.retain(|named| kept(&named.profile));
    reconciled
}

#[must_use]
pub fn without_browsers_names(layout: &Layout, profiles: &[Profile]) -> Layout {
    let mut kept = layout.clone();
    kept.names.retain(|named| {
        !profiles
            .iter()
            .any(|profile| profile.id == named.profile && profile.name.trim() == named.name)
    });
    kept
}
