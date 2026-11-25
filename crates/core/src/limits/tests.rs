use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::{Limits, PathError, SystemLimits, fitting, path_fits};

struct Counting;

impl SystemLimits for Counting {
    fn length(&self, text: &OsStr) -> usize {
        text.as_encoded_bytes().len()
    }

    fn limits(&self) -> Limits {
        Limits { name: 12, path: 40 }
    }
}

const ROOMY: Counting = Counting;

fn path_of(length: usize) -> PathBuf {
    let mut text = String::from("/");
    while text.len() < length {
        text.push(if text.len() % 11 == 0 { '/' } else { 'w' });
    }
    PathBuf::from(text)
}

#[test]
fn a_path_fits_up_to_the_systems_length_and_not_one_unit_past_it() {
    let fits = |length| path_fits(&ROOMY, &path_of(length)).is_ok();

    assert_eq!([fits(39), fits(40), fits(41)], [true, true, false]);
}

#[test]
fn a_path_past_the_systems_length_is_refused_as_too_long() {
    assert_eq!(
        path_fits(&ROOMY, &path_of(41)),
        Err(PathError::PathTooLong { path: path_of(41) })
    );
}

#[test]
fn a_name_in_a_path_fits_up_to_the_systems_length_and_not_one_unit_past_it() {
    let fits = |length| {
        let path = Path::new("/kiln").join("n".repeat(length)).join("tide");
        path_fits(&ROOMY, &path).is_ok()
    };

    assert_eq!([fits(11), fits(12), fits(13)], [true, true, false]);
}

#[test]
fn a_name_past_the_systems_length_is_refused_naming_that_name() {
    let path = Path::new("/kiln").join("n".repeat(13)).join("tide");

    assert_eq!(
        path_fits(&ROOMY, &path),
        Err(PathError::NameTooLong {
            path: path.clone(),
            name: "n".repeat(13).into(),
        })
    );
}

#[test]
fn fitting_keeps_the_longest_start_within_the_length_without_splitting_a_letter() {
    assert_eq!(fitting(&ROOMY, "abécd", 3), "ab");
}
