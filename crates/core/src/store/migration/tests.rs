use proptest::prelude::*;
use semver::Version;

use crate::store::compatible;
use crate::store::migration::{Line, Migration, steps};

fn release() -> impl Strategy<Value = Version> {
    (0_u64..3, 0_u64..3, 0_u64..3)
        .prop_map(|(major, minor, patch)| Version::new(major, minor, patch))
}

fn line() -> impl Strategy<Value = Line> {
    prop_oneof![
        3 => (0_u64..4).prop_map(Line::Minor),
        1 => (1_u64..3).prop_map(Line::Major),
    ]
}

proptest! {
    #[test]
    fn two_releases_share_a_line_exactly_when_the_caret_rule_of_the_older_accepts_the_newer(
        first in release(),
        second in release(),
    ) {
        let (older, newer) = if first <= second { (first, second) } else { (second, first) };

        prop_assert_eq!(
            Line::of(&older) == Line::of(&newer),
            compatible(&older, &newer),
            "{} and {}", older, newer
        );
    }

    #[test]
    fn a_walk_goes_step_by_step_from_its_start_to_its_end_in_no_more_steps_than_the_list_holds(
        listed in prop::collection::vec((line(), line()), 0..8),
        from in line(),
        to in line(),
    ) {
        let migrations: Vec<Migration> = listed
            .iter()
            .map(|&(from, to)| Migration::new(from, to, |_| Ok(())))
            .collect();

        if let Some(walk) = steps(&migrations, from, to) {
            prop_assert!(walk.len() <= migrations.len());
            prop_assert_eq!(walk.first().map(|step| step.from), Some(from));
            prop_assert_eq!(walk.last().map(|step| step.to), Some(to));
            for pair in walk.windows(2) {
                prop_assert_eq!(pair[1].from, pair[0].to);
            }
        }
    }
}
