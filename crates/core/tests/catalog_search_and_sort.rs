use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use browser_launcher_core::catalog::{Found, Profile, ProfileId, fold, search, sort_by_name};
use browser_launcher_core::installed::Command;
use browser_launcher_core::picture::Picture;
use browser_launcher_core::table::{Family, LaunchArguments, ProfileSelector};
use proptest::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

fn profile(selector: &str, name: &str) -> Profile {
    Profile {
        id: ProfileId {
            data_dir: PathBuf::from("/srv/wren/.quillmere"),
            selector: selector.into(),
        },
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
        picture: Picture::Initials(None),
        last_used: Some(at(1_600_000_000)),
        is_managed: true,
        local_name: None,
        icon: None,
    }
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn signed_in(
    selector: &str,
    name: &str,
    account: &str,
    account_name: &str,
    browser: &str,
) -> Profile {
    Profile {
        account: Some(account.to_owned()),
        account_name: Some(account_name.to_owned()),
        browser: browser.to_owned(),
        ..profile(selector, name)
    }
}

fn signed_out(selector: &str, name: &str) -> Profile {
    Profile {
        account: None,
        account_name: None,
        ..profile(selector, name)
    }
}

fn mockup() -> Vec<Profile> {
    let kestrel =
        |selector, name, account| signed_in(selector, name, account, "Mira Okafor", "Kestrel");
    let wren = |selector, name| Profile {
        browser: "Wren".to_owned(),
        ..signed_out(selector, name)
    };
    vec![
        kestrel("p01", "Work", "mira.okafor@lanternworks.example"),
        wren("p02", "Personal"),
        kestrel("p03", "Client: Tessel", "m.okafor@tessel.example"),
        kestrel("p04", "Client: Harbor Co", "mira@harborco.example"),
        wren("p05", "Side project"),
        kestrel("p06", "Banking", "mira.okafor@ledgerhouse.example"),
        wren("p07", "Family"),
        signed_in(
            "p08",
            "Research",
            "ines.duarte@quarrylab.example",
            "Ines Duarte",
            "Wren",
        ),
        kestrel("p09", "Testing A", "qa.one@lanternworks.example"),
        kestrel("p10", "Testing B", "qa.two@lanternworks.example"),
        kestrel("p11", "Admin console", "admin@lanternworks.example"),
        wren("p12", "Staging"),
        wren("p13", "Newsletter"),
        wren("p14", "Shopping"),
        wren("p15", "Travel"),
        wren("p16", "Open source"),
        kestrel("p17", "Design", "mira.design@lanternworks.example"),
        wren("p18", "Support"),
        kestrel("p19", "Finance", "mira.okafor@ledgerhouse.example"),
        wren("p20", "Old account"),
        wren("p21", "Guest demo"),
        wren("p22", "Überprüfung"),
        wren("p23", "Zed"),
    ]
}

fn names(found: &[Found<'_>]) -> Vec<String> {
    found
        .iter()
        .map(|found| found.profile.name.clone())
        .collect()
}

fn searched(query: &str, profiles: &[Profile]) -> Vec<String> {
    names(&search(query, profiles))
}

fn first_two(query: &str) -> Vec<String> {
    searched(query, &mockup()).into_iter().take(2).collect()
}

fn emphasis(query: &str, name: &str) -> Vec<(usize, usize)> {
    let profiles = mockup();
    search(query, &profiles)
        .into_iter()
        .find(|found| found.profile.name == name)
        .unwrap()
        .emphasis
        .into_iter()
        .map(|range| (range.start, range.end))
        .collect()
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn cli_finds_the_client_profiles_first() {
    assert_eq!(
        first_two("cli"),
        strings(&["Client: Harbor Co", "Client: Tessel"])
    );
}

#[test]
fn letters_in_order_with_gaps_find_the_name_first() {
    assert_eq!(first_two("wrk")[0], "Work");
}

#[test]
fn tess_puts_client_tessel_first() {
    assert_eq!(first_two("tess")[0], "Client: Tessel");
}

#[test]
fn a_word_without_the_accent_finds_the_accented_name() {
    assert_eq!(searched("uber", &mockup()), strings(&["Überprüfung"]));
}

#[test]
fn a_word_in_capitals_finds_the_name_in_small_letters() {
    assert_eq!(searched("UBER", &mockup()), strings(&["Überprüfung"]));
}

#[test]
fn a_word_with_the_accent_finds_the_name_in_another_case() {
    assert_eq!(searched("üBER", &mockup()), strings(&["Überprüfung"]));
}

#[test]
fn a_word_of_an_account_address_finds_that_profile() {
    assert_eq!(searched("quarrylab", &mockup()), strings(&["Research"]));
}

#[test]
fn a_word_finds_the_account_name() {
    assert_eq!(searched("duarte", &mockup()), strings(&["Research"]));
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

    assert_eq!(searched("wolfs", &profiles), strings(&["Harbour Lights"]));
}

#[test]
fn test_a_finds_testing_a_before_testing_b() {
    assert_eq!(first_two("test a"), strings(&["Testing A", "Testing B"]));
}

#[test]
fn letters_no_field_holds_find_nothing() {
    assert_eq!(searched("zzz", &mockup()), Vec::<String>::new());
}

#[test]
fn one_letter_more_than_any_field_holds_finds_nothing() {
    assert_eq!(searched("workz", &mockup()), Vec::<String>::new());
}

#[test]
fn a_profile_is_left_out_when_one_word_is_found_nowhere() {
    assert_eq!(searched("work zed", &mockup()), Vec::<String>::new());
}

#[test]
fn words_may_be_found_in_different_fields() {
    assert_eq!(searched("design okafor", &mockup()), strings(&["Design"]));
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
fn a_tie_in_score_goes_to_the_match_in_the_name() {
    let profiles = [
        signed_in(
            "p1",
            "Alder",
            "alder@lanternworks.example",
            "Harbor",
            "Kestrel",
        ),
        signed_out("p2", "Harbor"),
    ];

    assert_eq!(searched("harbor", &profiles), strings(&["Harbor", "Alder"]));
}

#[test]
fn an_exact_word_elsewhere_ranks_above_letters_scattered_over_a_name() {
    let found = searched("ines", &mockup());

    let at = |name: &str| found.iter().position(|found| found == name).unwrap();
    assert!(at("Research") < at("Client: Tessel"), "{found:?}");
}

#[test]
fn a_word_longer_than_every_field_finds_nothing() {
    assert_eq!(
        searched(&"o".repeat(250_000), &mockup()),
        Vec::<String>::new()
    );
}

#[test]
fn a_word_as_long_as_the_longest_field_can_still_match_it() {
    let profiles = [signed_out("p1", "Harbour"), signed_out("p2", "Kiln")];

    assert_eq!(
        searched("quillmere", &profiles),
        strings(&["Harbour", "Kiln"])
    );
}

#[test]
fn a_closer_match_ranks_first() {
    let profiles = [
        signed_out("p1", "Testing staging"),
        signed_out("p2", "Staging"),
    ];

    assert_eq!(
        searched("staging", &profiles),
        strings(&["Staging", "Testing staging"])
    );
}

#[test]
fn among_matches_outside_the_name_the_closer_ranks_first() {
    let profiles = [
        signed_in(
            "p1",
            "Alder",
            "w.r.e.n@birchgate.example",
            "Tamsin Okoro",
            "Kestrel",
        ),
        Profile {
            browser: "Wren".to_owned(),
            ..signed_out("p2", "Zed")
        },
    ];

    assert_eq!(searched("wren", &profiles), strings(&["Zed", "Alder"]));
}

#[test]
fn equal_matches_are_in_name_order_then_by_id() {
    let profiles = [
        signed_out("p3", "Harbor"),
        signed_out("p2", "Harbor"),
        signed_out("p1", "harbor"),
    ];

    let ids: Vec<String> = search("harbor", &profiles)
        .iter()
        .map(|found| found.profile.id.selector.to_string_lossy().into_owned())
        .collect();
    assert_eq!(ids, ["p1", "p2", "p3"]);
}

#[test]
fn a_blank_query_finds_every_profile_in_name_order_with_nothing_to_emphasise() {
    let profiles = [
        signed_out("p1", "Zed"),
        signed_out("p2", "Überprüfung"),
        signed_out("p3", "Banking"),
    ];

    let found = search(" \t ", &profiles);

    assert_eq!(names(&found), strings(&["Banking", "Überprüfung", "Zed"]));
    assert!(found.iter().all(|found| found.emphasis.is_empty()));
}

#[test]
fn the_matched_letters_of_the_name_are_emphasised() {
    assert_eq!(emphasis("cli", "Client: Tessel"), [(0, 3)]);
}

#[test]
fn letters_matched_apart_are_emphasised_apart() {
    assert_eq!(emphasis("wrk", "Work"), [(0, 1), (2, 4)]);
}

#[test]
fn the_emphasis_covers_an_accented_letter_as_written() {
    let ranges = emphasis("uber", "Überprüfung");

    assert_eq!(ranges, [(0, 5)]);
    assert_eq!(&"Überprüfung"[ranges[0].0..ranges[0].1], "Über");
}

#[test]
fn every_word_found_in_the_name_is_emphasised() {
    assert_eq!(emphasis("test a", "Testing A"), [(0, 4), (8, 9)]);
}

#[test]
fn a_word_found_outside_the_name_emphasises_nothing() {
    assert_eq!(emphasis("quarrylab", "Research"), []);
}

#[test]
fn letters_typed_far_apart_in_a_long_name_are_emphasised() {
    let profiles = [signed_out(
        "p1",
        "Quarterly accounts for the harbour cooperative Zeal",
    )];

    let found = search("qz", &profiles);

    assert_eq!(
        found[0].emphasis,
        vec![
            std::ops::Range { start: 0, end: 1 },
            std::ops::Range { start: 47, end: 48 }
        ]
    );
}

#[test]
fn letters_of_a_partly_traced_match_are_all_emphasised() {
    let profiles = [signed_out(
        "p1",
        "Mira Okafor (Lanternworks) design reviews",
    )];

    let found = search("kw", &profiles);

    assert_eq!(
        found[0].emphasis,
        vec![
            std::ops::Range { start: 6, end: 7 },
            std::ops::Range { start: 20, end: 21 }
        ]
    );
}

#[test]
fn an_accented_run_is_emphasised_whole_with_its_marks() {
    let profiles = [signed_out("p1", "Re\u{301}sume\u{301}")];

    let found = search("resume", &profiles);

    assert_eq!(
        found[0].emphasis,
        vec![std::ops::Range { start: 0, end: 10 }]
    );
}

#[test]
fn a_letter_is_emphasised_with_the_vowel_sign_that_follows_it() {
    let profiles = [signed_out("p1", "हिमालय")];

    let found = search("ह", &profiles);

    assert_eq!(
        found[0].emphasis,
        vec![std::ops::Range { start: 0, end: 6 }]
    );
}

#[test]
fn a_kana_with_its_voicing_mark_does_not_find_the_kana_without_it() {
    let profiles = [signed_out("p1", "かっこう"), signed_out("p2", "がっこう")];

    assert_eq!(searched("が", &profiles), strings(&["がっこう"]));
}

#[test]
fn a_devanagari_vowel_sign_must_be_in_the_name() {
    let profiles = [signed_out("p1", "काम"), signed_out("p2", "किताब")];

    assert_eq!(searched("कि", &profiles), strings(&["किताब"]));
}

#[test]
fn a_final_sigma_finds_a_capital_sigma() {
    let profiles = [signed_out("p1", "ΣΟΦΙΑΣ")];

    assert_eq!(searched("σοφιας", &profiles), strings(&["ΣΟΦΙΑΣ"]));
}

#[test]
fn folding_makes_every_sigma_the_same() {
    assert_eq!(fold("ΣΟΦΙΑΣ σοφιας"), "σοφιασ σοφιασ");
}

#[test]
fn folding_drops_the_marks_of_every_diacritic_block() {
    assert_eq!(
        fold("a\u{36F}b\u{1AB0}c\u{1DFF}d\u{20D0}e\u{FE2F}"),
        "abcde"
    );
}

#[test]
fn folding_keeps_marks_that_are_letters() {
    assert_eq!(fold("हिमालय"), "हिमालय");
}

#[test]
fn folding_drops_case_and_accents() {
    assert_eq!(fold("Überprüfung UBER"), "uberprufung uber");
}

#[test]
fn folding_drops_greek_accents() {
    assert_eq!(fold("Άθήνα"), "αθηνα");
}

#[test]
fn folding_drops_the_marks_of_cyrillic_letters() {
    assert_eq!(fold("Йошкар Ёлка"), "иошкар елка");
}

#[test]
fn the_name_order_ignores_case_and_accents_and_breaks_ties_by_id() {
    let mut profiles = vec![
        signed_out("p4", "zed"),
        signed_out("p3", "überprüfung"),
        signed_out("p1", "Travel"),
        signed_out("p2", "travel"),
        signed_out("p5", "Ubersicht"),
    ];

    sort_by_name(&mut profiles);

    assert_eq!(
        profiles
            .iter()
            .map(|profile| profile.id.selector.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        ["p1", "p2", "p3", "p5", "p4"]
    );
}

fn renamed(selector: &str, own: &str, local: &str) -> Profile {
    Profile {
        local_name: Some(local.to_owned()),
        ..signed_out(selector, own)
    }
}

fn renamed_mockup() -> Vec<Profile> {
    let mut profiles = mockup();
    profiles[0].local_name = Some("Day job".to_owned());
    profiles[6].local_name = Some("Okafors".to_owned());
    profiles
}

#[test]
fn a_word_of_the_browsers_own_name_finds_a_profile_shown_by_a_name_of_its_own() {
    assert_eq!(searched("family", &renamed_mockup()), strings(&["Family"]));
}

#[test]
fn a_word_of_a_name_of_its_own_finds_the_profile() {
    assert_eq!(
        searched("day", &renamed_mockup()),
        strings(&["Work", "Research"])
    );
}

#[test]
fn the_emphasis_falls_on_the_name_shown() {
    let profiles = renamed_mockup();

    let found = search("job", &profiles);

    assert_eq!(
        (
            found[0].profile.name.as_str(),
            found[0]
                .emphasis
                .iter()
                .map(|range| (range.start, range.end))
                .collect::<Vec<_>>()
        ),
        ("Work", vec![(4, 7)])
    );
}

#[test]
fn a_word_found_only_in_the_browsers_own_name_emphasises_nothing() {
    let profiles = renamed_mockup();

    let found = search("family", &profiles);

    assert_eq!(found[0].emphasis, []);
}

#[test]
fn the_name_order_follows_the_name_shown() {
    let mut profiles = vec![
        renamed("p1", "Zed", "Archive"),
        signed_out("p2", "Mango"),
        renamed("p3", "Alder", "Willow"),
    ];

    sort_by_name(&mut profiles);

    assert_eq!(
        profiles.iter().map(Profile::shown_name).collect::<Vec<_>>(),
        ["Archive", "Mango", "Willow"]
    );
}

const NAMES: [&str; 15] = [
    "Work",
    "Client: Tessel",
    "Client: Harbor Co",
    "Testing A",
    "Testing B",
    "Überprüfung",
    "Zed",
    "Staging",
    "Research",
    "Admin console",
    "Άθήνα",
    "Ёлка",
    "Re\u{301}sume\u{301}",
    "हिन्दी",
    "がっこう",
];

const ACCOUNTS: [&str; 3] = [
    "mira.okafor@lanternworks.example",
    "ines.duarte@quarrylab.example",
    "qa.one@tessel.example",
];

fn any_profiles() -> impl Strategy<Value = Vec<Profile>> {
    prop::collection::vec(
        (
            prop::sample::select(NAMES.as_slice()),
            prop::option::of(prop::sample::select(ACCOUNTS.as_slice())),
            prop::sample::select(["Kestrel", "Wren"].as_slice()),
        ),
        0..12,
    )
    .prop_map(|drawn| {
        drawn
            .into_iter()
            .enumerate()
            .map(|(index, (name, account, browser))| Profile {
                account: account.map(str::to_owned),
                account_name: account.map(|_| "Mira Okafor".to_owned()),
                browser: browser.to_owned(),
                ..signed_out(&format!("p{index:02}"), name)
            })
            .collect()
    })
}

fn any_words() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec("[aceiklnorstuüzΑθहिनがか\u{301}]{1,5}", 1..4)
}

fn ids(found: &[Found<'_>]) -> BTreeSet<ProfileId> {
    found.iter().map(|found| found.profile.id.clone()).collect()
}

fn plain(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'ü' => "u".to_owned(),
            'ά' => "α".to_owned(),
            'ή' => "η".to_owned(),
            'ё' => "е".to_owned(),
            '\u{301}' => String::new(),
            'が' => "か\u{3099}".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

fn holds_in_order(field: &str, letters: &str) -> bool {
    let field: String = field
        .to_lowercase()
        .chars()
        .map(|letter| if letter == 'ü' { 'u' } else { letter })
        .collect();
    let mut remaining = field.chars();
    letters
        .chars()
        .all(|letter| remaining.any(|candidate| candidate == letter))
}

proptest! {
    #[test]
    fn every_result_is_a_profile_of_the_input_found_once(
        profiles in any_profiles(),
        words in any_words(),
    ) {
        let found = search(&words.join(" "), &profiles);

        prop_assert!(found.iter().all(|found| profiles.iter().any(|profile| std::ptr::eq(profile, found.profile))));
        prop_assert_eq!(ids(&found).len(), found.len());
    }

    #[test]
    fn every_emphasised_range_lies_in_the_name_on_grapheme_boundaries_without_overlap(
        profiles in any_profiles(),
        words in any_words(),
    ) {
        for found in search(&words.join(" "), &profiles) {
            let name = &found.profile.name;
            let boundaries: BTreeSet<usize> = name
                .grapheme_indices(true)
                .map(|(start, _)| start)
                .chain([name.len()])
                .collect();
            for range in &found.emphasis {
                prop_assert!(range.start < range.end && range.end <= name.len());
                prop_assert!(boundaries.contains(&range.start) && boundaries.contains(&range.end), "{:?} in {:?}", range, name);
            }
            prop_assert!(found.emphasis.windows(2).all(|pair| pair[0].end < pair[1].start), "{:?}", found.emphasis);
        }
    }

    #[test]
    fn cutting_the_last_word_short_never_finds_fewer(
        profiles in any_profiles(),
        words in any_words(),
        cut in 0_usize..6,
    ) {
        let last = words.last().unwrap();
        let kept: String = last.chars().take(cut.min(last.chars().count())).collect();
        let mut shorter = words[..words.len() - 1].to_vec();
        shorter.push(kept);

        let narrow = ids(&search(&words.join(" "), &profiles));
        let wide = ids(&search(&shorter.join(" "), &profiles));

        prop_assert!(narrow.is_subset(&wide), "{:?} {:?}", words, shorter);
    }

    #[test]
    fn the_order_of_the_input_does_not_change_the_result(
        (profiles, shuffled) in any_profiles().prop_flat_map(|profiles| {
            let shuffled = Just(profiles.clone()).prop_shuffle();
            (Just(profiles), shuffled)
        }),
        words in any_words(),
    ) {
        let query = words.join(" ");

        prop_assert_eq!(search(&query, &profiles), search(&query, &shuffled));
    }

    #[test]
    fn three_or_more_letters_find_only_profiles_holding_them_in_order(
        profiles in any_profiles(),
        letters in "[aceiklnorstuz]{3,6}",
    ) {
        for found in search(&letters, &profiles) {
            let profile = found.profile;
            let fields = [
                Some(profile.name.as_str()),
                profile.account.as_deref(),
                profile.account_name.as_deref(),
                Some(profile.browser.as_str()),
            ];
            prop_assert!(
                fields.into_iter().flatten().any(|field| holds_in_order(field, &letters)),
                "{} found {}", letters, profile.name
            );
        }
    }

    #[test]
    fn sorting_yields_a_permutation_in_name_order(profiles in any_profiles()) {
        let mut sorted = profiles.clone();

        sort_by_name(&mut sorted);

        let keys: Vec<(String, ProfileId)> = sorted
            .iter()
            .map(|profile| (plain(&profile.name), profile.id.clone()))
            .collect();
        prop_assert!(keys.windows(2).all(|pair| pair[0] <= pair[1]));
        let mut before: Vec<ProfileId> = profiles.iter().map(|profile| profile.id.clone()).collect();
        let mut after: Vec<ProfileId> = sorted.iter().map(|profile| profile.id.clone()).collect();
        before.sort();
        after.sort();
        prop_assert_eq!(before, after);
    }
}
