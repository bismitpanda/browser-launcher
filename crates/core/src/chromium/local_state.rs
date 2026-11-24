use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::chromium::profile::{ArgbColor, ChromiumProfile, PictureFields, ProfileKey};

const STOCK_AVATAR_PREFIX: &str = "chrome://theme/IDR_PROFILE_AVATAR_";
const NO_HOSTED_DOMAIN: &str = "NO_HOSTED_DOMAIN";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalState {
    pub profiles: Vec<ChromiumProfile>,
    pub last_used: Option<ProfileKey>,
}

#[derive(Debug, thiserror::Error)]
pub enum LocalStateError {
    #[error("The browser’s profile file is damaged and cannot be read")]
    NotJson(#[source] serde_json::Error),
    #[error("The browser’s profile file holds no profile section")]
    NoProfileObject,
    #[error("The browser’s profile file holds no list of profiles")]
    NoInfoCache,
}

pub fn parse_local_state(bytes: &[u8]) -> Result<LocalState, LocalStateError> {
    let document: Value = serde_json::from_slice(bytes).map_err(LocalStateError::NotJson)?;
    let profile = document
        .get("profile")
        .and_then(Value::as_object)
        .ok_or(LocalStateError::NoProfileObject)?;
    let info_cache = profile
        .get("info_cache")
        .and_then(Value::as_object)
        .ok_or(LocalStateError::NoInfoCache)?;
    let profiles = info_cache
        .iter()
        .map(|(key, entry)| read_profile(key, entry))
        .collect();
    let last_used = profile
        .get("last_used")
        .and_then(non_empty_text)
        .map(ProfileKey::new);

    Ok(LocalState {
        profiles,
        last_used,
    })
}

fn read_profile(key: &str, entry: &Value) -> ChromiumProfile {
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(key);

    ChromiumProfile {
        key: ProfileKey::new(key),
        name: name.to_owned(),
        account: entry.get("user_name").and_then(non_empty_text),
        account_name: entry.get("gaia_name").and_then(non_empty_text),
        picture: PictureFields {
            account_picture_file: entry.get("gaia_picture_file_name").and_then(non_empty_text),
            stock_avatar_index: entry
                .get("avatar_icon")
                .and_then(Value::as_str)
                .and_then(stock_avatar_index),
            is_using_default_avatar: flag(entry, "is_using_default_avatar").unwrap_or(true),
            use_account_picture: flag(entry, "use_gaia_picture").unwrap_or(false),
            fill: colour(entry, "default_avatar_fill_color"),
            stroke: colour(entry, "default_avatar_stroke_color"),
            highlight: colour(entry, "profile_highlight_color"),
        },
        last_active: entry
            .get("active_time")
            .and_then(Value::as_f64)
            .and_then(time_from_epoch_seconds),
        is_managed: is_managed(entry),
    }
}

fn is_managed(entry: &Value) -> bool {
    entry.get("is_managed").map_or_else(
        || {
            entry
                .get("hosted_domain")
                .and_then(non_empty_text)
                .is_some_and(|domain| domain != NO_HOSTED_DOMAIN)
        },
        |managed| managed.as_i64() == Some(1),
    )
}

fn non_empty_text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn flag(entry: &Value, field: &str) -> Option<bool> {
    entry.get(field).and_then(Value::as_bool)
}

fn colour(entry: &Value, field: &str) -> Option<ArgbColor> {
    let signed = i32::try_from(entry.get(field)?.as_i64()?).ok()?;
    Some(ArgbColor(signed.cast_unsigned()))
}

fn stock_avatar_index(icon: &str) -> Option<u32> {
    let digits = icon.strip_prefix(STOCK_AVATAR_PREFIX)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn time_from_epoch_seconds(seconds: f64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(Duration::try_from_secs_f64(seconds).ok()?)
}
