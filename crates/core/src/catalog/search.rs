use crate::catalog::profile::Profile;

#[must_use]
pub fn search<'a>(query: &str, profiles: &'a [Profile]) -> Vec<&'a Profile> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    profiles
        .iter()
        .filter(|profile| passes(profile, &words))
        .collect()
}

fn passes(profile: &Profile, words: &[String]) -> bool {
    let fields: Vec<String> = [
        Some(&profile.name),
        profile.account.as_ref(),
        profile.account_name.as_ref(),
        Some(&profile.browser),
    ]
    .into_iter()
    .flatten()
    .map(|field| field.to_lowercase())
    .collect();
    words
        .iter()
        .all(|word| fields.iter().any(|field| field.contains(word.as_str())))
}
