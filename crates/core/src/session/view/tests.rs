use std::collections::BTreeSet;
use std::time::{Duration, UNIX_EPOCH};

use proptest::prelude::*;

use crate::catalog::{Found, Profile, ProfileId};
use crate::fixture::{listed, profile};
use crate::layout::{Folder, FolderIcon, FolderId, Layout, Use};
use crate::session::{Filter, View, view};

const ROW: usize = 7;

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
        View::Zones { quick, rest } => (names(quick), names(rest)),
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
fn with_no_pin_and_no_use_there_is_no_quick_row_and_every_profile_is_in_the_rest_by_name() {
    let profiles = profiles();

    assert_eq!(
        zones(&view(&profiles, &Layout::default(), "", Filter::Every, ROW)),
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
fn the_rest_orders_profiles_by_the_name_shown_and_a_query_finds_either_name() {
    let mut profiles = [
        listed("p1", "Work"),
        listed("p2", "Banking"),
        listed("p3", "Family"),
    ];
    profiles[0].local_name = Some("Day job".to_owned());
    profiles[2].local_name = Some("Okafors".to_owned());
    let shown = |query| view(&profiles, &Layout::default(), query, Filter::Every, ROW).profiles();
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
fn the_rest_orders_names_ignoring_case_and_accents_and_breaks_ties_by_id() {
    let profiles = [
        listed("p3", "zed"),
        listed("p2", "travel"),
        listed("p4", "Überprüfung"),
        listed("p1", "Travel"),
    ];

    let View::Zones { rest, .. } = view(&profiles, &Layout::default(), "", Filter::Every, ROW)
    else {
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
fn the_quick_row_holds_the_pinned_profiles_in_the_order_they_were_pinned() {
    let profiles = profiles();
    let layout = arranged(&["p08", "p03", "p05"], &[]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)).0,
        strings(&["Zed", "Research", "Banking"])
    );
}

#[test]
fn the_quick_row_follows_the_pins_with_the_most_recently_opened_profiles_newest_first() {
    let profiles = profiles();
    let layout = arranged(&["p08"], &[("p01", 200), ("p06", 900), ("p10", 500)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)).0,
        strings(&["Zed", "Family", "Travel", "Personal"])
    );
}

#[test]
fn a_pinned_profile_that_was_also_opened_is_in_the_quick_row_once() {
    let profiles = profiles();
    let layout = arranged(&["p08"], &[("p08", 900), ("p01", 200)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)).0,
        strings(&["Zed", "Personal"])
    );
}

#[test]
fn profiles_last_opened_at_the_same_moment_are_in_name_order() {
    let profiles = profiles();
    let layout = arranged(&[], &[("p00", 400), ("p05", 400), ("p11", 400)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)).0,
        strings(&["Banking", "Design", "Work"])
    );
}

#[test]
fn the_quick_row_holds_one_row_and_the_profiles_beyond_it_join_the_rest() {
    let profiles = profiles();
    let layout = arranged(
        &["p00", "p01", "p02", "p03", "p04"],
        &[("p05", 100), ("p06", 400), ("p07", 300), ("p08", 200)],
    );

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)),
        (
            strings(&[
                "Work",
                "Personal",
                "Client: Tessel",
                "Research",
                "Side project",
                "Family",
                "Admin console",
            ]),
            strings(&["Banking", "Design", "Travel", "Überprüfung", "Zed"])
        )
    );
}

#[test]
fn a_pin_past_the_row_goes_to_the_rest() {
    let profiles = profiles();
    let layout = arranged(
        &["p07", "p06", "p05", "p04", "p03", "p02", "p01", "p00"],
        &[],
    );

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)),
        (
            strings(&[
                "Admin console",
                "Family",
                "Banking",
                "Side project",
                "Research",
                "Client: Tessel",
                "Personal",
            ]),
            strings(&["Design", "Travel", "Überprüfung", "Work", "Zed"])
        )
    );
}

#[test]
fn a_shorter_row_holds_fewer_in_the_quick_row_and_sends_the_others_to_the_rest() {
    let profiles = profiles();
    let layout = arranged(
        &["p00", "p01", "p02", "p03"],
        &[("p05", 100), ("p06", 400), ("p07", 300)],
    );

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, 5)),
        (
            strings(&["Work", "Personal", "Client: Tessel", "Research", "Family",]),
            strings(&[
                "Admin console",
                "Banking",
                "Design",
                "Side project",
                "Travel",
                "Überprüfung",
                "Zed",
            ])
        )
    );
}

#[test]
fn a_longer_row_holds_more_than_seven_in_the_quick_row() {
    let profiles = profiles();
    let layout = arranged(
        &["p07", "p06", "p05", "p04", "p03", "p02", "p01", "p00"],
        &[("p11", 100)],
    );

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, 10)).0,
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
        ])
    );
}

#[test]
fn a_pin_or_a_use_of_a_profile_outside_the_catalog_shows_nothing() {
    let profiles = profiles();
    let layout = arranged(&["gone"], &[("lost", 900), ("p01", 100)]);

    assert_eq!(
        zones(&view(&profiles, &layout, "", Filter::Every, ROW)).0,
        strings(&["Personal"])
    );
}

#[test]
fn a_folder_filter_restricts_both_zones_to_its_profiles() {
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
            ROW
        )),
        (
            strings(&["Client: Tessel", "Admin console"]),
            strings(&["Design", "Zed"])
        )
    );
}

#[test]
fn a_query_shows_the_matches_in_place_of_the_zones() {
    let profiles = profiles();
    let layout = arranged(&["p00"], &[("p01", 300)]);

    assert_eq!(
        matches(&view(&profiles, &layout, "sid", Filter::Every, ROW)),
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
            ROW
        )),
        strings(&["Design", "Research"])
    );
}

#[test]
fn a_query_of_white_space_shows_the_zones() {
    let profiles = profiles();
    let layout = arranged(&["p08"], &[]);

    assert_eq!(
        zones(&view(&profiles, &layout, " \t ", Filter::Every, ROW)).0,
        strings(&["Zed"])
    );
}

#[test]
fn the_profiles_of_the_zones_are_the_quick_row_then_the_rest() {
    let (work, zed, banking) = (
        listed("a", "Work"),
        listed("b", "Zed"),
        listed("c", "Banking"),
    );
    let shown = View::Zones {
        quick: vec![&zed],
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
    let empty = |quick: Vec<&Profile>, rest: Vec<&Profile>| View::Zones { quick, rest }.is_empty();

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

fn split(shown: View<'_>) -> (Vec<&Profile>, Vec<&Profile>) {
    match shown {
        View::Zones { quick, rest } => (quick, rest),
        View::Matches(_) => (Vec::new(), Vec::new()),
    }
}

proptest! {
    #[test]
    fn the_two_zones_share_no_profile_and_together_are_the_profiles_within_the_filter(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
    ) {
        let (quick, rest) = split(view(&profiles, &layout, "", filter, ROW));

        prop_assert!(ids(&quick).is_disjoint(&ids(&rest)));
        prop_assert_eq!(quick.len() + rest.len(), within(&profiles, &layout, filter).len());
        let mut shown = ids(&quick);
        shown.extend(ids(&rest));
        prop_assert_eq!(shown, within(&profiles, &layout, filter));
    }

    #[test]
    fn the_quick_row_holds_at_most_one_row_of_profiles_each_pinned_or_opened(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
        row in 1_usize..12,
    ) {
        let (quick, _) = split(view(&profiles, &layout, "", filter, row));

        prop_assert!(quick.len() <= row);
        prop_assert!(quick
            .iter()
            .all(|profile| layout.is_pinned(&profile.id) || layout.uses.contains_key(&profile.id)));
    }

    #[test]
    fn no_unpinned_profile_comes_before_a_pinned_one_in_the_quick_row(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
    ) {
        let (quick, _) = split(view(&profiles, &layout, "", filter, ROW));

        let pinned: Vec<bool> = quick.iter().map(|profile| layout.is_pinned(&profile.id)).collect();
        prop_assert!(pinned.windows(2).all(|pair| pair[0] || !pair[1]), "{:?}", pinned);
    }

    #[test]
    fn a_short_quick_row_leaves_no_pinned_or_opened_profile_in_the_rest(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
        row in 1_usize..12,
    ) {
        let (quick, rest) = split(view(&profiles, &layout, "", filter, row));

        if quick.len() < row {
            prop_assert!(rest
                .iter()
                .all(|profile| !layout.is_pinned(&profile.id) && !layout.uses.contains_key(&profile.id)));
        }
    }

    #[test]
    fn the_rest_is_in_name_order(
        profiles in any_profiles(),
        layout in any_layout(),
        filter in any_filter(),
    ) {
        let (_, rest) = split(view(&profiles, &layout, "", filter, ROW));

        let keys: Vec<(String, ProfileId)> = rest
            .iter()
            .map(|profile| (profile.name.to_lowercase().replace('ü', "u"), profile.id.clone()))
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
        query in prop::sample::select(["", "a", "cli", "zed r", "über"].as_slice()),
    ) {
        prop_assert_eq!(
            view(&profiles, &layout, query, filter, ROW),
            view(&shuffled, &layout, query, filter, ROW)
        );
    }
}
