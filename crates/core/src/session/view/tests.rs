use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use proptest::prelude::*;

use crate::catalog::{FirefoxPicture, Picture, Profile, ProfileId, search};
use crate::fixture::profile;
use crate::installed::Command;
use crate::layout::{Folder, FolderIcon, FolderId, Layout};
use crate::session::{Filter, View, view};
use crate::table::Family;

fn listed(selector: &str, name: &str, last_used: u64, browser_order: usize) -> Profile {
    Profile {
        id: profile(selector),
        source: 1,
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch: Family::Firefox.launch_arguments(),
        command: Command {
            program: PathBuf::from("/opt/quillmere/quillmere"),
            leading_arguments: vec!["--class=Quill".to_owned()],
        },
        name: name.to_owned(),
        account: Some("ossian.vale@larchmere.example".to_owned()),
        account_name: Some("Ossian Vale".to_owned()),
        picture: Picture::Firefox(FirefoxPicture {
            avatar: Some("briefcase".to_owned()),
            theme_foreground: Some("#fbfbfe".to_owned()),
            theme_background: Some("#42414d".to_owned()),
        }),
        last_used: Some(UNIX_EPOCH + Duration::from_secs(last_used)),
        browser_order,
        is_managed: true,
        icon: None,
    }
}

fn profiles() -> [Profile; 4] {
    [
        listed("p1", "Kiln Rota", 300, 2),
        listed("p2", "Harbour Lights", 100, 0),
        listed("p3", "Tidewater Accounts", 400, 3),
        listed("p4", "Harbour Ledger", 200, 1),
    ]
}

fn filed() -> Layout {
    Layout {
        folders: vec![
            Folder {
                id: FolderId(1),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Book,
            },
            Folder {
                id: FolderId(2),
                name: "Kiln".to_owned(),
                icon: FolderIcon::Flag,
            },
        ],
        filed: BTreeMap::from([
            (profile("p1"), FolderId(1)),
            (profile("p3"), FolderId(1)),
            (profile("p4"), FolderId(2)),
        ]),
        ..Layout::default()
    }
}

fn pinning(layout: Layout, selectors: &[&str]) -> Layout {
    Layout {
        pinned: selectors.iter().map(|selector| profile(selector)).collect(),
        ..layout
    }
}

fn selectors(view: &View<'_>) -> (Vec<String>, Vec<String>) {
    let of = |profiles: &[&Profile]| {
        profiles
            .iter()
            .map(|profile| profile.id.selector.to_string_lossy().into_owned())
            .collect()
    };
    (of(&view.pinned), of(&view.grid))
}

fn shown(layout: &Layout, query: &str, filter: Filter) -> (Vec<String>, Vec<String>) {
    selectors(&view(&profiles(), layout, query, filter))
}

#[test]
fn every_profile_is_in_the_grid_in_name_order_when_nothing_is_pinned_or_searched() {
    assert_eq!(
        shown(&Layout::default(), "", Filter::Every),
        (
            vec![],
            vec!["p4".into(), "p2".into(), "p1".into(), "p3".into()]
        )
    );
}

#[test]
fn the_grid_orders_names_ignoring_case_and_breaks_ties_by_id() {
    let profiles = [
        listed("p3", "kiln", 0, 0),
        listed("p1", "Kiln", 0, 1),
        listed("p2", "harbour", 0, 2),
    ];

    assert_eq!(
        selectors(&view(&profiles, &Layout::default(), "", Filter::Every)),
        (vec![], vec!["p2".into(), "p1".into(), "p3".into()])
    );
}

#[test]
fn a_query_keeps_only_the_profiles_it_finds() {
    assert_eq!(
        shown(&Layout::default(), "harbour", Filter::Every),
        (vec![], vec!["p4".into(), "p2".into()])
    );
}

#[test]
fn a_folder_keeps_only_the_profiles_filed_in_it() {
    assert_eq!(
        shown(&filed(), "", Filter::Folder(FolderId(1))),
        (vec![], vec!["p1".into(), "p3".into()])
    );
}

#[test]
fn a_folder_no_profile_is_filed_in_shows_nothing() {
    assert_eq!(
        shown(&filed(), "", Filter::Folder(FolderId(7))),
        (vec![], vec![])
    );
}

#[test]
fn a_pinned_profile_is_in_the_band_and_not_in_the_grid() {
    let layout = pinning(Layout::default(), &["p1", "p3"]);

    assert_eq!(
        shown(&layout, "", Filter::Every),
        (
            vec!["p1".into(), "p3".into()],
            vec!["p4".into(), "p2".into()]
        )
    );
}

#[test]
fn the_band_keeps_only_the_pinned_profiles_the_query_finds() {
    let layout = pinning(Layout::default(), &["p1", "p2"]);

    assert_eq!(
        shown(&layout, "harbour", Filter::Every),
        (vec!["p2".into()], vec!["p4".into()])
    );
}

#[test]
fn the_band_keeps_only_the_pinned_profiles_filed_in_the_folder() {
    let layout = pinning(filed(), &["p1", "p4"]);

    assert_eq!(
        shown(&layout, "", Filter::Folder(FolderId(1))),
        (vec!["p1".into()], vec!["p3".into()])
    );
}

#[test]
fn the_band_is_in_name_order_and_not_in_the_order_of_pinning() {
    let layout = pinning(Layout::default(), &["p3", "p2"]);

    assert_eq!(
        shown(&layout, "", Filter::Every),
        (
            vec!["p2".into(), "p3".into()],
            vec!["p4".into(), "p1".into()]
        )
    );
}

fn any_profiles() -> impl Strategy<Value = Vec<Profile>> {
    prop::collection::vec(
        (
            prop::sample::select(
                [
                    "Kiln Rota",
                    "kiln rota",
                    "Harbour Lights",
                    "Harbour Ledger",
                    "Tidewater",
                ]
                .as_slice(),
            ),
            prop::option::of(0_u64..4),
            0_usize..3,
            0_usize..4,
        ),
        0..8,
    )
    .prop_map(|drawn| {
        drawn
            .into_iter()
            .enumerate()
            .map(
                |(index, (name, last_used, source, browser_order))| Profile {
                    last_used: last_used.map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds)),
                    source,
                    ..listed(&format!("p{index}"), name, 0, browser_order)
                },
            )
            .collect()
    })
}

fn any_layout() -> impl Strategy<Value = Layout> {
    (
        prop::collection::btree_set(0_usize..8, 0..8),
        prop::collection::btree_map(0_usize..8, 1_u64..=3, 0..8),
    )
        .prop_map(|(pinned, filed_in)| Layout {
            pinned: pinned
                .into_iter()
                .map(|index| profile(&format!("p{index}")))
                .collect(),
            filed: filed_in
                .into_iter()
                .map(|(index, folder)| (profile(&format!("p{index}")), FolderId(folder)))
                .collect(),
            ..filed()
        })
}

fn any_query() -> impl Strategy<Value = &'static str> {
    prop::sample::select(["", "harbour", "kiln", "a", "rota KILN", "quillmere"].as_slice())
}

fn any_filter() -> impl Strategy<Value = Filter> {
    prop_oneof![
        Just(Filter::Every),
        (1_u64..=3).prop_map(|folder| Filter::Folder(FolderId(folder))),
    ]
}

fn ids<'a>(profiles: impl IntoIterator<Item = &'a &'a Profile>) -> BTreeSet<ProfileId> {
    profiles
        .into_iter()
        .map(|profile| profile.id.clone())
        .collect()
}

fn name_key(profile: &Profile) -> (String, ProfileId) {
    (profile.name.to_lowercase(), profile.id.clone())
}

fn in_name_order(profiles: &[&Profile]) -> bool {
    profiles
        .windows(2)
        .all(|pair| name_key(pair[0]) <= name_key(pair[1]))
}

proptest! {
    #[test]
    fn no_profile_is_both_in_the_band_and_in_the_grid(
        profiles in any_profiles(),
        layout in any_layout(),
        query in any_query(),
        filter in any_filter(),
    ) {
        let drawn = view(&profiles, &layout, query, filter);

        prop_assert!(ids(&drawn.pinned).is_disjoint(&ids(&drawn.grid)));
    }

    #[test]
    fn the_band_and_the_grid_together_are_the_search_result_within_the_filter(
        profiles in any_profiles(),
        layout in any_layout(),
        query in any_query(),
        filter in any_filter(),
    ) {
        let drawn = view(&profiles, &layout, query, filter);

        let within: Vec<&Profile> = search(query, &profiles)
            .into_iter()
            .filter(|profile| match filter {
                Filter::Every => true,
                Filter::Folder(folder) => layout.filed.get(&profile.id) == Some(&folder),
            })
            .collect();
        prop_assert_eq!(drawn.pinned.len() + drawn.grid.len(), within.len());
        prop_assert_eq!(&ids(drawn.pinned.iter().chain(&drawn.grid)), &ids(&within));
    }

    #[test]
    fn every_profile_in_the_band_is_pinned_and_none_in_the_grid_is(
        profiles in any_profiles(),
        layout in any_layout(),
        query in any_query(),
        filter in any_filter(),
    ) {
        let drawn = view(&profiles, &layout, query, filter);

        prop_assert!(drawn.pinned.iter().all(|profile| layout.is_pinned(&profile.id)));
        prop_assert!(drawn.grid.iter().all(|profile| !layout.is_pinned(&profile.id)));
    }

    #[test]
    fn the_band_and_the_grid_are_each_in_name_order(
        profiles in any_profiles(),
        layout in any_layout(),
        query in any_query(),
        filter in any_filter(),
    ) {
        let drawn = view(&profiles, &layout, query, filter);

        prop_assert!(in_name_order(&drawn.pinned), "{:?}", drawn.pinned);
        prop_assert!(in_name_order(&drawn.grid), "{:?}", drawn.grid);
    }
}
