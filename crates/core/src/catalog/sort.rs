use std::borrow::Borrow;

use crate::catalog::fold::fold;
use crate::catalog::profile::{Profile, ProfileId};

pub fn sort_by_name<P: Borrow<Profile>>(profiles: &mut [P]) {
    profiles.sort_by_cached_key(|profile| name_key(profile.borrow()));
}

pub(super) fn name_key(profile: &Profile) -> (String, ProfileId) {
    (fold(profile.shown_name()), profile.id.clone())
}
