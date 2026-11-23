use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use browser_launcher_core::catalog::{
    FirefoxPicture, Picture, Profile, ProfileId, search, sort_by_name,
};
use browser_launcher_core::installed::Command;
use browser_launcher_core::table::{Family, LaunchArguments, ProfileSelector};
use proptest::prelude::*;

fn profile(selector: &str, name: &str) -> Profile {
    Profile {
        id: ProfileId {
            data_dir: PathBuf::from("/srv/wren/.quillmere"),
            selector: selector.into(),
        },
        source: 2,
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch: LaunchArguments {
            profile: ProfileSelector::Separate { flag: "--quill" },
            private_window: "--hush",
        },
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
        last_used: Some(at(1_600_000_000)),
        browser_order: 4,
        is_managed: true,
        icon: None,
    }
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn signed_out(selector: &str, name: &str) -> Profile {
    Profile {
        account: None,
        account_name: None,
        ..profile(selector, name)
    }
}

fn selectors<'a>(profiles: impl IntoIterator<Item = &'a Profile>) -> Vec<String> {
    profiles
        .into_iter()
        .map(|profile| profile.id.selector.to_string_lossy().into_owned())
        .collect()
}

fn searched(query: &str, profiles: &[Profile]) -> Vec<String> {
    selectors(search(query, profiles))
}

fn sorted(mut profiles: Vec<Profile>) -> Vec<String> {
    sort_by_name(&mut profiles);
    selectors(&profiles)
}

#[test]
fn a_blank_query_passes_every_profile_in_order() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        signed_out("p2", "Harbour Lights"),
    ];

    assert_eq!(searched(" \t ", &profiles), ["p1", "p2"]);
}

#[test]
fn a_word_finds_the_name_whatever_the_case_of_either() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        signed_out("p2", "Harbour Lights"),
    ];

    assert_eq!(searched("hARBOUR", &profiles), ["p2"]);
}

#[test]
fn a_word_finds_the_account() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        profile("p2", "Harbour Lights"),
    ];

    assert_eq!(searched("larchmere", &profiles), ["p2"]);
}

#[test]
fn a_word_finds_the_account_name() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        profile("p2", "Harbour Lights"),
    ];

    assert_eq!(searched("ossian", &profiles), ["p2"]);
}

#[test]
fn a_word_finds_the_browser_name() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        Profile {
            browser: "Wolfsbane".to_owned(),
            ..signed_out("p2", "Harbour Lights")
        },
    ];

    assert_eq!(searched("wolfs", &profiles), ["p2"]);
}

#[test]
fn words_may_be_found_in_different_fields() {
    let profiles = [
        signed_out("p1", "Kiln Rota"),
        profile("p2", "Harbour Lights"),
    ];

    assert_eq!(searched("lights  vale", &profiles), ["p2"]);
}

#[test]
fn a_profile_is_left_out_when_one_word_is_found_nowhere() {
    let profiles = [profile("p1", "Harbour Lights")];

    assert_eq!(
        searched("lights tidewater", &profiles),
        Vec::<String>::new()
    );
}

#[test]
fn a_word_is_not_found_across_two_fields() {
    let profiles = [signed_out("p1", "Harbour")];

    assert_eq!(
        searched("harbourquillmere", &profiles),
        Vec::<String>::new()
    );
}

#[test]
fn a_word_with_its_diacritic_finds_the_name_in_another_case() {
    let profiles = [signed_out("p1", "Überschrift")];

    assert_eq!(searched("über", &profiles), ["p1"]);
}

#[test]
fn a_word_without_the_diacritic_does_not_find_the_name() {
    let profiles = [signed_out("p1", "Überschrift")];

    assert_eq!(searched("uber", &profiles), Vec::<String>::new());
}

#[test]
fn search_results_keep_the_order_they_were_given_in() {
    let profiles = [
        signed_out("p1", "Wren Lights"),
        signed_out("p2", "Kiln Rota"),
        signed_out("p3", "Alder Lights"),
    ];

    assert_eq!(searched("lights", &profiles), ["p1", "p3"]);
}

#[test]
fn the_name_order_ignores_case_and_breaks_ties_by_id() {
    let profiles = vec![
        signed_out("p4", "birch"),
        signed_out("p3", "alder"),
        signed_out("p1", "Cedar"),
        signed_out("p2", "Alder"),
    ];

    assert_eq!(sorted(profiles), ["p2", "p3", "p4", "p1"]);
}

#[test]
fn search_results_can_be_sorted_in_place() {
    let profiles = [
        signed_out("p1", "Wren Lights"),
        signed_out("p2", "Kiln Rota"),
        signed_out("p3", "Alder Lights"),
    ];
    let mut found = search("lights", &profiles);

    sort_by_name(&mut found);

    assert_eq!(selectors(found), ["p3", "p1"]);
}

fn any_profiles() -> impl Strategy<Value = Vec<Profile>> {
    prop::collection::vec(
        (
            0..6_u8,
            "[aAbBü ]{0,4}",
            prop::option::of(0..4_u64),
            0..3_usize,
            0..3_usize,
            prop::option::of("[ab]{0,3}"),
        ),
        0..10,
    )
    .prop_map(|rows| {
        rows.into_iter()
            .map(
                |(selector, name, last_used, source, browser_order, account)| Profile {
                    last_used: last_used.map(at),
                    source,
                    browser_order,
                    account,
                    ..signed_out(&format!("p{selector}"), &name)
                },
            )
            .collect()
    })
}

fn multiset(profiles: &[Profile]) -> Vec<String> {
    let mut written: Vec<String> = profiles
        .iter()
        .map(|profile| format!("{profile:?}"))
        .collect();
    written.sort();
    written
}

fn name_key(profile: &Profile) -> (String, ProfileId) {
    (profile.name.to_lowercase(), profile.id.clone())
}

fn in_name_order(mut profiles: Vec<Profile>) -> bool {
    sort_by_name(&mut profiles);
    profiles
        .windows(2)
        .all(|pair| name_key(&pair[0]) <= name_key(&pair[1]))
}

proptest! {
    #[test]
    fn every_adjacent_pair_of_the_name_order_is_ordered_by_lowercased_name_then_id(
        profiles in any_profiles(),
    ) {
        prop_assert!(in_name_order(profiles));
    }

    #[test]
    fn sorting_yields_a_permutation_of_its_input(profiles in any_profiles()) {
        let mut sorted = profiles.clone();

        sort_by_name(&mut sorted);

        prop_assert_eq!(multiset(&sorted), multiset(&profiles));
    }

    #[test]
    fn sorting_twice_equals_sorting_once(profiles in any_profiles()) {
        let mut once = profiles;
        sort_by_name(&mut once);
        let mut twice = once.clone();

        sort_by_name(&mut twice);

        prop_assert_eq!(twice, once);
    }

    #[test]
    fn a_search_result_is_a_subsequence_of_its_input(
        profiles in any_profiles(),
        query in "[aAbü ]{0,5}",
    ) {
        let found = search(&query, &profiles);

        let mut remaining = profiles.iter();
        for profile in found {
            prop_assert!(remaining.any(|candidate| std::ptr::eq(candidate, profile)));
        }
    }
}
