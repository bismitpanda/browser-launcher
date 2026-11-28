use std::collections::BTreeSet;

use proptest::prelude::*;

use crate::catalog::{Found, Profile, ProfileId};
use crate::fixture::{listed, profile, site};
use crate::launch::Link;
use crate::layout::Layout;
use crate::session::{Arriving, Step, View, arriving, default_selection, kept, moved, numbered};

fn pool(count: usize) -> Vec<Profile> {
    (0..count)
        .map(|index| listed(&format!("p{index:02}"), &format!("Profile {index:02}")))
        .collect()
}

fn zones(pool: &[Profile], pinned: usize, rest: usize) -> View<'_> {
    View::Zones {
        pinned: pool[..pinned].iter().collect(),
        rest: pool[pinned..pinned + rest].iter().collect(),
    }
}

fn found(pool: &[Profile], count: usize) -> View<'_> {
    View::Matches(
        pool[..count]
            .iter()
            .map(|profile| Found {
                profile,
                emphasis: Vec::new(),
            })
            .collect(),
    )
}

fn selector(profile: Option<&Profile>) -> String {
    profile.map_or_else(
        || "nothing".to_owned(),
        |profile| profile.id.selector.to_string_lossy().into_owned(),
    )
}

fn link() -> Link {
    "https://tessel.example/invoices/2291".parse().unwrap()
}

fn remembering(selector: &str) -> Layout {
    Layout {
        last_opened: vec![
            site("harbor.example", profile("p00")),
            site("tessel.example", profile(selector)),
        ],
        ..Layout::default()
    }
}

fn step(view: &View<'_>, columns: usize, from: &str, step: Step) -> String {
    selector(moved(view, columns, &profile(from), step))
}

#[test]
fn the_default_is_the_first_pin() {
    let pool = pool(6);

    assert_eq!(
        selector(default_selection(
            &zones(&pool, 2, 4),
            &Layout::default(),
            None
        )),
        "p00"
    );
}

#[test]
fn with_no_pin_the_default_is_the_first_of_the_list() {
    let pool = pool(6);
    let shown = View::Zones {
        pinned: Vec::new(),
        rest: pool[3..].iter().collect(),
    };

    assert_eq!(
        selector(default_selection(&shown, &Layout::default(), None)),
        "p03"
    );
}

#[test]
fn with_a_query_the_default_is_the_first_match() {
    let pool = pool(6);
    let shown = View::Matches(vec![
        Found {
            profile: &pool[4],
            emphasis: Vec::new(),
        },
        Found {
            profile: &pool[1],
            emphasis: Vec::new(),
        },
    ]);

    assert_eq!(
        selector(default_selection(&shown, &Layout::default(), None)),
        "p04"
    );
}

#[test]
fn with_a_link_the_default_is_the_profile_last_used_for_its_host() {
    let pool = pool(6);

    assert_eq!(
        selector(default_selection(
            &zones(&pool, 2, 4),
            &remembering("p04"),
            Some(&link())
        )),
        "p04"
    );
}

#[test]
fn a_link_whose_last_profile_is_not_shown_leaves_the_default_on_the_first_pin() {
    let pool = pool(6);

    assert_eq!(
        selector(default_selection(
            &zones(&pool, 2, 2),
            &remembering("p05"),
            Some(&link())
        )),
        "p00"
    );
}

#[test]
fn with_a_query_a_link_leaves_the_default_on_the_first_match() {
    let pool = pool(6);

    assert_eq!(
        selector(default_selection(
            &found(&pool, 5),
            &remembering("p03"),
            Some(&link())
        )),
        "p00"
    );
}

#[test]
fn nothing_shown_selects_nothing() {
    let pool = pool(0);

    assert_eq!(
        selector(default_selection(
            &zones(&pool, 0, 0),
            &Layout::default(),
            None
        )),
        "nothing"
    );
}

#[test]
fn a_selection_still_shown_stays_on_its_profile() {
    let pool = pool(6);

    assert_eq!(
        selector(kept(
            Some(&profile("p03")),
            &zones(&pool, 2, 4),
            &Layout::default(),
            None
        )),
        "p03"
    );
}

#[test]
fn a_selection_no_longer_shown_goes_to_the_default() {
    let pool = pool(6);

    assert_eq!(
        selector(kept(
            Some(&profile("p05")),
            &zones(&pool, 2, 2),
            &remembering("p02"),
            Some(&link())
        )),
        "p02"
    );
}

#[test]
fn no_selection_is_kept_as_the_default() {
    let pool = pool(6);

    assert_eq!(
        selector(kept(None, &zones(&pool, 0, 6), &Layout::default(), None)),
        "p00"
    );
}

#[test]
fn right_moves_along_a_row() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p06", Step::Right), "p07");
}

#[test]
fn right_at_the_end_of_a_row_goes_to_the_start_of_the_next() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p07", Step::Right), "p08");
}

#[test]
fn left_at_the_start_of_a_row_goes_to_the_end_of_the_previous() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p05", Step::Left), "p04");
}

#[test]
fn left_moves_along_a_row() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p07", Step::Left), "p06");
}

#[test]
fn the_pinned_section_wraps_onto_rows_of_the_columns() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p01", Step::Down), "p04");
}

#[test]
fn right_at_the_end_of_a_pin_row_goes_to_the_start_of_the_next_pin_row() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p02", Step::Right), "p03");
}

#[test]
fn down_keeps_the_column() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p06", Step::Down), "p09");
}

#[test]
fn down_onto_a_shorter_row_lands_on_its_last_item() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p10", Step::Down), "p12");
}

#[test]
fn down_from_the_last_pin_row_goes_to_the_first_row_of_the_list_at_the_same_column() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p04", Step::Down), "p06");
}

#[test]
fn up_from_the_first_row_of_the_list_goes_to_the_last_pin_row() {
    let pool = pool(13);

    assert_eq!(
        [
            step(&zones(&pool, 5, 8), 3, "p05", Step::Up),
            step(&zones(&pool, 5, 8), 3, "p07", Step::Up),
        ],
        ["p03", "p04"]
    );
}

#[test]
fn up_onto_a_shorter_pin_row_lands_on_its_last_item() {
    let pool = pool(8);

    assert_eq!(step(&zones(&pool, 2, 6), 3, "p04", Step::Up), "p01");
}

#[test]
fn up_keeps_the_column_between_rows_of_the_rest() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p11", Step::Up), "p08");
}

#[test]
fn with_no_pin_up_from_the_first_row_stays() {
    let pool = pool(6);

    assert_eq!(step(&zones(&pool, 0, 6), 3, "p01", Step::Up), "p01");
}

#[test]
fn a_move_off_an_edge_leaves_the_selection_where_it_is() {
    let pool = pool(13);
    let shown = zones(&pool, 5, 8);

    assert_eq!(
        [
            step(&shown, 3, "p00", Step::Left),
            step(&shown, 3, "p12", Step::Right),
            step(&shown, 3, "p02", Step::Up),
            step(&shown, 3, "p11", Step::Down),
        ],
        ["p00", "p12", "p02", "p11"]
    );
}

#[test]
fn matches_fill_rows_of_the_given_columns() {
    let pool = pool(5);

    assert_eq!(step(&found(&pool, 5), 2, "p01", Step::Down), "p03");
}

#[test]
fn no_columns_lays_one_profile_per_row() {
    let pool = pool(3);

    assert_eq!(step(&zones(&pool, 0, 3), 0, "p00", Step::Down), "p01");
}

#[test]
fn a_move_from_a_profile_not_shown_selects_nothing() {
    let pool = pool(6);

    assert_eq!(step(&zones(&pool, 2, 2), 3, "p05", Step::Right), "nothing");
}

fn selectors(profiles: &[&Profile]) -> Vec<String> {
    profiles
        .iter()
        .map(|profile| selector(Some(profile)))
        .collect()
}

#[test]
fn the_first_nine_pins_are_numbered_in_pin_order_across_their_rows() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 15, 5))),
        [
            "p00", "p01", "p02", "p03", "p04", "p05", "p06", "p07", "p08"
        ]
    );
}

#[test]
fn with_fewer_than_nine_pins_only_the_pins_are_numbered() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 3, 17))),
        ["p00", "p01", "p02"]
    );
}

#[test]
fn with_no_pin_nothing_in_the_list_is_numbered() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 0, 20))),
        Vec::<String>::new()
    );
}

#[test]
fn nothing_is_numbered_among_the_matches_of_a_query() {
    let pool = pool(12);

    assert_eq!(
        selectors(&numbered(&found(&pool, 12))),
        Vec::<String>::new()
    );
}

#[test]
fn an_arriving_link_starts_its_sites_rule_only_while_the_rules_profile_is_in_the_catalog() {
    let pool = pool(4);
    let ruling = |selector: &str| Layout {
        rules: vec![
            site("harbor.example", profile("p00")),
            site("tessel.example", profile(selector)),
        ],
        last_opened: vec![site("tessel.example", profile("p01"))],
        ..Layout::default()
    };
    let dropped = [site("tessel.example", profile("p09"))];
    let cases = [
        (ruling("p02"), &[][..], Arriving::ByRule(profile("p02"))),
        (ruling("p09"), &[][..], Arriving::RuleUnread),
        (remembering("p03"), &dropped[..], Arriving::RuleGone),
        (remembering("p03"), &dropped[..0], Arriving::Ask),
    ];

    for (layout, dropped, expected) in cases {
        assert_eq!(
            arriving(&link(), &layout, &pool, dropped),
            expected,
            "{layout:?} {dropped:?}"
        );
    }
}

#[derive(Debug, Clone, Copy)]
enum Shape {
    Zones { pinned: usize, rest: usize },
    Matches(usize),
}

fn any_shape() -> impl Strategy<Value = Shape> {
    prop_oneof![
        (0_usize..=14, 0_usize..=13).prop_map(|(pinned, rest)| Shape::Zones { pinned, rest }),
        (0_usize..=27).prop_map(Shape::Matches),
    ]
}

fn shaped(pool: &[Profile], shape: Shape) -> View<'_> {
    match shape {
        Shape::Zones { pinned, rest } => zones(pool, pinned, rest),
        Shape::Matches(count) => found(pool, count),
    }
}

fn any_step() -> impl Strategy<Value = Step> {
    prop::sample::select([Step::Left, Step::Right, Step::Up, Step::Down].as_slice())
}

fn position(shape: Shape, columns: usize, index: usize) -> (usize, usize) {
    match shape {
        Shape::Zones { pinned, .. } if index < pinned => (index / columns, index % columns),
        Shape::Zones { pinned, .. } => (
            pinned.div_ceil(columns) + (index - pinned) / columns,
            (index - pinned) % columns,
        ),
        Shape::Matches(_) => (index / columns, index % columns),
    }
}

fn index_of(shown: &View<'_>, id: &ProfileId) -> usize {
    shown
        .profiles()
        .iter()
        .position(|profile| profile.id == *id)
        .unwrap()
}

proptest! {
    #[test]
    fn the_numbered_profiles_are_the_first_pins_up_to_nine_and_nothing_else(
        shape in any_shape(),
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        let numbered = numbered(&shown);

        let pins = match shape {
            Shape::Zones { pinned, .. } => pinned,
            Shape::Matches(_) => 0,
        };
        prop_assert_eq!(numbered.len(), pins.min(9));
        prop_assert_eq!(numbered.as_slice(), &shown.profiles()[..numbered.len()]);
    }

    #[test]
    fn any_sequence_of_moves_keeps_the_selection_on_a_shown_profile(
        shape in any_shape(),
        columns in 1_usize..9,
        steps in prop::collection::vec(any_step(), 0..40),
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        let mut selected = default_selection(&shown, &Layout::default(), None);
        for step in steps {
            let Some(from) = selected else { break };
            selected = moved(&shown, columns, &from.id, step);
            prop_assert!(selected.is_some_and(|profile| shown.profiles().contains(&profile)));
        }
    }

    #[test]
    fn left_undoes_a_right_that_moved(
        shape in any_shape(),
        columns in 1_usize..9,
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        for profile in shown.profiles() {
            let right = moved(&shown, columns, &profile.id, Step::Right).unwrap();
            if right.id != profile.id {
                prop_assert_eq!(&moved(&shown, columns, &right.id, Step::Left).unwrap().id, &profile.id);
            }
        }
    }

    #[test]
    fn up_undoes_a_down_that_kept_the_column(
        shape in any_shape(),
        columns in 1_usize..9,
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        for profile in shown.profiles() {
            let down = moved(&shown, columns, &profile.id, Step::Down).unwrap();
            let (from_row, from_column) = position(shape, columns, index_of(&shown, &profile.id));
            let (to_row, to_column) = position(shape, columns, index_of(&shown, &down.id));
            if to_row != from_row && to_column == from_column {
                prop_assert_eq!(&moved(&shown, columns, &down.id, Step::Up).unwrap().id, &profile.id);
            }
        }
    }

    #[test]
    fn every_shown_profile_can_be_reached_from_every_other(
        shape in any_shape(),
        columns in 1_usize..9,
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        let every: BTreeSet<ProfileId> = shown.profiles().iter().map(|profile| profile.id.clone()).collect();
        for start in shown.profiles() {
            let mut reached = BTreeSet::from([start.id.clone()]);
            let mut waiting = vec![start.id.clone()];
            while let Some(from) = waiting.pop() {
                for step in [Step::Left, Step::Right, Step::Up, Step::Down] {
                    let to = moved(&shown, columns, &from, step).unwrap().id.clone();
                    if reached.insert(to.clone()) {
                        waiting.push(to);
                    }
                }
            }
            prop_assert_eq!(&reached, &every);
        }
    }
}
