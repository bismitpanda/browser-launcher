use super::words_to_match;

#[test]
fn a_query_of_256_letters_is_matched() {
    assert_eq!(
        words_to_match(&"a".repeat(256)),
        Some(vec!["a".repeat(256)])
    );
}

#[test]
fn a_query_of_257_letters_matches_nothing() {
    assert_eq!(words_to_match(&"a".repeat(257)), None);
}

#[test]
fn a_query_that_folding_lengthens_past_the_bound_is_still_matched() {
    let syllables = "한".repeat(200);

    assert_eq!(words_to_match(&syllables).map(|words| words.len()), Some(1));
}

#[test]
fn the_bound_counts_the_query_as_given_with_its_spaces() {
    assert_eq!(
        words_to_match(&format!("{} {}", "a".repeat(128), "b".repeat(128))),
        None
    );
}

#[test]
fn each_word_of_the_query_is_folded_on_its_own() {
    assert_eq!(
        words_to_match(" Harbor\tZÉD "),
        Some(vec!["harbor".to_owned(), "zed".to_owned()])
    );
}

#[test]
fn a_blank_query_has_no_word_to_match() {
    assert_eq!(words_to_match(" \t "), Some(Vec::new()));
}
