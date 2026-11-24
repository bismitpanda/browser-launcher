use super::initials;

#[test]
fn initials_are_the_first_letters_of_the_first_two_words() {
    for (name, expected) in [
        ("Work", "W"),
        ("Client: Tessel", "CT"),
        ("Testing a second time", "TA"),
        ("Überprüfung", "Ü"),
        ("mary-jane watson", "MJ"),
        ("  ", ""),
    ] {
        assert_eq!(initials(name), expected, "for {name:?}");
    }
}
