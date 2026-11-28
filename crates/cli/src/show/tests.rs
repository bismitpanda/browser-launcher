use serde_json::json;

use crate::run::Done;
use crate::show::{Shown, Table, settings_shown};

fn table(header: Option<Vec<&'static str>>, rows: &[&[&str]]) -> Table {
    Table {
        header,
        rows: rows
            .iter()
            .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
            .collect(),
        json: json!([{ "name": "Kiln" }]),
    }
}

#[test]
fn columns_are_as_wide_as_their_widest_cell_counted_in_letters() {
    let shown = Shown::from(table(
        Some(vec!["Folder", "Icon"]),
        &[&["Łódź", "leaf"], &["Kiln Yard", ""]],
    ));

    assert_eq!(
        shown.done(false).out,
        "Folder     Icon\nŁódź       leaf\nKiln Yard\n"
    );
}

#[test]
fn an_empty_list_prints_nothing_without_json_and_its_json_with_it() {
    let empty = || Table {
        json: json!([]),
        ..table(Some(vec!["Folder"]), &[])
    };

    assert_eq!(
        (
            Shown::from(empty()).done(false),
            Shown::from(empty()).done(true).out
        ),
        (Done::default(), "[]\n".to_owned())
    );
}

#[test]
fn json_is_printed_indented_on_lines_of_its_own() {
    let shown = Shown::from(table(Some(vec!["Folder"]), &[&["Kiln"]]));

    assert_eq!(
        shown.done(true).out,
        "[\n  {\n    \"name\": \"Kiln\"\n  }\n]\n"
    );
}

#[test]
fn one_setting_asked_for_prints_its_value_alone() {
    assert_eq!(
        settings_shown(&[("theme", "dark")], true).done(false).out,
        "dark\n"
    );
}
