use browser_launcher_core::catalog::{Origin, Profile, ProfileId};
use browser_launcher_core::layout::Layout;
use browser_launcher_core::reference::{Named, added_reference, profile_key, profile_reference};
use browser_launcher_core::settings::AddedBrowser;
use browser_launcher_core::table::Family;
use serde_json::{Map, Value, json};

use crate::run::Done;

const GAP: &str = "  ";

#[derive(Debug, Default)]
pub struct Shown {
    pub table: Option<Table>,
    pub line: Option<String>,
    pub notes: Vec<String>,
}

#[derive(Debug)]
pub struct Table {
    header: Option<Vec<&'static str>>,
    rows: Vec<Vec<String>>,
    json: Value,
}

impl From<Table> for Shown {
    fn from(table: Table) -> Self {
        Self {
            table: Some(table),
            ..Self::default()
        }
    }
}

impl Shown {
    #[must_use]
    pub fn done(self, json: bool) -> Done {
        let mut out = String::new();
        if let Some(table) = self.table {
            if json {
                out = format!("{:#}\n", table.json);
            } else {
                out = aligned(table.header.as_deref(), &table.rows);
            }
        }
        if let Some(line) = self.line {
            out.push_str(&line);
            out.push('\n');
        }
        Done {
            out,
            notes: self.notes,
        }
    }
}

fn aligned(header: Option<&[&str]>, rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let header: Option<Vec<String>> =
        header.map(|header| header.iter().map(|title| (*title).to_owned()).collect());
    let lines: Vec<&Vec<String>> = header.iter().chain(rows).collect();
    let columns = lines.iter().map(|line| line.len()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            lines
                .iter()
                .filter_map(|line| line.get(column))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for line in lines {
        let mut text = String::new();
        for (column, cell) in line.iter().enumerate() {
            if column > 0 {
                text.push_str(GAP);
            }
            text.push_str(cell);
            let padding = widths[column].saturating_sub(cell.chars().count());
            text.extend(std::iter::repeat_n(' ', padding));
        }
        out.push_str(text.trim_end());
        out.push('\n');
    }
    out
}

fn reference_of(named: &[Named<'_>], profile: &Profile) -> String {
    profile_reference(named, profile).unwrap_or_else(|| {
        format!(
            "{}/{}",
            profile.id.data_dir.display(),
            profile_key(&profile.id)
        )
    })
}

fn browser_of(named: &[Named<'_>], profile: &Profile) -> Value {
    named
        .iter()
        .find(|each| each.source.data_dir == profile.id.data_dir)
        .map_or(Value::Null, |each| Value::from(each.reference.clone()))
}

const fn family_word(family: Family) -> &'static str {
    match family {
        Family::Chromium => "chromium",
        Family::Firefox => "firefox",
    }
}

const fn family_title(family: Family) -> &'static str {
    match family {
        Family::Chromium => "Chromium",
        Family::Firefox => "Firefox",
    }
}

fn yes(held: bool) -> String {
    if held { "yes" } else { "no" }.to_owned()
}

#[must_use]
pub fn profile_rows(named: &[Named<'_>], layout: &Layout, profiles: &[&Profile]) -> Table {
    let folder = |profile: &Profile| {
        layout
            .folder_of(&profile.id)
            .map(|folder| folder.name.clone())
    };
    let rows = profiles
        .iter()
        .map(|profile| {
            vec![
                reference_of(named, profile),
                profile.shown_name().to_owned(),
                folder(profile).unwrap_or_default(),
                yes(layout.is_pinned(&profile.id)),
                profile.account.clone().unwrap_or_default(),
            ]
        })
        .collect();
    let json = profiles
        .iter()
        .map(|profile| {
            json!({
                "reference": reference_of(named, profile),
                "browser": browser_of(named, profile),
                "key": profile_key(&profile.id),
                "name": profile.shown_name(),
                "own_name": profile.local_name,
                "browsers_name": profile.name,
                "account": profile.account,
                "folder": folder(profile),
                "pinned": layout.is_pinned(&profile.id),
                "managed": profile.is_managed,
                "uses": layout.uses.get(&profile.id).map_or(0, |used| used.count),
            })
        })
        .collect();
    Table {
        header: Some(vec!["Profile", "Name", "Folder", "Pinned", "Account"]),
        rows,
        json,
    }
}

#[must_use]
pub fn folder_rows(named: &[Named<'_>], layout: &Layout, profiles: &[Profile]) -> Table {
    let filed = |folder| {
        profiles
            .iter()
            .filter(move |profile| layout.filed.get(&profile.id) == Some(folder))
            .map(|profile| reference_of(named, profile))
            .collect::<Vec<String>>()
    };
    let rows = layout
        .folders
        .iter()
        .map(|folder| {
            vec![
                folder.name.clone(),
                folder.icon.name().to_owned(),
                filed(&folder.id).len().to_string(),
            ]
        })
        .collect();
    let json = layout
        .folders
        .iter()
        .map(|folder| {
            json!({
                "name": folder.name,
                "icon": folder.icon.name(),
                "profiles": filed(&folder.id),
            })
        })
        .collect();
    Table {
        header: Some(vec!["Folder", "Icon", "Profiles"]),
        rows,
        json,
    }
}

#[must_use]
pub fn rule_rows(named: &[Named<'_>], layout: &Layout, profiles: &[Profile]) -> Table {
    let reference = |rule_profile: &ProfileId| {
        profiles
            .iter()
            .find(|profile| profile.id == *rule_profile)
            .map(|profile| reference_of(named, profile))
    };
    let rows = layout
        .rules
        .iter()
        .map(|rule| {
            vec![
                rule.host.unicode(),
                reference(&rule.profile).unwrap_or_else(|| "(not found)".to_owned()),
            ]
        })
        .collect();
    let json = layout
        .rules
        .iter()
        .map(|rule| {
            json!({
                "site": rule.host.unicode(),
                "profile": reference(&rule.profile),
                "data_dir": rule.profile.data_dir.display().to_string(),
                "key": profile_key(&rule.profile),
            })
        })
        .collect();
    Table {
        header: Some(vec!["Site", "Profile"]),
        rows,
        json,
    }
}

#[must_use]
pub fn browser_rows(named: &[Named<'_>], added: &[AddedBrowser]) -> Table {
    let icon_of = |origin: Origin| match origin {
        Origin::Added(id) => added
            .iter()
            .find(|browser| browser.id == id)
            .and_then(|browser| browser.icon.as_ref())
            .map(|icon| icon.display().to_string()),
        Origin::Listed { .. } | Origin::Unlisted => None,
    };
    let mut rows = Vec::new();
    let mut json = Vec::new();
    for each in named {
        let source = each.source;
        rows.push(vec![
            each.reference.clone(),
            source.browser.clone(),
            family_title(source.family).to_owned(),
            source.data_dir.display().to_string(),
        ]);
        json.push(json!({
            "reference": each.reference,
            "name": source.browser,
            "family": family_word(source.family),
            "data_dir": source.data_dir.display().to_string(),
            "program": source.command.program.display().to_string(),
            "added": matches!(source.origin, Origin::Added(_)),
            "icon": icon_of(source.origin),
        }));
    }
    let unread = added.iter().filter(|browser| {
        !named
            .iter()
            .any(|each| each.source.origin == Origin::Added(browser.id))
    });
    for browser in unread {
        let reference = added_reference(browser.id);
        rows.push(vec![
            reference.clone(),
            browser.name.clone(),
            String::new(),
            browser.data_dir.display().to_string(),
        ]);
        json.push(json!({
            "reference": reference,
            "name": browser.name,
            "family": Value::Null,
            "data_dir": browser.data_dir.display().to_string(),
            "program": browser.executable.display().to_string(),
            "added": true,
            "icon": browser.icon.as_ref().map(|icon| icon.display().to_string()),
        }));
    }
    Table {
        header: Some(vec!["Browser", "Name", "Family", "Data folder"]),
        rows,
        json: Value::Array(json),
    }
}

#[must_use]
pub fn settings_shown(pairs: &[(&str, &str)], one: bool) -> Shown {
    let json: Map<String, Value> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), Value::from(*value)))
        .collect();
    let rows = if one {
        pairs
            .iter()
            .map(|(_, value)| vec![(*value).to_owned()])
            .collect()
    } else {
        pairs
            .iter()
            .map(|(key, value)| vec![(*key).to_owned(), (*value).to_owned()])
            .collect()
    };
    Shown::from(Table {
        header: None,
        rows,
        json: Value::Object(json),
    })
}

#[cfg(test)]
mod tests;
