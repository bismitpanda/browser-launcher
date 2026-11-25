use super::Bound;

#[test]
fn a_paste_into_a_folder_name_keeps_the_whole_letters_whose_code_points_fit_the_room_left() {
    let value = format!("Kiln{} ledger", "w".repeat(40));
    let pasted = format!("Tidewater {} archive", "e\u{301}".repeat(50));

    assert_eq!(
        Bound::FolderName.kept(&value, 4..44, &pasted),
        format!("Tidewater {}", "e\u{301}".repeat(21))
    );
}
