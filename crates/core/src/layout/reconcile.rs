use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::catalog::ProfileId;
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
    reconciled
}
