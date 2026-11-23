use std::borrow::Borrow;

use crate::catalog::profile::Profile;

pub fn sort_by_name<P: Borrow<Profile>>(profiles: &mut [P]) {
    profiles.sort_by_cached_key(|profile| {
        let profile = profile.borrow();
        (profile.name.to_lowercase(), profile.id.clone())
    });
}
