use std::time::{Duration, UNIX_EPOCH};

use browser_launcher_core::chromium::{
    ArgbColor, ChromiumProfile, LocalState, LocalStateError, PictureFields, ProfileKey,
    parse_local_state,
};
use serde_json::{Map, Value, json};

const FIXTURE: &str = r#"{
  "browser": { "last_redirect_origin": "https://quillmere.example" },
  "profile": {
    "info_cache": {
      "Default": {
        "name": "Tidewater",
        "user_name": "oskar.vellum@larchfield.example",
        "gaia_name": "Oskar Vellum",
        "gaia_id": "000000000000000000002",
        "gaia_picture_file_name": "Oskar Picture.png",
        "avatar_icon": "chrome://theme/IDR_PROFILE_AVATAR_48",
        "is_using_default_avatar": false,
        "use_gaia_picture": true,
        "default_avatar_fill_color": -7617718,
        "default_avatar_stroke_color": -587202560,
        "profile_highlight_color": 2134856117,
        "active_time": 1690000123.5,
        "is_managed": 1
      },
      "Profile 7": {
        "name": "Orchard Ledger",
        "user_name": "wren.halloway@quillmere.example",
        "gaia_name": "Wren Halloway",
        "gaia_id": "000000000000000000001",
        "hosted_domain": "quillmere.example",
        "gaia_picture_file_name": "Wren Picture.png",
        "avatar_icon": "chrome://theme/IDR_PROFILE_AVATAR_33",
        "is_using_default_avatar": false,
        "use_gaia_picture": true,
        "default_avatar_fill_color": -15065296,
        "default_avatar_stroke_color": -1447447,
        "profile_highlight_color": 1427186227,
        "active_time": 1716942211.75,
        "is_managed": 1,
        "is_ephemeral": true,
        "metrics_bucket_index": 4
      }
    },
    "profiles_order": ["Profile 7", "Default"],
    "last_used": "Profile 7",
    "last_active_profiles": ["Default"]
  }
}"#;

fn full_entry() -> Map<String, Value> {
    let Value::Object(entry) = json!({
        "name": "Saltmarsh",
        "user_name": "ines.marlow@fernbrook.example",
        "gaia_name": "Ines Marlow",
        "gaia_picture_file_name": "Ines Picture.png",
        "avatar_icon": "chrome://theme/IDR_PROFILE_AVATAR_41",
        "is_using_default_avatar": false,
        "use_gaia_picture": true,
        "default_avatar_fill_color": -15_065_296,
        "default_avatar_stroke_color": -1_447_447,
        "profile_highlight_color": 12_648_430,
        "active_time": 1_716_942_211.75,
        "is_managed": 1
    }) else {
        unreachable!()
    };
    entry
}

fn entry_with(field: &str, value: Value) -> Value {
    let mut entry = full_entry();
    entry.insert(field.to_owned(), value);
    Value::Object(entry)
}

fn entry_without(field: &str) -> Value {
    let mut entry = full_entry();
    entry.remove(field);
    Value::Object(entry)
}

fn parse(document: &Value) -> LocalState {
    parse_local_state(document.to_string().as_bytes()).unwrap()
}

fn only_profile(entry: Value) -> ChromiumProfile {
    let mut document = json!({ "profile": { "info_cache": {} } });
    document["profile"]["info_cache"]["Profile 3"] = entry;
    let mut profiles = parse(&document).profiles;
    assert_eq!(profiles.len(), 1);
    profiles.remove(0)
}

#[test]
fn every_read_field_of_every_profile_comes_from_its_entry() {
    let parsed = parse_local_state(FIXTURE.as_bytes()).unwrap();

    assert_eq!(
        parsed,
        LocalState {
            profiles: vec![
                ChromiumProfile {
                    key: ProfileKey::new("Default"),
                    name: "Tidewater".to_owned(),
                    account: Some("oskar.vellum@larchfield.example".to_owned()),
                    account_name: Some("Oskar Vellum".to_owned()),
                    picture: PictureFields {
                        account_picture_file: Some("Oskar Picture.png".to_owned()),
                        stock_avatar_index: Some(48),
                        is_using_default_avatar: false,
                        use_account_picture: true,
                        fill: Some(ArgbColor(0xFF8B_C34A)),
                        stroke: Some(ArgbColor(0xDD00_0000)),
                        highlight: Some(ArgbColor(0x7F3F_51B5)),
                    },
                    last_active: Some(UNIX_EPOCH + Duration::new(1_690_000_123, 500_000_000)),
                    is_managed: true,
                },
                ChromiumProfile {
                    key: ProfileKey::new("Profile 7"),
                    name: "Orchard Ledger".to_owned(),
                    account: Some("wren.halloway@quillmere.example".to_owned()),
                    account_name: Some("Wren Halloway".to_owned()),
                    picture: PictureFields {
                        account_picture_file: Some("Wren Picture.png".to_owned()),
                        stock_avatar_index: Some(33),
                        is_using_default_avatar: false,
                        use_account_picture: true,
                        fill: Some(ArgbColor(0xFF1A_1F30)),
                        stroke: Some(ArgbColor(0xFFE9_E9E9)),
                        highlight: Some(ArgbColor(0x5511_2233)),
                    },
                    last_active: Some(UNIX_EPOCH + Duration::new(1_716_942_211, 750_000_000)),
                    is_managed: true,
                },
            ],
            last_used: Some(ProfileKey::new("Profile 7")),
        }
    );
}

#[test]
fn a_profile_without_a_name_is_named_by_its_key() {
    assert_eq!(only_profile(entry_without("name")).name, "Profile 3");
}

#[test]
fn a_profile_with_a_blank_name_is_named_by_its_key() {
    assert_eq!(
        only_profile(entry_with("name", json!("  \t"))).name,
        "Profile 3"
    );
}

#[test]
fn a_name_that_is_not_text_is_replaced_by_the_key() {
    assert_eq!(
        only_profile(entry_with("name", json!(17))).name,
        "Profile 3"
    );
}

#[test]
fn an_empty_account_address_reads_as_signed_out() {
    assert_eq!(
        only_profile(entry_with("user_name", json!(""))).account,
        None
    );
}

#[test]
fn an_empty_account_display_name_reads_as_none() {
    assert_eq!(
        only_profile(entry_with("gaia_name", json!(""))).account_name,
        None
    );
}

#[test]
fn an_empty_account_picture_file_name_reads_as_none() {
    assert_eq!(
        only_profile(entry_with("gaia_picture_file_name", json!("")))
            .picture
            .account_picture_file,
        None
    );
}

#[test]
fn a_stock_avatar_index_outside_the_known_set_is_kept_as_written() {
    assert_eq!(
        only_profile(entry_with(
            "avatar_icon",
            json!("chrome://theme/IDR_PROFILE_AVATAR_99")
        ))
        .picture
        .stock_avatar_index,
        Some(99)
    );
}

#[test]
fn an_avatar_icon_naming_no_stock_avatar_carries_no_index() {
    for icon in [
        json!("chrome://theme/IDR_PROFILE_AVATAR_"),
        json!("chrome://theme/IDR_PROFILE_AVATAR_+5"),
        json!("chrome://theme/IDR_PROFILE_AVATAR_5a"),
        json!("chrome://theme/IDR_LOGIN_DEFAULT_USER_5"),
        json!(26),
    ] {
        assert_eq!(
            only_profile(entry_with("avatar_icon", icon.clone()))
                .picture
                .stock_avatar_index,
            None,
            "{icon}"
        );
    }
}

#[test]
fn a_missing_default_avatar_flag_reads_as_true() {
    assert!(
        only_profile(entry_without("is_using_default_avatar"))
            .picture
            .is_using_default_avatar
    );
}

#[test]
fn a_missing_account_picture_flag_reads_as_false() {
    assert!(
        !only_profile(entry_without("use_gaia_picture"))
            .picture
            .use_account_picture
    );
}

#[test]
fn a_colour_with_a_partial_alpha_keeps_the_alpha_as_written() {
    assert_eq!(
        only_profile(entry_with(
            "default_avatar_fill_color",
            json!(1_427_186_227)
        ))
        .picture
        .fill,
        Some(ArgbColor(0x5511_2233))
    );
}

#[test]
fn a_colour_outside_the_signed_32_bit_range_reads_as_none() {
    assert_eq!(
        only_profile(entry_with(
            "default_avatar_stroke_color",
            json!(4_293_519_849_u64)
        ))
        .picture
        .stroke,
        None
    );
}

#[test]
fn a_missing_highlight_colour_reads_as_none() {
    assert_eq!(
        only_profile(entry_without("profile_highlight_color"))
            .picture
            .highlight,
        None
    );
}

#[test]
fn a_whole_number_active_time_is_read_as_seconds() {
    assert_eq!(
        only_profile(entry_with("active_time", json!(1_600_000_000))).last_active,
        Some(UNIX_EPOCH + Duration::from_secs(1_600_000_000))
    );
}

#[test]
fn an_active_time_that_is_not_a_number_reads_as_none() {
    assert_eq!(
        only_profile(entry_with("active_time", json!("1716942211.75"))).last_active,
        None
    );
}

#[test]
fn an_active_time_before_the_epoch_reads_as_none() {
    assert_eq!(
        only_profile(entry_with("active_time", json!(-5.5))).last_active,
        None
    );
}

#[test]
fn a_profile_is_managed_only_when_the_value_is_the_integer_one() {
    for value in [json!(true), json!("1"), json!(1.0), json!(2), json!(0)] {
        assert!(
            !only_profile(entry_with("is_managed", value.clone())).is_managed,
            "{value}"
        );
    }
}

fn managed_by(is_managed: Option<Value>, hosted_domain: Option<Value>) -> bool {
    let mut entry = full_entry();
    entry.remove("is_managed");
    if let Some(value) = is_managed {
        entry.insert("is_managed".to_owned(), value);
    }
    if let Some(domain) = hosted_domain {
        entry.insert("hosted_domain".to_owned(), domain);
    }
    only_profile(Value::Object(entry)).is_managed
}

#[test]
fn a_profile_without_the_managed_value_is_managed_when_it_names_a_hosted_domain() {
    assert!(managed_by(None, Some(json!("fernbrook.example"))));
}

#[test]
fn a_personal_account_whose_hosted_domain_says_none_was_found_is_not_managed() {
    assert!(!managed_by(None, Some(json!("NO_HOSTED_DOMAIN"))));
}

#[test]
fn a_profile_without_the_managed_value_or_a_hosted_domain_is_not_managed() {
    for domain in [None, Some(json!("")), Some(json!(7))] {
        assert!(!managed_by(None, domain.clone()), "{domain:?}");
    }
}

#[test]
fn a_managed_value_of_zero_outweighs_a_hosted_domain() {
    assert!(!managed_by(
        Some(json!(0)),
        Some(json!("fernbrook.example"))
    ));
}

#[test]
fn an_entry_whose_fields_all_have_the_wrong_type_is_kept_with_every_fallback() {
    let profile = only_profile(json!({
        "name": ["Saltmarsh"],
        "user_name": 4,
        "gaia_name": false,
        "gaia_picture_file_name": {},
        "avatar_icon": null,
        "is_using_default_avatar": "no",
        "use_gaia_picture": 1,
        "default_avatar_fill_color": "-15065296",
        "default_avatar_stroke_color": -1.5,
        "profile_highlight_color": true,
        "active_time": [1],
        "is_managed": "yes"
    }));

    assert_eq!(
        profile,
        ChromiumProfile {
            key: ProfileKey::new("Profile 3"),
            name: "Profile 3".to_owned(),
            account: None,
            account_name: None,
            picture: PictureFields {
                account_picture_file: None,
                stock_avatar_index: None,
                is_using_default_avatar: true,
                use_account_picture: false,
                fill: None,
                stroke: None,
                highlight: None,
            },
            last_active: None,
            is_managed: false,
        }
    );
}

#[test]
fn an_entry_that_is_not_an_object_is_kept_with_every_fallback() {
    let profile = only_profile(json!("Saltmarsh"));

    assert_eq!(
        (
            profile.key.as_str(),
            profile.name.as_str(),
            profile.picture.is_using_default_avatar
        ),
        ("Profile 3", "Profile 3", true)
    );
}

#[test]
fn a_document_that_is_not_json_is_refused_as_such() {
    assert!(matches!(
        parse_local_state(b"{\"profile\": {\"info_cache\": {"),
        Err(LocalStateError::NotJson(_))
    ));
}

#[test]
fn a_document_without_a_profile_object_is_refused_as_such() {
    for document in [
        json!({ "browser": {} }),
        json!({ "profile": [] }),
        json!([]),
    ] {
        assert!(
            matches!(
                parse_local_state(document.to_string().as_bytes()),
                Err(LocalStateError::NoProfileObject)
            ),
            "{document}"
        );
    }
}

#[test]
fn a_document_without_an_info_cache_object_is_refused_as_such() {
    for document in [
        json!({ "profile": { "last_used": "Default" } }),
        json!({ "profile": { "info_cache": [] } }),
    ] {
        assert!(
            matches!(
                parse_local_state(document.to_string().as_bytes()),
                Err(LocalStateError::NoInfoCache)
            ),
            "{document}"
        );
    }
}

#[test]
fn an_empty_info_cache_is_an_empty_list() {
    assert_eq!(
        parse(&json!({ "profile": { "info_cache": {}, "last_used": "Default" } })),
        LocalState {
            profiles: Vec::new(),
            last_used: Some(ProfileKey::new("Default")),
        }
    );
}

#[test]
fn a_last_used_key_that_is_empty_or_not_text_reads_as_none() {
    for last_used in [json!(""), json!(3), json!(null)] {
        assert_eq!(
            parse(&json!({ "profile": { "info_cache": {}, "last_used": last_used } })).last_used,
            None,
            "{last_used}"
        );
    }
}
