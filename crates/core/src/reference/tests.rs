use std::collections::HashSet;
use std::path::PathBuf;

use proptest::prelude::*;

use crate::catalog::{Origin, Profile, Source};
use crate::fixture::{listed, profile_in};
use crate::installed::Command;
use crate::reference::{
    Named, ReferenceError, added_browser, added_reference, browser_named, named, profile_key,
    profile_named, profile_reference,
};
use crate::settings::BrowserId;
use crate::table::{Family, Sandbox};

const NATIVE_CHROME: &str = "/srv/wren/.config/google-chrome";
const FLATPAK_CHROME: &str = "/srv/wren/.var/app/com.google.Chrome/config/google-chrome";
const BRAVE: &str = "/srv/wren/.config/BraveSoftware/Brave-Browser";
const OLD_WOLF: &str = "/srv/wren/.librewolf";
const NEW_WOLF: &str = "/srv/wren/.config/librewolf/librewolf";
const THORNBURY: &str = "/srv/wren/.config/thornbury";
const HERON: &str = "/srv/wren/heron-data";

fn source(browser: &str, data_dir: &str, origin: Origin) -> Source {
    Source {
        browser: browser.to_owned(),
        family: Family::Chromium,
        launch: Family::Chromium.launch_arguments(),
        command: Command {
            program: PathBuf::from("/opt/wren/run"),
            leading_arguments: Vec::new(),
        },
        data_dir: PathBuf::from(data_dir),
        icon: None,
        origin,
    }
}

const fn listed_as(id: &'static str, sandbox: Option<Sandbox>, place: usize) -> Origin {
    Origin::Listed { id, sandbox, place }
}

fn machine() -> Vec<Source> {
    vec![
        source("Google Chrome", NATIVE_CHROME, listed_as("chrome", None, 0)),
        source(
            "Google Chrome (Flatpak)",
            FLATPAK_CHROME,
            listed_as("chrome", Some(Sandbox::Flatpak), 0),
        ),
        source("Brave", BRAVE, listed_as("brave", None, 0)),
        source("LibreWolf", OLD_WOLF, listed_as("librewolf", None, 1)),
        source("LibreWolf", NEW_WOLF, listed_as("librewolf", None, 0)),
        source("Thornbury Browser", THORNBURY, Origin::Unlisted),
        source("heron", HERON, Origin::Added(BrowserId(4))),
    ]
}

fn references(sources: &[Source]) -> Vec<String> {
    let held: Vec<&Source> = sources.iter().collect();
    named(&held)
        .into_iter()
        .map(|named| named.reference)
        .collect()
}

fn profile(data_dir: &str, selector: &str, name: &str, own: Option<&str>) -> Profile {
    Profile {
        id: profile_in(data_dir, selector),
        name: name.to_owned(),
        local_name: own.map(str::to_owned),
        ..listed(selector, name)
    }
}

fn catalog() -> Vec<Profile> {
    vec![
        profile(NATIVE_CHROME, "Default", "Ledger", None),
        profile(NATIVE_CHROME, "Profile 3", "Harbour", Some("Night shift")),
        profile(FLATPAK_CHROME, "Default", "Saltmarsh", None),
        profile(BRAVE, "Default", "Harbour", None),
        profile(BRAVE, "Profile 1", "Kiln", None),
        profile(BRAVE, "profile 1", "Kiln copy", None),
    ]
}

fn found<'p>(
    text: &str,
    sources: &[Source],
    profiles: &'p [Profile],
) -> Result<&'p Profile, ReferenceError> {
    let held: Vec<&Source> = sources.iter().collect();
    let named: Vec<Named<'_>> = named(&held);
    profile_named(text, &named, profiles)
}

fn id_of(found: Result<&Profile, ReferenceError>) -> (PathBuf, String) {
    let profile = found.unwrap();
    (
        profile.id.data_dir.clone(),
        profile.id.selector.to_string_lossy().into_owned(),
    )
}

fn at(data_dir: &str, selector: &str) -> (PathBuf, String) {
    (PathBuf::from(data_dir), selector.to_owned())
}

#[test]
fn a_browser_with_one_data_folder_is_named_by_its_table_id() {
    let sources = vec![source("Brave", BRAVE, listed_as("brave", None, 0))];

    assert_eq!(references(&sources), ["brave"]);
}

#[test]
fn each_install_kind_of_a_browser_with_several_is_named_by_its_kind() {
    assert_eq!(
        &references(&machine())[..2],
        ["chrome.native", "chrome.flatpak"]
    );
}

#[test]
fn folders_of_one_install_kind_are_numbered_where_the_table_lists_them() {
    assert_eq!(
        &references(&machine())[3..5],
        ["librewolf.native.2", "librewolf.native.1"]
    );
}

#[test]
fn an_unlisted_browser_is_named_by_its_name_in_lower_case_with_dashes() {
    assert_eq!(references(&machine())[5], "thornbury-browser");
}

#[test]
fn a_browser_added_by_hand_is_named_by_its_id() {
    assert_eq!(references(&machine())[6], "added.4");
}

#[test]
fn unlisted_browsers_sharing_a_name_or_holding_a_table_id_are_numbered() {
    let sources = vec![
        source("Chromium", "/srv/wren/.config/ungoogled", Origin::Unlisted),
        source("Osprey", "/srv/wren/.config/osprey", Origin::Unlisted),
        source("osprey", "/srv/wren/.osprey", Origin::Unlisted),
        source("Added", "/srv/wren/.added", Origin::Unlisted),
    ];

    assert_eq!(
        references(&sources),
        ["chromium-1", "osprey-1", "osprey-2", "added-1"]
    );
}

#[test]
fn a_longer_form_of_a_table_reference_is_taken_too_ignoring_case() {
    let sources = machine();
    let held: Vec<&Source> = sources.iter().collect();
    let named = named(&held);

    let taken: Vec<PathBuf> = ["Brave.Native", "brave.native.1", "CHROME.FLATPAK.1"]
        .into_iter()
        .map(|text| browser_named(text, &named).unwrap().source.data_dir.clone())
        .collect();

    assert_eq!(
        taken,
        [
            PathBuf::from(BRAVE),
            PathBuf::from(BRAVE),
            PathBuf::from(FLATPAK_CHROME)
        ]
    );
}

#[test]
fn the_bare_table_id_of_a_browser_with_several_folders_is_refused_naming_each_folders_reference() {
    let sources = machine();
    let held: Vec<&Source> = sources.iter().collect();
    let named = named(&held);

    assert_eq!(
        [
            browser_named("chrome", &named),
            browser_named("LibreWolf.Native", &named)
        ],
        [
            Err(ReferenceError::SeveralBrowsers {
                text: "chrome".to_owned(),
                matches: vec!["chrome.native".to_owned(), "chrome.flatpak".to_owned()],
            }),
            Err(ReferenceError::SeveralBrowsers {
                text: "LibreWolf.Native".to_owned(),
                matches: vec![
                    "librewolf.native.2".to_owned(),
                    "librewolf.native.1".to_owned()
                ],
            })
        ]
    );
}

#[test]
fn a_profile_under_a_table_id_with_several_folders_is_refused_naming_each_folders_reference() {
    let profiles = catalog();

    assert_eq!(
        found("chrome/Default", &machine(), &profiles),
        Err(ReferenceError::SeveralBrowsers {
            text: "chrome".to_owned(),
            matches: vec!["chrome.native".to_owned(), "chrome.flatpak".to_owned()],
        })
    );
}

#[test]
fn an_unlisted_browser_is_never_numbered_into_another_browsers_name() {
    let sources = vec![
        source("Osprey", "/srv/wren/.config/osprey", Origin::Unlisted),
        source("Osprey", "/srv/wren/.osprey", Origin::Unlisted),
        source("Osprey 1", "/srv/wren/.osprey-1", Origin::Unlisted),
    ];

    assert_eq!(references(&sources), ["osprey-2", "osprey-3", "osprey-1"]);
}

#[test]
fn a_browser_added_by_hand_is_read_back_from_its_reference() {
    assert_eq!(
        (
            added_browser(&added_reference(BrowserId(12))),
            added_browser("Added.3"),
            added_browser("added.x"),
            added_browser("brave"),
            added_browser("added.03")
        ),
        (Some(BrowserId(12)), Some(BrowserId(3)), None, None, None)
    );
}

#[test]
fn a_profile_is_referred_to_by_its_browser_and_its_key() {
    let sources = machine();
    let held: Vec<&Source> = sources.iter().collect();
    let named = named(&held);

    assert_eq!(
        profile_reference(&named, &catalog()[2]).as_deref(),
        Some("chrome.flatpak/Default")
    );
}

#[test]
fn a_profile_is_found_by_its_browser_and_its_key() {
    let profiles = catalog();

    assert_eq!(
        id_of(found("chrome.native/Profile 3", &machine(), &profiles)),
        at(NATIVE_CHROME, "Profile 3")
    );
}

#[test]
fn a_key_typed_exactly_wins_over_a_key_differing_only_in_case() {
    let profiles = catalog();

    assert_eq!(
        id_of(found("brave/profile 1", &machine(), &profiles)),
        at(BRAVE, "profile 1")
    );
}

#[test]
fn a_profile_is_found_by_its_own_name_or_the_browsers_ignoring_case() {
    let profiles = catalog();

    assert_eq!(
        [
            id_of(found("chrome.native/NIGHT SHIFT", &machine(), &profiles)),
            id_of(found("chrome.native/harbour", &machine(), &profiles)),
        ],
        [
            at(NATIVE_CHROME, "Profile 3"),
            at(NATIVE_CHROME, "Profile 3")
        ]
    );
}

#[test]
fn a_key_differing_only_in_case_from_two_keys_is_refused_naming_both() {
    let profiles = catalog();

    assert_eq!(
        found("brave/PROFILE 1", &machine(), &profiles),
        Err(ReferenceError::SeveralProfiles {
            text: "brave/PROFILE 1".to_owned(),
            matches: vec!["brave/Profile 1".to_owned(), "brave/profile 1".to_owned()],
        })
    );
}

#[test]
fn a_bare_name_matching_one_profile_on_the_machine_finds_it() {
    let profiles = catalog();

    assert_eq!(
        id_of(found("saltmarsh", &machine(), &profiles)),
        at(FLATPAK_CHROME, "Default")
    );
}

#[test]
fn a_bare_name_matching_several_profiles_is_refused_naming_each() {
    let profiles = catalog();

    assert_eq!(
        found("Harbour", &machine(), &profiles),
        Err(ReferenceError::SeveralProfiles {
            text: "Harbour".to_owned(),
            matches: vec![
                "chrome.native/Profile 3".to_owned(),
                "brave/Default".to_owned()
            ],
        })
    );
}

#[test]
fn a_bare_key_held_by_several_browsers_is_refused_naming_each() {
    let profiles = catalog();

    assert_eq!(
        found("default", &machine(), &profiles),
        Err(ReferenceError::SeveralProfiles {
            text: "default".to_owned(),
            matches: vec![
                "chrome.native/Default".to_owned(),
                "chrome.flatpak/Default".to_owned(),
                "brave/Default".to_owned()
            ],
        })
    );
}

#[test]
fn a_name_holding_a_slash_and_no_browser_before_it_is_read_as_a_bare_name() {
    let mut profiles = catalog();
    profiles.push(profile(BRAVE, "Profile 9", "Tide/Harbour", None));

    assert_eq!(
        id_of(found("tide/harbour", &machine(), &profiles)),
        at(BRAVE, "Profile 9")
    );
}

#[test]
fn a_profile_no_browser_holds_is_refused() {
    let profiles = catalog();

    assert_eq!(
        found("brave/Saltmarsh", &machine(), &profiles),
        Err(ReferenceError::NoProfile {
            text: "brave/Saltmarsh".to_owned()
        })
    );
}

#[test]
fn a_profile_whose_folder_lies_in_its_data_folder_is_keyed_by_the_folder_within_it() {
    let inside = profile(
        OLD_WOLF,
        "/srv/wren/.librewolf/q3m8.gullhaven",
        "Gullhaven",
        None,
    );
    let elsewhere = profile(OLD_WOLF, "/mnt/tide/kiln.default", "Kiln", None);

    assert_eq!(
        [profile_key(&inside.id), profile_key(&elsewhere.id)],
        ["q3m8.gullhaven", "/mnt/tide/kiln.default"]
    );
}

#[test]
fn a_profile_keyed_by_its_folder_within_the_data_folder_is_found_by_that_folder_or_the_whole_path()
{
    let profiles = vec![profile(
        OLD_WOLF,
        "/srv/wren/.librewolf/q3m8.gullhaven",
        "Gullhaven",
        None,
    )];

    assert_eq!(
        [
            id_of(found(
                "librewolf.native.2/Q3M8.Gullhaven",
                &machine(),
                &profiles
            )),
            id_of(found(
                "librewolf.native.2//srv/wren/.librewolf/q3m8.gullhaven",
                &machine(),
                &profiles
            )),
        ],
        [
            at(OLD_WOLF, "/srv/wren/.librewolf/q3m8.gullhaven"),
            at(OLD_WOLF, "/srv/wren/.librewolf/q3m8.gullhaven")
        ]
    );
}

#[derive(Debug, Clone)]
enum Found {
    Listed(&'static str, Option<Sandbox>, usize),
    Unlisted(&'static str),
    Added(u64),
}

fn any_found() -> impl Strategy<Value = Found> {
    prop_oneof![
        (
            prop::sample::select(vec!["chrome", "brave", "librewolf"]),
            prop::sample::select(vec![None, Some(Sandbox::Flatpak), Some(Sandbox::Snap)]),
            0_usize..3
        )
            .prop_map(|(id, sandbox, place)| Found::Listed(id, sandbox, place)),
        prop::sample::select(vec![
            "Osprey",
            "osprey",
            "Osprey 1",
            "Osprey-2",
            "Chrome",
            "Added",
            "!!",
            "Browser 1"
        ])
        .prop_map(Found::Unlisted),
        (1_u64..5).prop_map(Found::Added),
    ]
}

fn sources_of(found: &[Found]) -> Vec<Source> {
    let (mut places, mut ids) = (HashSet::new(), HashSet::new());
    found
        .iter()
        .filter(|each| match each {
            Found::Listed(id, sandbox, place) => places.insert((*id, *sandbox, *place)),
            Found::Added(id) => ids.insert(*id),
            Found::Unlisted(_) => true,
        })
        .enumerate()
        .map(|(at, each)| {
            let data_dir = format!("/srv/wren/data-{at}");
            match each {
                Found::Listed(id, sandbox, place) => {
                    source("Listed", &data_dir, listed_as(id, *sandbox, *place))
                }
                Found::Unlisted(name) => source(name, &data_dir, Origin::Unlisted),
                Found::Added(id) => source("heron", &data_dir, Origin::Added(BrowserId(*id))),
            }
        })
        .collect()
}

proptest! {
    #[test]
    fn every_browser_printed_is_named_once_and_its_reference_finds_it(
        found in prop::collection::vec(any_found(), 0..12)
    ) {
        let sources = sources_of(&found);
        let held: Vec<&Source> = sources.iter().collect();
        let named = named(&held);

        let printed: HashSet<&str> = named.iter().map(|each| each.reference.as_str()).collect();
        prop_assert_eq!(printed.len(), named.len());
        for each in &named {
            prop_assert_eq!(
                &browser_named(&each.reference, &named).unwrap().source.data_dir,
                &each.source.data_dir
            );
        }
    }

    #[test]
    fn every_profile_printed_is_found_again_by_its_reference(
        found in prop::collection::vec(any_found(), 1..8),
        keys in prop::collection::vec(
            prop::collection::btree_set(
                prop::sample::select(vec!["Default", "default", "Profile 1", "Tide/Harbour", "Kiln"]),
                0..4
            ),
            8
        ),
        names in prop::collection::vec(
            prop::sample::select(vec!["Default", "Kiln", "Harbour", "Profile 1"]),
            40
        ),
    ) {
        let sources = sources_of(&found);
        let profiles: Vec<Profile> = sources
            .iter()
            .zip(&keys)
            .flat_map(|(source, keys)| {
                keys.iter().map(|key| (source.data_dir.to_string_lossy().into_owned(), *key))
            })
            .zip(names.iter().cycle())
            .map(|((data_dir, key), name)| profile(&data_dir, key, name, Some(name)))
            .collect();
        let held: Vec<&Source> = sources.iter().collect();
        let named = named(&held);

        for each in &profiles {
            let reference = profile_reference(&named, each).unwrap();
            prop_assert_eq!(&profile_named(&reference, &named, &profiles).unwrap().id, &each.id);
        }
    }

    #[test]
    fn a_browser_added_by_hand_is_read_back_from_its_reference_whatever_its_id(id in any::<u64>()) {
        prop_assert_eq!(added_browser(&added_reference(BrowserId(id))), Some(BrowserId(id)));
    }
}
