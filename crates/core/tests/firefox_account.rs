use std::fs;

use browser_launcher_core::firefox::signed_in_address;
use tempfile::TempDir;

fn signed_in(document: &str) -> Option<String> {
    let profile = TempDir::new().unwrap();
    fs::write(profile.path().join("signedInUser.json"), document).unwrap();
    signed_in_address(profile.path())
}

const SIGNED_IN: &str = r#"{
  "version": 1,
  "accountData": {
    "email": "tamsin.okoro@birchgate.example",
    "uid": "3f9a1c7e5b2d48e0a6c4f1b9d8e7a2c3",
    "sessionToken": "0d3c5e7a9b1f2e4d6c8a0b2d4f6e8a1c3e5b7d9f1a3c5e7b9d1f3a5c7e9b1d3f",
    "verified": true,
    "profile": { "displayName": "Tamsin Okoro" }
  }
}"#;

#[test]
fn a_signed_in_profile_gives_its_accounts_address() {
    assert_eq!(
        signed_in(SIGNED_IN),
        Some("tamsin.okoro@birchgate.example".to_owned())
    );
}

#[test]
fn a_profile_with_no_account_file_gives_no_address() {
    let profile = TempDir::new().unwrap();

    assert_eq!(signed_in_address(profile.path()), None);
}

#[test]
fn an_account_file_without_an_account_id_gives_no_address() {
    assert_eq!(
        signed_in(
            r#"{ "version": 1, "accountData": { "email": "tamsin.okoro@birchgate.example", "uid": "" } }"#
        ),
        None
    );
}

#[test]
fn an_account_file_of_another_format_version_gives_no_address() {
    assert_eq!(
        signed_in(&SIGNED_IN.replace("\"version\": 1", "\"version\": 2")),
        None
    );
}

#[test]
fn an_account_file_that_is_not_json_gives_no_address() {
    assert_eq!(signed_in("{\"version\": 1, \"accountData\": {"), None);
}

#[test]
fn an_account_with_no_address_gives_no_address() {
    assert_eq!(
        signed_in(&SIGNED_IN.replace("\"tamsin.okoro@birchgate.example\"", "\"\"")),
        None
    );
}
