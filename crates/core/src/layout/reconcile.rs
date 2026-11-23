use std::collections::BTreeSet;

use crate::catalog::ProfileId;
use crate::layout::model::Layout;

#[must_use]
pub fn reconcile(layout: &Layout, catalog: &BTreeSet<ProfileId>) -> Layout {
    let mut reconciled = layout.clone();
    reconciled
        .pinned
        .retain(|profile| catalog.contains(profile));
    reconciled
        .filed
        .retain(|profile, folder| catalog.contains(profile) && layout.folder(*folder).is_some());
    reconciled
}
