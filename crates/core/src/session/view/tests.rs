use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use proptest::prelude::*;

use crate::catalog::{Found, Profile, ProfileId};
use crate::fixture::{listed, profile};
use crate::layout::{Folder, FolderIcon, FolderId, Layout, Use};
use crate::session::{Filter, View, view};
use crate::settings::SortBy;

const NAMES: [&str; 12] = [
    "Work",
    "Personal",
    "Client: Tessel",
    "Research",
    "Side project",
    "Banking",
    "Family",
    "Admin console",
    "Zed",
    "Überprüfung",
    "Travel",
    "Design",
];

fn profiles() -> Vec<Profile> {
    NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| listed(&format!("p{index:02}"), name))
        .collect()
}

fn used(seconds: u64) -> Use {
    Use {
        last: UNIX_EPOCH + Duration::from_secs(seconds),
        count: 3,
    }
}

fn arranged(pinned: &[&str], uses: &[(&str, u64)]) -> Layout {
    Layout {
        pinned: pinned.iter().map(|selector| profile(selector)).collect(),
        uses: uses
            .iter()
            .map(|(selector, seconds)| (profile(selector), used(*seconds)))
            .collect(),
        ..Layout::default()
    }
}

fn filed(layout: Layout, selectors: &[&str]) -> Layout {
    Layout {
        folders: vec![Folder {
            id: FolderId(4),
            name: "Clients".to_owned(),
            icon: FolderIcon::Book,
        }],
        filed: selectors
            .iter()
            .map(|selector| (profile(selector), FolderId(4)))
            .collect(),
        ..layout
    }
}

fn names(profiles: &[&Profile]) -> Vec<String> {
    profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect()
}

fn zones(shown: &View<'_>) -> (Vec<String>, Vec<String>) {
    match shown {
        View::Zones { pinned, rest } => (names(pinned), names(rest)),
        View::Matches(found) => panic!("a blank query showed matches: {found:?}"),
    }
}

fn matches(shown: &View<'_>) -> Vec<String> {
    match shown {
        View::Matches(found) => found
            .iter()
            .map(|found| found.profile.name.clone())
            .collect(),
        View::Zones { .. } => panic!("a query showed the zones"),
    }
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn with_no_pin_there_is_no_pinned_section_and_every_profile_is_in_the_list_by_name() {
    let profiles = profiles();
    let layout = arranged(&[], &[("p01", 200), ("p06", 900)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, SortBy::Name)),
        (
            vec![],
            strings(&[
                "Admin console",
                "Banking",
                "Client: Tessel",
                "Design",
                "Family",
                "Personal",
                "Research",
                "Side project",
                "Travel",
                "Überprüfung",
                "Work",
                "Zed",
            ])
        )
    );
}

#[test]
fn the_list_orders_profiles_by_the_name_shown_and_a_query_finds_either_name() {
    let mut profiles = [
        listed("p1", "Work"),
        listed("p2", "Banking"),
        listed("p3", "Family"),
    ];
    profiles[0].local_name = Some("Day job".to_owned());
    profiles[2].local_name = Some("Okafors".to_owned());
    let shown = |query| {
        view(
            &profiles,
            &Layout::default(),
            query,
            Filter::Every,
            SortBy::Name,
        )
        .profiles()
    };
    let order = |found: Vec<&Profile>| {
        found
            .iter()
            .map(|profile| profile.shown_name().to_owned())
            .collect::<Vec<_>>()
    };

    assert_eq!(
        [order(shown("")), order(shown("work")), order(shown("day"))],
        [
            strings(&["Banking", "Day job", "Okafors"]),
            strings(&["Day job"]),
            strings(&["Day job"])
        ]
    );
}

#[test]
fn the_list_orders_names_ignoring_case_and_accents_and_breaks_ties_by_id() {
    let profiles = [
        listed("p3", "zed"),
        listed("p2", "travel"),
        listed("p4", "Überprüfung"),
        listed("p1", "Travel"),
    ];

    let View::Zones { rest, .. } = view(
        &profiles,
        &Layout::default(),
        "",
        Filter::Every,
        SortBy::Name,
    ) else {
        panic!("a blank query showed matches");
    };
    let ids: Vec<&ProfileId> = rest.iter().map(|profile| &profile.id).collect();
    assert_eq!(
        ids,
        [
            &profile("p1"),
            &profile("p2"),
            &profile("p4"),
            &profile("p3")
        ]
    );
}

#[test]
fn the_pinned_section_holds_the_pinned_profiles_in_the_order_they_were_pinned() {
    let profiles = profiles();
    let layout = arranged(&["p08", "p03", "p05"], &[]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, SortBy::Name)).0,
        strings(&["Zed", "Research", "Banking"])
    );
}

#[test]
fn a_recently_used_profile_that_is_not_pinned_stays_in_the_list() {
    let profiles = profiles();
    let layout = arranged(&["p08"], &[("p01", 200), ("p06", 900), ("p10", 500)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, SortBy::Name)),
        (
            strings(&["Zed"]),
            strings(&[
                "Admin console",
                "Banking",
                "Client: Tessel",
                "Design",
                "Family",
                "Personal",
                "Research",
                "Side project",
                "Travel",
                "Überprüfung",
                "Work",
            ])
        )
    );
}

#[test]
fn the_pinned_section_holds_every_pin_however_many_there_are() {
    let profiles = profiles();
    let layout = arranged(
        &[
            "p07", "p06", "p05", "p04", "p03", "p02", "p01", "p00", "p11", "p10",
        ],
        &[("p09", 100)],
    );

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, SortBy::Name)),
        (
            strings(&[
                "Admin console",
                "Family",
                "Banking",
                "Side project",
                "Research",
                "Client: Tessel",
                "Personal",
                "Work",
                "Design",
                "Travel",
            ]),
            strings(&["Überprüfung", "Zed"])
        )
    );
}

#[test]
fn by_recently_used_the_list_is_newest_first_and_the_profiles_never_used_follow_by_name() {
    let profiles = profiles();
    let layout = arranged(
        &["p08"],
        &[("p01", 200), ("p06", 900), ("p10", 500), ("p08", 950)],
    );

    assert_eq!(
        zones(&view(
            &profiles,
            &layout,
            "",
            Filter::Every,
            SortBy::RecentlyUsed
        )),
        (
            strings(&["Zed"]),
            strings(&[
                "Family",
                "Travel",
                "Personal",
                "Admin console",
                "Banking",
                "Client: Tessel",
                "Design",
                "Research",
                "Side project",
                "Überprüfung",
                "Work",
            ])
        )
    );
}

#[test]
fn by_recently_used_profiles_last_used_at_the_same_moment_are_in_name_order() {
    let profiles = profiles();
    let layout = arranged(
        &[],
        &[("p00", 400), ("p05", 400), ("p11", 400), ("p09", 700)],
    );

    assert_eq!(
        zones(&view(
            &profiles,
            &layout,
            "",
            Filter::Every,
            SortBy::RecentlyUsed
        ))
        .1[..4],
        strings(&["Überprüfung", "Banking", "Design", "Work"])
    );
}

#[test]
fn a_pin_or_a_use_of_a_profile_outside_the_catalog_shows_nothing() {
    let profiles = profiles()[..3].to_vec();
    let layout = arranged(&["gone", "p02"], &[("lost", 900), ("p01", 100)]);

    assert_eq!(
        zones(&view(
            &profiles,
            &layout,
            "",
            Filter::Every,
            SortBy::RecentlyUsed
        )),
        (strings(&["Client: Tessel"]), strings(&["Personal", "Work"]))
    );
}

#[test]
fn a_folder_filter_restricts_the_pinned_section_and_the_list_to_its_profiles() {
    let profiles = profiles();
    let layout = filed(
        arranged(&["p00", "p02"], &[("p01", 300), ("p07", 200)]),
        &["p02", "p07", "p11", "p08"],
    );

    assert_eq!(
        zones(&view(
            &profiles,
            &layout,
            "",
            Filter::Folder(FolderId(4)),
            SortBy::RecentlyUsed
        )),
        (
            strings(&["Client: Tessel"]),
            strings(&["Admin console", "Design", "Zed"])
        )
    );
}

#[test]
fn a_query_shows_the_matches_in_place_of_the_zones() {
    let profiles = profiles();
    let layout = arranged(&["p00"], &[("p01", 300)]);

    assert_eq!(
        matches(&view(
            &profiles,
            &layout,
            "sid",
            Filter::Every,
            SortBy::Name
        )),
        strings(&["Side project"])
    );
}

#[test]
fn a_query_searches_only_the_profiles_in_the_folder() {
    let profiles = profiles();
    let layout = filed(Layout::default(), &["p03", "p11"]);

    assert_eq!(
        matches(&view(
            &profiles,
            &layout,
            "es",
            Filter::Folder(FolderId(4)),
            SortBy::Name
        )),
        strings(&["Design", "Research"])
    );
}

#[test]
fn a_query_of_white_space_shows_the_zones() {
    let profiles = profiles();
    let layout = arranged(&["p08"], &[]);

    assert_eq!(
        zones(&view(
            &profiles,
            &layout,
            " \t ",
            Filter::Every,
            SortBy::Name
        ))
        .0,
        strings(&["Zed"])
    );
}

#[test]
fn the_profiles_of_the_zones_are_the_pinned_section_then_the_list() {
    let (work, zed, banking) = (
        listed("a", "Work"),
        listed("b", "Zed"),
        listed("c", "Banking"),
    );
    let shown = View::Zones {
        pinned: vec![&zed],
        rest: vec![&banking, &work],
    };

    assert_eq!(
        names(&shown.profiles()),
        strings(&["Zed", "Banking", "Work"])
    );
}

#[test]
fn the_profiles_of_the_matches_are_in_their_order() {
    let (work, zed) = (listed("a", "Work"), listed("b", "Zed"));
    let shown = View::Matches(vec![
        Found {
            profile: &zed,
            emphasis: Vec::new(),
        },
        Found {
            profile: &work,
            emphasis: Vec::new(),
        },
    ]);

    assert_eq!(names(&shown.profiles()), strings(&["Zed", "Work"]));
}

#[test]
fn zones_are_empty_only_when_neither_holds_a_profile() {
    let zed = listed("b", "Zed");
    let empty =
        |pinned: Vec<&Profile>, rest: Vec<&Profile>| View::Zones { pinned, rest }.is_empty();

    assert_eq!(
        [
            empty(vec![], vec![]),
            empty(vec![&zed], vec![]),
            empty(vec![], vec![&zed]),
        ],
        [true, false, false]
    );
}

#[test]
fn matches_are_empty_only_when_none_was_found() {
    let zed = listed("b", "Zed");
    let found = Found {
        profile: &zed,
        emphasis: Vec::new(),
    };

    assert_eq!(
        [
            View::Matches(vec![]).is_empty(),
            View::Matches(vec![found]).is_empty(),
        ],
        [true, false]
    );
}

fn any_profiles() -> impl Strategy<Value = Vec<Profile>> {
    prop::collection::vec(prop::sample::select(NAMES.as_slice()), 0..12).prop_map(|drawn| {
        drawn
            .into_iter()
            .enumerate()
            .map(|(index, name)| listed(&format!("p{index:02}"), name))
            .collect()
    })
}

fn any_layout() -> impl Strategy<Value = Layout> {
    (
        prop::collection::vec(0_usize..14, 0..10).prop_shuffle(),
        prop::collection::btree_map(0_usize..14, 0_u64..5, 0..12),
        prop::collection::btree_set(0_usize..14, 0..12),
    )
        .prop_map(|(pinned, uses, in_folder)| {
            let mut seen = BTreeSet::new();
            let pinned: Vec<String> = pinned
                .into_iter()
                .filter(|index| seen.insert(*index))
                .map(|index| format!("p{index:02}"))
                .collect();
            let uses: Vec<(String, u64)> = uses
                .into_iter()
                .map(|(index, seconds)| (format!("p{index:02}"), seconds))
                .collect();
            let in_folder: Vec<String> = in_folder
                .into_iter()
                .map(|index| format!("p{index:02}"))
                .collect();
            let pinned: Vec<&str> = pinned.iter().map(String::as_str).collect();
            let uses: Vec<(&str, u64)> = uses.iter().map(|(id, at)| (id.as_str(), *at)).collect();
            let in_folder: Vec<&str> = in_folder.iter().map(String::as_str).collect();
            filed(arranged(&pinned, &uses), &in_folder)
        })
}

fn any_filter() -> impl Strategy<Value = Filter> {
    prop_oneof![Just(Filter::Every), Just(Filter::Folder(FolderId(4)))]
}

fn ids(profiles: &[&Profile]) -> BTreeSet<ProfileId> {
    profiles.iter().map(|profile| profile.id.clone()).collect()
}

fn within(profiles: &[Profile], layout: &Layout, filter: Filter) -> BTreeSet<ProfileId> {
    profiles
        .iter()
        .filter(|profile| {
            filter == Filter::Every || layout.filed.get(&profile.id) == Some(&FolderId(4))
        })
        .map(|profile| profile.id.clone())
        .collect()
}

fn any_order() -> impl Strategy<Value = SortBy> {
    prop_oneof![Just(SortBy::Name), Just(SortBy::RecentlyUsed)]
}

fn split(shown: View<'_>) -> (Vec<&Profile>, Vec<&Profile>) {
    match shown {
        View::Zones { pinned, rest } => (pinned, rest),
        View::Matches(_) => (Vec::new(), Vec::new()),
    }
}

type RecencyKey = (bool, Option<Reverse<SystemTime>>, (String, ProfileId));

fn name_key(profile: &Profile) -> (String, ProfileId) {
    (
        profile.name.to_lowercase().replace('ü', "u"),
        profile.id.clone(),
    )
}

proptest! {
    #[test]
    fn the_pinned_section_and_the_list_share_no_profile_and_together_are_the_profiles_within_the_filter(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
        order in any_order(),
    ) {
        let (pinned, rest) = split(view(&profiles, &layout, "", filter, order));

        prop_assert!(ids(&pinned).is_disjoint(&ids(&rest)));
        prop_assert_eq!(pinned.len() + rest.len(), within(&profiles, &layout, filter).len());
        let mut shown = ids(&pinned);
        shown.extend(ids(&rest));
        prop_assert_eq!(shown, within(&profiles, &layout, filter));
    }

    #[test]
    fn the_pinned_section_is_every_pin_within_the_filter_in_pin_order(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
        order in any_order(),
    ) {
        let (pinned, rest) = split(view(&profiles, &layout, "", filter, order));

        let shown: Vec<ProfileId> = pinned.iter().map(|profile| profile.id.clone()).collect();
        let present = within(&profiles, &layout, filter);
        let expected: Vec<ProfileId> = layout
            .pinned
            .iter()
            .filter(|id| present.contains(id))
            .cloned()
            .collect();
        prop_assert_eq!(shown, expected);
        prop_assert!(rest.iter().all(|profile| !layout.is_pinned(&profile.id)));
    }

    #[test]
    fn by_name_the_list_is_in_name_order(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
    ) {
        let (_, rest) = split(view(&profiles, &layout, "", filter, SortBy::Name));

        let keys: Vec<(String, ProfileId)> = rest.iter().map(|profile| name_key(profile)).collect();
        prop_assert!(keys.windows(2).all(|pair| pair[0] <= pair[1]), "{:?}", keys);
    }

    #[test]
    fn by_recently_used_the_list_is_newest_first_then_the_never_used_by_name(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
    ) {
        let (_, rest) = split(view(&profiles, &layout, "", filter, SortBy::RecentlyUsed));

        let keys: Vec<RecencyKey> = rest
            .iter()
            .map(|profile| {
                let last = layout.uses.get(&profile.id).map(|used| used.last);
                (last.is_none(), last.map(Reverse), name_key(profile))
            })
            .collect();
        prop_assert!(keys.windows(2).all(|pair| pair[0] <= pair[1]), "{:?}", keys);
    }

    #[test]
    fn shuffling_the_profiles_leaves_the_view_unchanged(
        (profiles, shuffled) in any_profiles().prop_flat_map(|profiles| {
            let shuffled = Just(profiles.clone()).prop_shuffle();
            (Just(profiles), shuffled)
        }),
        layout in any_layout(),
        filter in any_filter(),
        order in any_order(),
        query in prop::sample::select(["", "a", "cli", "zed r", "über"].as_slice()),
    ) {
        prop_assert_eq!(
            view(&profiles, &layout, query, filter, order),
            view(&shuffled, &layout, query, filter, order)
        );
    }
}
