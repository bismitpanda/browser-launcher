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

fn zones(pool: &[Profile], quick: usize, rest: usize) -> View<'_> {
    View::Zones {
        quick: pool[..quick].iter().collect(),
        rest: pool[quick..quick + rest].iter().collect(),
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
fn the_default_is_the_first_of_the_quick_row() {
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
fn with_no_quick_row_the_default_is_the_first_of_the_rest() {
    let pool = pool(6);
    let shown = View::Zones {
        quick: Vec::new(),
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
fn a_link_whose_last_profile_is_not_shown_leaves_the_default_on_the_quick_row() {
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
fn the_quick_row_stays_one_row_wider_than_the_columns() {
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
fn down_from_the_quick_row_beyond_the_columns_lands_on_the_end_of_the_first_row_of_the_rest() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p04", Step::Down), "p07");
}

#[test]
fn up_from_the_first_row_of_the_rest_goes_to_the_quick_row_at_the_same_column() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p06", Step::Up), "p01");
}

#[test]
fn up_onto_a_shorter_quick_row_lands_on_its_last_item() {
    let pool = pool(8);

    assert_eq!(step(&zones(&pool, 2, 6), 3, "p04", Step::Up), "p01");
}

#[test]
fn up_keeps_the_column_between_rows_of_the_rest() {
    let pool = pool(13);

    assert_eq!(step(&zones(&pool, 5, 8), 3, "p11", Step::Up), "p08");
}

#[test]
fn with_no_quick_row_up_from_the_first_row_stays() {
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
            step(&shown, 3, "p03", Step::Up),
            step(&shown, 3, "p11", Step::Down),
        ],
        ["p00", "p12", "p03", "p11"]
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
fn the_numbers_run_across_rows_in_reading_order_and_stop_at_nine() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 5, 15), 5, 0..4)),
        [
            "p00", "p01", "p02", "p03", "p04", "p05", "p06", "p07", "p08"
        ]
    );
}

#[test]
fn the_numbers_start_at_the_first_row_in_view() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 4, 16), 6, 1..4)),
        [
            "p04", "p05", "p06", "p07", "p08", "p09", "p10", "p11", "p12"
        ]
    );
}

#[test]
fn a_row_out_of_view_takes_no_number() {
    let pool = pool(20);

    assert_eq!(
        selectors(&numbered(&zones(&pool, 3, 17), 7, 0..1)),
        ["p00", "p01", "p02"]
    );
}

#[test]
fn the_matches_of_a_query_are_numbered_by_the_same_rule() {
    let pool = pool(12);

    assert_eq!(
        selectors(&numbered(&found(&pool, 12), 4, 1..3)),
        ["p04", "p05", "p06", "p07", "p08", "p09", "p10", "p11"]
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
    Zones { quick: usize, rest: usize },
    Matches(usize),
}

fn any_shape() -> impl Strategy<Value = Shape> {
    prop_oneof![
        (0_usize..=7, 0_usize..=20).prop_map(|(quick, rest)| Shape::Zones { quick, rest }),
        (0_usize..=27).prop_map(Shape::Matches),
    ]
}

fn shaped(pool: &[Profile], shape: Shape) -> View<'_> {
    match shape {
        Shape::Zones { quick, rest } => zones(pool, quick, rest),
        Shape::Matches(count) => found(pool, count),
    }
}

fn any_step() -> impl Strategy<Value = Step> {
    prop::sample::select([Step::Left, Step::Right, Step::Up, Step::Down].as_slice())
}

fn position(shape: Shape, columns: usize, index: usize) -> (usize, usize) {
    match shape {
        Shape::Zones { quick, .. } if index < quick => (0, index),
        Shape::Zones { quick, .. } => (
            usize::from(quick > 0) + (index - quick) / columns,
            (index - quick) % columns,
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
    fn the_numbered_profiles_are_at_most_nine_shown_in_a_row_of_the_view(
        shape in any_shape(),
        columns in 1_usize..9,
        first in 0_usize..6,
        rows in 0_usize..6,
    ) {
        let pool = pool(28);
        let shown = shaped(&pool, shape);
        let numbered = numbered(&shown, columns, first..first + rows);

        prop_assert!(numbered.len() <= 9);
        let every = shown.profiles();
        let at = numbered.first().map_or(0, |profile| index_of(&shown, &profile.id));
        prop_assert_eq!(&every[at..at + numbered.len()], numbered.as_slice());
        for profile in &numbered {
            let (row, _) = position(shape, columns, index_of(&shown, &profile.id));
            prop_assert!((first..first + rows).contains(&row));
        }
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
