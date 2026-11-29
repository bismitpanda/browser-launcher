use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use crate::catalog::ProfileId;
use crate::layout::{Count, FolderId, Item, Layout, LocalName, Move, Site, Stored, Use};

fn profile(data_dir: &str, selector: &str) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from(data_dir),
        selector: OsString::from(selector),
    }
}

fn old(selector: &str) -> ProfileId {
    profile("/srv/heron-data", selector)
}

fn new(selector: &str) -> ProfileId {
    profile("/srv/heron-moved", selector)
}

fn wren() -> ProfileId {
    profile("/srv/wren-data", "Default")
}

fn site(host: &str, profile: ProfileId) -> Site {
    Site {
        host: host.parse().unwrap(),
        profile,
    }
}

fn named(profile: ProfileId, name: &str) -> LocalName {
    LocalName {
        profile,
        name: name.to_owned(),
    }
}

fn used(hours: u64, count: u64) -> Use {
    Use {
        last: UNIX_EPOCH + Duration::from_hours(hours),
        count,
    }
}

fn moving() -> Move {
    Move {
        from: PathBuf::from("/srv/heron-data"),
        to: PathBuf::from("/srv/heron-moved"),
        profiles: vec![new("Default"), new("Profile 9")],
    }
}

fn arranged() -> Layout {
    Layout {
        pinned: vec![old("Default"), wren(), old("Profile 3")],
        names: vec![
            named(old("Default"), "Night shift"),
            named(old("Profile 3"), "Moorland"),
        ],
        filed: BTreeMap::from([
            (old("Default"), FolderId(1)),
            (old("Profile 3"), FolderId(2)),
        ]),
        uses: BTreeMap::from([(old("Default"), used(400_000, 7))]),
        rules: vec![
            site("heron.larchmere.example", old("Default")),
            site("fern.larchmere.example", old("Profile 3")),
            site("wren.larchmere.example", wren()),
        ],
        last_opened: vec![site("heron.larchmere.example", old("Default"))],
        ..Layout::default()
    }
}

#[test]
fn carrying_moves_each_item_to_the_profile_with_the_same_key_in_the_new_folder_and_drops_the_rest()
{
    assert_eq!(
        moving().applied(&arranged(), Stored::Carry),
        Layout {
            pinned: vec![new("Default"), wren()],
            names: vec![named(new("Default"), "Night shift")],
            filed: BTreeMap::from([(new("Default"), FolderId(1))]),
            uses: BTreeMap::from([(new("Default"), used(400_000, 7))]),
            rules: vec![
                site("heron.larchmere.example", new("Default")),
                site("wren.larchmere.example", wren()),
            ],
            last_opened: vec![site("heron.larchmere.example", new("Default"))],
            ..Layout::default()
        }
    );
}

#[test]
fn dropping_removes_every_item_of_the_old_folder_and_keeps_the_others() {
    assert_eq!(
        moving().applied(&arranged(), Stored::Drop),
        Layout {
            pinned: vec![wren()],
            rules: vec![site("wren.larchmere.example", wren())],
            ..Layout::default()
        }
    );
}

#[test]
fn the_counts_give_each_kind_kept_and_how_many_have_the_same_profile_in_the_new_folder() {
    let count = |item, stored, carried| Count {
        item,
        stored,
        carried,
    };

    assert_eq!(
        moving().counts(&arranged()),
        [
            count(Item::Pin, 2, 1),
            count(Item::Name, 2, 1),
            count(Item::Filing, 2, 1),
            count(Item::Rule, 2, 1),
            count(Item::Use, 1, 1),
            count(Item::LastOpened, 1, 1),
        ]
    );
}

#[test]
fn an_item_the_new_profile_already_has_stays_and_the_one_carried_to_it_is_dropped() {
    let layout = Layout {
        pinned: vec![old("Default"), new("Default")],
        names: vec![
            named(old("Default"), "Night shift"),
            named(new("Default"), "Saltwater"),
        ],
        filed: BTreeMap::from([(old("Default"), FolderId(1)), (new("Default"), FolderId(3))]),
        ..Layout::default()
    };

    assert_eq!(
        (
            moving().applied(&layout, Stored::Carry),
            moving()
                .counts(&layout)
                .iter()
                .map(|count| count.carried)
                .collect::<Vec<_>>()
        ),
        (
            Layout {
                pinned: vec![new("Default")],
                names: vec![named(new("Default"), "Saltwater")],
                filed: BTreeMap::from([(new("Default"), FolderId(3))]),
                ..Layout::default()
            },
            vec![0, 0, 0]
        )
    );
}

#[test]
fn a_profile_folder_inside_the_data_folder_is_matched_by_its_path_within_it() {
    let moving = Move {
        from: PathBuf::from("/srv/fox-data"),
        to: PathBuf::from("/srv/fox-moved"),
        profiles: vec![profile("/srv/fox-moved", "/srv/fox-moved/q3m8.gullhaven")],
    };
    let layout = Layout {
        pinned: vec![profile("/srv/fox-data", "/srv/fox-data/q3m8.gullhaven")],
        ..Layout::default()
    };

    assert_eq!(
        moving.applied(&layout, Stored::Carry).pinned,
        [profile("/srv/fox-moved", "/srv/fox-moved/q3m8.gullhaven")]
    );
}
