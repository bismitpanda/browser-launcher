use std::path::Path;

use serde_json::Value;

use crate::icon::read_limited;

const SIGNED_IN_FILE: &str = "signedInUser.json";
const FORMAT_VERSION: u64 = 1;

#[must_use]
pub fn signed_in_address(profile_dir: &Path) -> Option<String> {
    let document: Value =
        serde_json::from_slice(&read_limited(&profile_dir.join(SIGNED_IN_FILE))?).ok()?;
    if document.get("version")?.as_u64()? != FORMAT_VERSION {
        return None;
    }
    let account = document.get("accountData")?;
    let text = |field: &str| {
        account
            .get(field)
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
    };
    text("uid")?;
    text("email").map(str::to_owned)
}
