use super::{Bound, name_count};

#[test]
fn a_paste_into_a_folder_name_keeps_the_whole_letters_whose_code_points_fit_the_room_left() {
    let value = format!("Kiln{} ledger", "w".repeat(40));
    let pasted = format!("Tidewater {} archive", "e\u{301}".repeat(50));

    assert_eq!(
        Bound::FolderName.kept(&value, 4..44, &pasted),
        format!("Tidewater {}", "e\u{301}".repeat(21))
    );
}

#[test]
fn a_paste_into_a_name_of_its_own_keeps_what_fits_its_sixty_four_letters() {
    assert_eq!(
        Bound::LocalName.kept(&"w".repeat(60), 60..60, "Okafors"),
        "Okaf"
    );
}

#[test]
fn a_name_shows_its_count_from_forty_eight_letters_against_its_bound() {
    assert_eq!(
        [47, 48, 64].map(|length| name_count(&"é".repeat(length), Bound::LocalName)),
        [None, Some("48/64".to_owned()), Some("64/64".to_owned())]
    );
}
