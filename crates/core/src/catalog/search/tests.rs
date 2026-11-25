use super::words_to_match;

fn words(query: &str, longest: usize) -> Option<Vec<String>> {
    words_to_match(query, longest)
}

#[test]
fn a_query_of_256_letters_is_matched() {
    assert_eq!(words(&"a".repeat(256), 300), Some(vec!["a".repeat(256)]));
}

#[test]
fn a_query_of_257_letters_matches_nothing() {
    assert_eq!(words(&"a".repeat(257), 300), None);
}

#[test]
fn a_query_that_folding_lengthens_past_the_bound_is_still_matched() {
    let syllables = "한".repeat(200);

    assert_eq!(words(&syllables, 1_000).map(|words| words.len()), Some(1));
}

#[test]
fn the_bound_counts_the_query_as_given_with_its_spaces() {
    assert_eq!(
        words(&format!("{} {}", "a".repeat(128), "b".repeat(128)), 300),
        None
    );
}

#[test]
fn a_word_as_long_as_the_longest_field_is_matched() {
    assert_eq!(
        words("Harbor Zed", 6),
        Some(vec!["harbor".to_owned(), "zed".to_owned()])
    );
}

#[test]
fn a_word_longer_than_the_longest_field_matches_nothing() {
    assert_eq!(words("Harbors Zed", 6), None);
}

#[test]
fn a_blank_query_has_no_word_to_match() {
    assert_eq!(words(" \t ", 0), Some(Vec::new()));
}
