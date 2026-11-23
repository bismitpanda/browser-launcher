use std::borrow::Borrow;
use std::cmp::Reverse;

use crate::catalog::profile::{Profile, ProfileId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Order {
    Name,
    Recent,
    #[default]
    Browser,
}

pub fn sort<P: Borrow<Profile>>(profiles: &mut [P], order: Order) {
    match order {
        Order::Name => profiles.sort_by_cached_key(|profile| name_key(profile.borrow())),
        Order::Recent => profiles.sort_by_cached_key(|profile| {
            let profile = profile.borrow();
            (Reverse(profile.last_used), name_key(profile))
        }),
        Order::Browser => profiles.sort_by_key(|profile| {
            let profile = profile.borrow();
            (profile.source, profile.browser_order)
        }),
    }
}

fn name_key(profile: &Profile) -> (String, ProfileId) {
    (profile.name.to_lowercase(), profile.id.clone())
}
