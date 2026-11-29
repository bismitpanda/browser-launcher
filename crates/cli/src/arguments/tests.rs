use std::path::PathBuf;

use browser_launcher_core::layout::FolderIcon;
use browser_launcher_core::settings::{SettingsEdit, SortBy, Spacing, Theme, WorkMark};
use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use crate::arguments::{
    Arguments, BrowserVerb, ChoiceError, FolderVerb, IconVerb, Key, Noun, ProfileVerb,
    StoredChoice, choice,
};

fn parsed(line: &[&str]) -> Result<Arguments, clap::Error> {
    Arguments::try_parse_from(std::iter::once("blauncher").chain(line.iter().copied()))
}

fn refusal(line: &[&str]) -> ErrorKind {
    parsed(line).unwrap_err().kind()
}

#[test]
fn the_command_line_is_well_formed() {
    Arguments::command().debug_assert();
}

#[test]
fn each_setting_is_read_from_its_key_and_value() {
    assert_eq!(
        [
            "theme=light",
            "spacing=comfortable",
            "sort-by=recently-used",
            "close-after-open=off",
            "work-mark=badge"
        ]
        .map(|text| choice(text).unwrap()),
        [
            SettingsEdit::ChooseTheme(Theme::Light),
            SettingsEdit::ChooseSpacing(Spacing::Comfortable),
            SettingsEdit::ChooseSortBy(SortBy::RecentlyUsed),
            SettingsEdit::SetCloseAfterLaunch(false),
            SettingsEdit::ChooseWorkMark(WorkMark::Badge),
        ]
    );
}

#[test]
fn a_setting_with_no_value_an_unknown_key_or_an_unknown_value_is_refused() {
    assert_eq!(
        ["theme", "colour=dark", "work-mark=badges", "sort-by=recent"]
            .map(|text| choice(text).unwrap_err()),
        [
            ChoiceError::NoValue,
            ChoiceError::UnknownKey("colour".to_owned()),
            ChoiceError::UnknownValue {
                key: "work-mark",
                choices: "badge, before-name or none",
                value: "badges".to_owned(),
            },
            ChoiceError::UnknownValue {
                key: "sort-by",
                choices: "name or recently-used",
                value: "recent".to_owned(),
            },
        ]
    );
}

#[test]
fn a_setting_the_launcher_does_not_have_is_refused_by_the_command_line() {
    assert_eq!(
        refusal(&["settings", "--set", "theme=dark", "colour=teal"]),
        ErrorKind::ValueValidation
    );
}

#[test]
fn reading_and_changing_settings_at_once_is_refused() {
    assert_eq!(
        refusal(&["settings", "--get", "--set", "theme=dark"]),
        ErrorKind::ArgumentConflict
    );
}

#[test]
fn one_setting_is_read_by_its_key() {
    let Noun::Settings(settings) = parsed(&["settings", "--get", "close-after-open"])
        .unwrap()
        .noun
    else {
        panic!("not the settings");
    };

    assert_eq!(
        (settings.get, settings.key),
        (true, Some(Key::CloseAfterOpen))
    );
}

#[test]
fn a_profile_edit_that_changes_nothing_is_refused() {
    assert_eq!(
        refusal(&["profile", "edit", "chrome/Default"]),
        ErrorKind::MissingRequiredArgument
    );
}

#[test]
fn opposite_changes_of_a_profile_are_refused_together() {
    assert_eq!(
        [
            refusal(&["profile", "edit", "Kiln", "--pin", "--unpin"]),
            refusal(&["profile", "edit", "Kiln", "--name", "Heron", "--no-name"]),
            refusal(&["profile", "edit", "Kiln", "--folder", "Tide", "--no-folder"]),
        ],
        [ErrorKind::ArgumentConflict; 3]
    );
}

#[test]
fn a_browsers_picture_is_set_from_the_path_given() {
    let Noun::Browser(BrowserVerb::Icon(IconVerb::Set(set))) = parsed(&[
        "browser",
        "icon",
        "set",
        "added.2",
        "--path",
        "/srv/heron.png",
    ])
    .unwrap()
    .noun
    else {
        panic!("not a picture set");
    };

    assert_eq!(
        (set.browser.as_str(), set.path),
        ("added.2", PathBuf::from("/srv/heron.png"))
    );
}

#[test]
fn setting_a_browsers_picture_without_a_path_is_refused() {
    assert_eq!(
        refusal(&["browser", "icon", "set", "added.2"]),
        ErrorKind::MissingRequiredArgument
    );
}

#[test]
fn a_browsers_picture_is_removed_by_the_browser_alone() {
    let Noun::Browser(BrowserVerb::Icon(IconVerb::Remove(remove))) =
        parsed(&["browser", "icon", "remove", "added.2"])
            .unwrap()
            .noun
    else {
        panic!("not a picture removed");
    };

    assert_eq!(remove.browser, "added.2");
}

#[test]
fn a_url_that_is_not_a_web_address_is_refused() {
    assert_eq!(
        refusal(&[
            "profile",
            "open",
            "Kiln",
            "--url",
            "ftp://ledger.larchmere.example/"
        ]),
        ErrorKind::ValueValidation
    );
}

#[test]
fn a_site_holding_a_path_is_refused() {
    assert_eq!(
        refusal(&[
            "rule",
            "set",
            "ledger.larchmere.example/accounts",
            "--profile",
            "Kiln"
        ]),
        ErrorKind::ValueValidation
    );
}

#[test]
fn a_folder_icon_is_one_of_the_icons_the_window_offers() {
    let Noun::Folder(FolderVerb::Add(add)) =
        parsed(&["folder", "add", "--name", "Kiln", "--icon", "shopping-bag"])
            .unwrap()
            .noun
    else {
        panic!("not a folder added");
    };

    assert_eq!(
        (
            add.icon,
            refusal(&["folder", "add", "--name", "Kiln", "--icon", "teapot"])
        ),
        (Some(FolderIcon::ShoppingBag), ErrorKind::InvalidValue)
    );
}

#[test]
fn the_json_flag_is_taken_after_the_noun_as_well() {
    let arguments = parsed(&["profile", "list", "--json"]).unwrap();

    assert!(arguments.json && matches!(arguments.noun, Noun::Profile(ProfileVerb::List(_))));
}

#[test]
fn a_browser_edit_naming_no_change_is_refused() {
    assert_eq!(
        [
            refusal(&["browser", "edit", "added.2"]),
            refusal(&["browser", "edit", "added.2", "--stored", "carry"]),
        ],
        [ErrorKind::MissingRequiredArgument; 2]
    );
}

#[test]
fn a_browser_edit_takes_each_change_and_what_becomes_of_what_is_kept() {
    let Noun::Browser(BrowserVerb::Edit(edit)) = parsed(&[
        "browser",
        "edit",
        "added.2",
        "--program",
        "/srv/heronwick",
        "--data-dir",
        "/srv/heron-moved",
        "--icon",
        "/srv/heron.png",
        "--stored",
        "drop",
    ])
    .unwrap()
    .noun
    else {
        panic!("not a browser edit");
    };

    assert_eq!(
        (
            edit.browser.as_str(),
            edit.program,
            edit.data_dir,
            edit.icon,
            edit.stored
        ),
        (
            "added.2",
            Some(PathBuf::from("/srv/heronwick")),
            Some(PathBuf::from("/srv/heron-moved")),
            Some(PathBuf::from("/srv/heron.png")),
            Some(StoredChoice::Drop)
        )
    );
}
