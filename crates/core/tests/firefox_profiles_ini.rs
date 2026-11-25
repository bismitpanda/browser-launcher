use std::path::{Path, PathBuf};

use browser_launcher_core::firefox::{
    FirefoxProfile, ListedProfiles, ProfilesIniError, SkippedProfile, parse_profiles_ini,
};
use proptest::prelude::*;

const BROWSER_DIR: &str = "/srv/quillmere";

const FIXTURE: &str = "\
[Install8C2D41E07A5F3B96]
Default=Profiles/qv7rt2mn.Lantern
Locked=1

[Profile2]
Name=Errands
IsRelative=0
Path=ELSEWHERE
StoreID=5be0c1a4

[Profile0]
Name=Lantern Studio
IsRelative=1
Path=Profiles/qv7rt2mn.Lantern
StoreID=77d0e3b2
ZenAvatarPath=chrome://browser/content/zen-avatars/avatar-32.svg

[Profile1]
Name=Ferry Timetables
IsRelative=1
Path=Profiles/hb48sd1c.Ferry
Default=1
StoreID=e81f9a06

[General]
StartWithLastProfile=1
Version=2
";

fn browser_dir() -> &'static Path {
    Path::new(BROWSER_DIR)
}

fn elsewhere() -> PathBuf {
    std::env::temp_dir()
        .join("elsewhere")
        .join("kx93wz.Errands")
}

fn fixture() -> String {
    FIXTURE.replace("ELSEWHERE", &elsewhere().display().to_string())
}

fn listed(document: &str) -> ListedProfiles {
    parse_profiles_ini(document.as_bytes(), browser_dir()).unwrap()
}

fn parse(document: &str) -> Vec<FirefoxProfile> {
    let ListedProfiles { profiles, skipped } = listed(document);
    assert_eq!(skipped, []);
    profiles
}

fn only_profile(section: &str) -> FirefoxProfile {
    let mut profiles = parse(&format!("[Profile4]\n{section}"));
    assert_eq!(profiles.len(), 1);
    profiles.remove(0)
}

fn names(document: &str) -> Vec<String> {
    parse(document)
        .into_iter()
        .map(|profile| profile.name)
        .collect()
}

#[test]
fn every_field_of_every_profile_comes_from_its_section() {
    assert_eq!(
        parse(&fixture()),
        vec![
            FirefoxProfile {
                name: "Lantern Studio".to_owned(),
                directory: browser_dir().join("Profiles").join("qv7rt2mn.Lantern"),
                is_default: true,
                avatar: None,
                theme_foreground: None,
                theme_background: None,
            },
            FirefoxProfile {
                name: "Ferry Timetables".to_owned(),
                directory: browser_dir().join("Profiles").join("hb48sd1c.Ferry"),
                is_default: true,
                avatar: None,
                theme_foreground: None,
                theme_background: None,
            },
            FirefoxProfile {
                name: "Errands".to_owned(),
                directory: elsewhere(),
                is_default: false,
                avatar: None,
                theme_foreground: None,
                theme_background: None,
            },
        ]
    );
}

#[test]
fn a_relative_path_is_joined_with_the_separator_of_the_running_system() {
    let profile = only_profile("IsRelative=1\nPath=Profiles/hb48sd1c.Ferry\n");

    assert_eq!(
        profile.directory.as_os_str(),
        browser_dir()
            .join("Profiles")
            .join("hb48sd1c.Ferry")
            .as_os_str()
    );
}

#[test]
fn a_missing_relative_flag_reads_as_relative() {
    assert_eq!(
        only_profile("Path=Profiles/hb48sd1c.Ferry\n").directory,
        browser_dir().join("Profiles").join("hb48sd1c.Ferry")
    );
}

#[test]
fn a_relative_flag_other_than_zero_or_one_reads_as_relative() {
    for flag in ["", "yes", "2", "false"] {
        assert_eq!(
            only_profile(&format!(
                "IsRelative={flag}\nPath=Profiles/hb48sd1c.Ferry\n"
            ))
            .directory,
            browser_dir().join("Profiles").join("hb48sd1c.Ferry"),
            "{flag:?}"
        );
    }
}

#[test]
fn a_profile_without_a_name_is_named_by_the_last_component_of_its_path() {
    assert_eq!(
        only_profile("IsRelative=1\nPath=Profiles/hb48sd1c.Ferry\n").name,
        "hb48sd1c.Ferry"
    );
}

#[test]
fn a_profile_with_a_blank_name_is_named_by_the_last_component_of_its_path() {
    assert_eq!(
        only_profile(&format!(
            "Name=   \nIsRelative=0\nPath={}\n",
            elsewhere().display()
        ))
        .name,
        "kx93wz.Errands"
    );
}

#[test]
fn a_nameless_profile_whose_path_ends_in_a_parent_reference_is_named_by_its_path() {
    assert_eq!(
        only_profile("IsRelative=1\nPath=Profiles/..\n").name,
        "Profiles/.."
    );
}

#[test]
fn a_profile_whose_path_is_marked_absolute_and_is_not_is_skipped_with_its_name_and_path() {
    assert_eq!(
        listed(
            "[Profile0]\nName=Lantern Studio\nIsRelative=0\nPath=Profiles/qv7rt2mn.Lantern\n\n\
             [Profile1]\nName=Ferry Timetables\nPath=Profiles/hb48sd1c.Ferry\n"
        ),
        ListedProfiles {
            profiles: vec![FirefoxProfile {
                name: "Ferry Timetables".to_owned(),
                directory: browser_dir().join("Profiles").join("hb48sd1c.Ferry"),
                is_default: false,
                avatar: None,
                theme_foreground: None,
                theme_background: None,
            }],
            skipped: vec![SkippedProfile {
                name: "Lantern Studio".to_owned(),
                written: "Profiles/qv7rt2mn.Lantern".to_owned(),
            }],
        }
    );
}

#[test]
fn a_nameless_profile_skipped_for_its_path_is_named_by_the_last_component_of_its_path() {
    assert_eq!(
        listed("[Profile0]\nIsRelative=0\nPath=Profiles/qv7rt2mn.Lantern\n").skipped,
        [SkippedProfile {
            name: "qv7rt2mn.Lantern".to_owned(),
            written: "Profiles/qv7rt2mn.Lantern".to_owned(),
        }]
    );
}

#[test]
fn a_profile_section_without_a_path_is_left_out() {
    assert_eq!(
        names(
            "[Profile0]\nName=Lantern Studio\nIsRelative=1\nDefault=1\n\n\
             [Profile1]\nName=Ferry Timetables\nPath=Profiles/hb48sd1c.Ferry\n"
        ),
        ["Ferry Timetables"]
    );
}

#[test]
fn a_profile_section_with_a_blank_path_is_left_out() {
    assert_eq!(
        parse("[Profile0]\nName=Lantern Studio\nIsRelative=1\nPath=  \n"),
        Vec::new()
    );
}

#[test]
fn a_profile_without_a_default_flag_is_not_the_default() {
    let profile = only_profile("Name=Ferry Timetables\nPath=Profiles/hb48sd1c.Ferry\n");

    assert!(!profile.is_default);
}

#[test]
fn a_default_flag_other_than_one_does_not_mark_the_default() {
    for flag in ["0", "yes", "true", "11"] {
        assert!(
            !only_profile(&format!("Path=Profiles/hb48sd1c.Ferry\nDefault={flag}\n")).is_default,
            "{flag:?}"
        );
    }
}

#[test]
fn an_install_default_naming_another_path_marks_no_profile() {
    let profiles = parse(
        "[InstallA1B2C3D4E5F60718]\nDefault=Profiles/zz00yy11.Elsewhere\n\n\
         [Profile0]\nPath=Profiles/hb48sd1c.Ferry\n",
    );

    assert!(!profiles[0].is_default);
}

#[test]
fn a_default_path_outside_an_install_section_marks_no_profile() {
    let profiles = parse(
        "[General]\nDefault=Profiles/hb48sd1c.Ferry\n\n\
         [Profile0]\nPath=Profiles/hb48sd1c.Ferry\n",
    );

    assert!(!profiles[0].is_default);
}

#[test]
fn a_section_named_profile_without_a_plain_number_names_no_profile() {
    for name in [
        "Profile",
        "Profile01",
        "Profile+1",
        "Profile-1",
        "Profile 1",
        "Profile1a",
        "profile1",
        "Profile99999999999999999999999",
    ] {
        assert_eq!(
            parse(&format!("[{name}]\nPath=Profiles/hb48sd1c.Ferry\n")),
            Vec::new(),
            "{name}"
        );
    }
}

#[test]
fn a_section_written_twice_is_read_as_one_with_the_later_value_of_each_key() {
    assert_eq!(
        parse(
            "[Profile3]\nName=Lantern Studio\nPath=Profiles/qv7rt2mn.Lantern\n\n\
             [Profile3]\nName=Ferry Timetables\nStoreID=e81f9a06\n"
        ),
        vec![FirefoxProfile {
            name: "Ferry Timetables".to_owned(),
            directory: browser_dir().join("Profiles").join("qv7rt2mn.Lantern"),
            is_default: false,
            avatar: None,
            theme_foreground: None,
            theme_background: None,
        }]
    );
}

#[test]
fn headers_keys_and_values_are_read_without_the_spaces_around_them() {
    assert_eq!(
        parse(&format!(
            "  [Profile0]  \n  Name =  Ferry Timetables \n\tIsRelative = 0\t\n \
             Path = {} \n StoreID =  e81f9a06 \n Default = 1 \n",
            elsewhere().display()
        )),
        vec![FirefoxProfile {
            name: "Ferry Timetables".to_owned(),
            directory: elsewhere(),
            is_default: true,
            avatar: None,
            theme_foreground: None,
            theme_background: None,
        }]
    );
}

#[test]
fn keys_under_a_malformed_section_header_belong_to_no_section() {
    assert_eq!(
        names(
            "[Profile0]\nName=Lantern Studio\nPath=Profiles/qv7rt2mn.Lantern\n\
             [Profile1\nName=Ferry Timetables\nPath=Profiles/hb48sd1c.Ferry\n"
        ),
        ["Lantern Studio"]
    );
}

#[test]
fn a_leading_byte_order_mark_does_not_hide_the_first_section() {
    assert_eq!(
        names("\u{feff}[Profile0]\nName=Lantern Studio\nPath=Profiles/qv7rt2mn.Lantern\n"),
        ["Lantern Studio"]
    );
}

#[test]
fn a_file_with_windows_line_endings_reads_as_with_plain_ones() {
    assert_eq!(parse(&fixture().replace('\n', "\r\n")), parse(&fixture()));
}

#[test]
fn a_document_that_is_not_utf8_text_is_refused_as_such() {
    assert!(matches!(
        parse_profiles_ini(
            b"[Profile0]\nName=Caf\xe9\nPath=Profiles/x\n",
            browser_dir()
        ),
        Err(ProfilesIniError::NotText(_))
    ));
}

#[test]
fn a_document_without_any_section_is_refused_as_such() {
    for document in [
        "",
        "\n\n",
        "Name=Lantern Studio\nPath=Profiles/qv7rt2mn.Lantern\n",
        "[Profile0\nPath=Profiles/qv7rt2mn.Lantern\n",
    ] {
        assert!(
            matches!(
                parse_profiles_ini(document.as_bytes(), browser_dir()),
                Err(ProfilesIniError::NoSection)
            ),
            "{document:?}"
        );
    }
}

#[test]
fn a_document_whose_sections_name_no_profile_is_an_empty_list() {
    for document in [
        "[General]\nStartWithLastProfile=0\nVersion=2\n\n[Install8C2D41E07A5F3B96]\n",
        "[Install8C2D41E07A5F3B96]\n",
    ] {
        assert_eq!(parse(document), Vec::new(), "{document:?}");
    }
}

proptest! {
    #[test]
    fn profiles_are_listed_by_section_number_whatever_order_the_file_holds_them_in(
        written in prop::collection::btree_set(0..40_usize, 0..12)
            .prop_map(|numbers| numbers.into_iter().collect::<Vec<_>>())
            .prop_shuffle(),
    ) {
        let document: String = std::iter::once("[General]\nVersion=2\n".to_owned())
            .chain(written.iter().map(|number| {
                format!("[Profile{number}]\nPath=Profiles/p{number}\n")
            }))
            .collect();
        let mut numbers = written;
        numbers.sort_unstable();
        let expected: Vec<PathBuf> = numbers
            .iter()
            .map(|number| browser_dir().join("Profiles").join(format!("p{number}")))
            .collect();

        let read: Vec<PathBuf> = parse(&document)
            .into_iter()
            .map(|profile| profile.directory)
            .collect();
        prop_assert_eq!(read, expected);
    }
}
