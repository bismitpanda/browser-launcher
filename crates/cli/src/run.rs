use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use browser_launcher_core::catalog::{Origin, Profile, search, sort_by_name};
use browser_launcher_core::installed::InstalledBrowsers;
use browser_launcher_core::instance::{ClaimError, keep_launcher_dir_private, tell_changed};
use browser_launcher_core::launch::{LaunchRequest, Starter, printable};
use browser_launcher_core::layout::{Edit, FolderIcon, FolderId, Site, Stored};
use browser_launcher_core::locate::{Directories, Privacy};
use browser_launcher_core::reference::{
    Named, ReferenceError, added_browser, added_reference, browser_named, named, profile_named,
};
use browser_launcher_core::session::{BrowserChange, Session, SessionError};
use browser_launcher_core::settings::{BrowserId, SettingsEdit};
use browser_launcher_core::store::StoreError;

use crate::arguments::{
    Arguments, BrowserAdd, BrowserEdit, BrowserVerb, FolderAdd, FolderEdit, FolderVerb, IconVerb,
    Key, MARKS, Noun, ORDERS, ProfileEdit, ProfileList, ProfileOpen, ProfileVerb, RuleSet,
    RuleVerb, SPACINGS, SWITCHES, SettingsArgs, StoredChoice, THEMES, name_of,
};
use crate::ask::{Terminal, asked, question};
use crate::show::{Shown, browser_rows, folder_rows, profile_rows, rule_rows, settings_shown};

#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    #[error(transparent)]
    LauncherDir(#[from] ClaimError),
    #[error(transparent)]
    Database(Arc<StoreError>),
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    #[error("No folder is named “{}”", printable(.name))]
    NoSuchFolder { name: String },
    #[error(
        "{reference} is a browser the launcher finds by itself; only a browser added by hand is changed or removed"
    )]
    FoundBrowser { reference: String },
    #[error(
        "The data folder changes and the launcher keeps things for this browser's profiles; with no terminal to ask, say what becomes of them with --stored carry or --stored drop"
    )]
    StoredUnsaid,
    #[error("No answer was given, so nothing is changed")]
    Unanswered,
    #[error("The question about what the launcher keeps cannot be asked")]
    Asking(#[source] io::Error),
    #[error("{} cannot be made a full path", path.display())]
    NotAbsolute {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub out: String,
    pub notes: Vec<String>,
}

pub struct System<D, I, S, P> {
    pub directories: D,
    pub installed: I,
    pub starter: S,
    pub privacy: P,
    pub terminal: Option<Terminal>,
}

type Held<D, I, S> = Session<D, I, S>;

pub fn run<D, I, S, P>(
    arguments: &Arguments,
    system: System<D, I, S, P>,
    now: SystemTime,
) -> Result<Done, Refusal>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
    P: Privacy,
{
    let System {
        directories,
        installed,
        starter,
        privacy,
        mut terminal,
    } = system;
    keep_launcher_dir_private(&directories, &privacy)?;
    let mut session = if reads_profiles(&arguments.noun) {
        Session::start(directories, installed, starter)
    } else {
        Session::open(directories, installed, starter)
    };
    if let Some(failure) = session.store_failure() {
        return Err(Refusal::Database(Arc::clone(failure)));
    }
    let json = arguments.json;
    let (shown, wrote) = match &arguments.noun {
        Noun::Profile(ProfileVerb::List(list)) => (list_profiles(&session, list)?, false),
        Noun::Profile(ProfileVerb::Open(open)) => (open_profile(&mut session, open, now)?, true),
        Noun::Profile(ProfileVerb::Edit(edit)) => (edit_profile(&mut session, edit)?, true),
        Noun::Folder(FolderVerb::List) => {
            let named = sources_named(&session);
            let rows = folder_rows(&named, session.layout(), session.profiles());
            (Shown::from(rows), false)
        }
        Noun::Folder(FolderVerb::Add(add)) => (add_folder(&mut session, add)?, true),
        Noun::Folder(FolderVerb::Edit(edit)) => (edit_folder(&mut session, edit)?, true),
        Noun::Folder(FolderVerb::Remove(remove)) => {
            let folder = folder_id(&session, &remove.folder)?;
            session.delete_folder(folder)?;
            (Shown::default(), true)
        }
        Noun::Rule(RuleVerb::List) => {
            let named = sources_named(&session);
            let rows = rule_rows(&named, session.layout(), session.profiles());
            (Shown::from(rows), false)
        }
        Noun::Rule(RuleVerb::Set(set)) => (set_rule(&mut session, set)?, true),
        Noun::Rule(RuleVerb::Remove(remove)) => {
            session.remove_rule(&remove.site)?;
            (Shown::default(), true)
        }
        Noun::Browser(BrowserVerb::List) => (list_browsers(&session), false),
        Noun::Browser(BrowserVerb::Add(add)) => (add_browser(&mut session, add)?, true),
        Noun::Browser(BrowserVerb::Edit(edit)) => {
            (edit_browser(&mut session, edit, terminal.as_mut())?, true)
        }
        Noun::Browser(BrowserVerb::Icon(IconVerb::Set(set))) => (
            picture_browser(&mut session, &set.browser, Some(&set.path))?,
            true,
        ),
        Noun::Browser(BrowserVerb::Icon(IconVerb::Remove(remove))) => {
            (picture_browser(&mut session, &remove.browser, None)?, true)
        }
        Noun::Browser(BrowserVerb::Remove(remove)) => {
            let browser = added_id(&session, &remove.browser)?;
            session.remove_browser(browser)?;
            (Shown::default(), true)
        }
        Noun::Settings(settings) => change_settings(&mut session, settings)?,
    };
    if wrote {
        tell_changed(session.directories());
    }
    Ok(shown.done(json))
}

const fn reads_profiles(noun: &Noun) -> bool {
    !matches!(
        noun,
        Noun::Settings(_)
            | Noun::Folder(FolderVerb::Add(_) | FolderVerb::Edit(_) | FolderVerb::Remove(_))
            | Noun::Rule(RuleVerb::Remove(_))
            | Noun::Browser(
                BrowserVerb::Icon(_)
                    | BrowserVerb::Remove(_)
                    | BrowserVerb::Edit(BrowserEdit { data_dir: None, .. })
            )
    )
}

fn sources_named<D, I, S>(session: &Held<D, I, S>) -> Vec<Named<'_>>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    named(&session.sources())
}

fn list_browsers<D, I, S>(session: &Held<D, I, S>) -> Shown
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let named = sources_named(session);
    let mut shown = Shown::from(browser_rows(&named, &session.settings().added));
    shown.notes = failures(session);
    shown
}

fn failures<D, I, S>(session: &Held<D, I, S>) -> Vec<String>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    session
        .failures()
        .into_iter()
        .map(ToString::to_string)
        .collect()
}

fn list_profiles<D, I, S>(session: &Held<D, I, S>, list: &ProfileList) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let named = sources_named(session);
    let browser = list
        .browser
        .as_deref()
        .map(|text| browser_named(text, &named))
        .transpose()?;
    let folder = list
        .folder
        .as_deref()
        .map(|name| folder_id(session, name))
        .transpose()?;
    let layout = session.layout();
    let mut within: Vec<&Profile> = session
        .profiles()
        .iter()
        .filter(|profile| browser.is_none_or(|held| held.source.data_dir == profile.id.data_dir))
        .filter(|profile| folder.is_none_or(|id| layout.filed.get(&profile.id) == Some(&id)))
        .filter(|profile| !list.pinned || layout.is_pinned(&profile.id))
        .collect();
    let query = list.search.as_deref().unwrap_or("");
    if query.split_whitespace().next().is_some() {
        within = search(query, within)
            .into_iter()
            .map(|found| found.profile)
            .collect();
    } else {
        sort_by_name(&mut within);
    }
    let mut shown = Shown::from(profile_rows(&named, layout, &within));
    shown.notes = failures(session);
    Ok(shown)
}

fn open_profile<D, I, S>(
    session: &mut Held<D, I, S>,
    open: &ProfileOpen,
    now: SystemTime,
) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let profile = profile_id(session, &open.profile)?;
    let request = LaunchRequest {
        private_window: open.private,
        link: open.url.clone(),
    };
    let launched = session.launch(&profile.id, &request, now, false)?;
    let mut shown = Shown::default();
    shown.notes.extend(launched.unrecorded.map(|reason| {
        format!("The browser started, but this use of the profile is not kept: {reason}")
    }));
    Ok(shown)
}

fn edit_profile<D, I, S>(session: &mut Held<D, I, S>, edit: &ProfileEdit) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let profile = profile_id(session, &edit.profile)?;
    let id = &profile.id;
    let mut edits = Vec::new();
    if let Some(name) = edit.naming.wanted() {
        edits.push(Edit::Name {
            profile: id.clone(),
            name: name.to_owned(),
            browsers_name: profile.name.clone(),
        });
    }
    match edit.pinning.wanted() {
        Some(true) => edits.push(Edit::Pin(id.clone())),
        Some(false) => edits.push(Edit::Unpin(id.clone())),
        None => {}
    }
    if let Some(name) = &edit.filing.folder {
        edits.push(Edit::File {
            profile: id.clone(),
            folder: folder_id(session, name)?,
        });
    }
    if edit.filing.no_folder {
        edits.push(Edit::Unfile(id.clone()));
    }
    session.edit_layout_all(&edits)?;
    Ok(Shown::default())
}

fn add_folder<D, I, S>(session: &mut Held<D, I, S>, add: &FolderAdd) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    session.edit_layout(&Edit::CreateFolder {
        name: add.name.clone(),
        icon: add.icon.unwrap_or(FolderIcon::Folder),
    })?;
    Ok(Shown::default())
}

fn edit_folder<D, I, S>(session: &mut Held<D, I, S>, edit: &FolderEdit) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let folder = folder_id(session, &edit.folder)?;
    let renamed = edit.name.as_ref().map(|name| Edit::RenameFolder {
        folder,
        name: name.clone(),
    });
    let pictured = edit.icon.map(|icon| Edit::SetFolderIcon { folder, icon });
    let edits: Vec<Edit> = renamed.into_iter().chain(pictured).collect();
    session.edit_layout_all(&edits)?;
    Ok(Shown::default())
}

fn set_rule<D, I, S>(session: &mut Held<D, I, S>, set: &RuleSet) -> Result<Shown, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let profile = profile_id(session, &set.profile)?;
    session.edit_layout(&Edit::SetRule(Site {
        host: set.site.clone(),
        profile: profile.id,
    }))?;
    Ok(Shown::default())
}

fn add_browser<D, I, S>(session: &mut Held<D, I, S>, add: &BrowserAdd) -> Result<Shown, Refusal>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    let data_dir = absolute(&add.data_dir)?;
    session.edit_settings(&SettingsEdit::AddBrowser {
        executable: absolute(&add.program)?,
        data_dir: data_dir.clone(),
        icon: add.icon.as_deref().map(absolute).transpose()?,
    })?;
    let made = session
        .settings()
        .added
        .iter()
        .find(|added| added.data_dir == data_dir)
        .map(|added| added_reference(added.id));
    Ok(Shown {
        line: made,
        ..Shown::default()
    })
}

fn picture_browser<D, I, S>(
    session: &mut Held<D, I, S>,
    browser: &str,
    icon: Option<&Path>,
) -> Result<Shown, Refusal>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    let browser = added_id(session, browser)?;
    let icon = icon.map(absolute).transpose()?;
    session.edit_settings(&SettingsEdit::SetBrowserIcon { browser, icon })?;
    Ok(Shown::default())
}

fn edit_browser<D, I, S>(
    session: &mut Held<D, I, S>,
    edit: &BrowserEdit,
    terminal: Option<&mut Terminal>,
) -> Result<Shown, Refusal>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    let browser = added_id(session, &edit.browser)?;
    let change = BrowserChange {
        executable: edit.program.as_deref().map(absolute).transpose()?,
        data_dir: edit.data_dir.as_deref().map(absolute).transpose()?,
        icon: edit.icon.as_deref().map(absolute).transpose()?,
    };
    let changing = session.check_change(browser, &change)?;
    let counts = changing
        .moving()
        .map(|moving| (moving, moving.counts(session.layout())))
        .filter(|(_, counts)| !counts.is_empty());
    let stored = match (counts, edit.stored) {
        (None, _) | (Some(_), Some(StoredChoice::Drop)) => Stored::Drop,
        (Some(_), Some(StoredChoice::Carry)) => Stored::Carry,
        (Some((moving, counts)), None) => {
            let terminal = terminal.ok_or(Refusal::StoredUnsaid)?;
            let text = question(&added_reference(browser), moving, &counts);
            match asked(terminal, &text).map_err(Refusal::Asking)? {
                Some(true) => Stored::Carry,
                Some(false) => Stored::Drop,
                None => return Err(Refusal::Unanswered),
            }
        }
    };
    session.change_browser(&changing, stored)?;
    Ok(Shown::default())
}

fn change_settings<D, I, S>(
    session: &mut Held<D, I, S>,
    settings: &SettingsArgs,
) -> Result<(Shown, bool), Refusal>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    if let Some(edits) = &settings.set {
        session.edit_settings_all(edits)?;
        return Ok((Shown::default(), true));
    }
    let asked = settings.key;
    let held = session.settings();
    let value = |key: Key| match key {
        Key::Theme => name_of(&THEMES, &held.theme),
        Key::Spacing => name_of(&SPACINGS, &held.spacing),
        Key::SortBy => name_of(&ORDERS, &held.sort_by),
        Key::CloseAfterOpen => name_of(&SWITCHES, &held.close_after_launch),
        Key::WorkMark => name_of(&MARKS, &held.work_mark),
    };
    let keys: Vec<Key> = asked.map_or_else(|| Key::ALL.to_vec(), |key| vec![key]);
    let pairs: Vec<(&str, &str)> = keys.iter().map(|key| (key.name(), value(*key))).collect();
    Ok((settings_shown(&pairs, asked.is_some()), false))
}

fn profile_id<D, I, S>(session: &Held<D, I, S>, text: &str) -> Result<Profile, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    let named = sources_named(session);
    Ok(profile_named(text, &named, session.profiles())?.clone())
}

fn folder_id<D, I, S>(session: &Held<D, I, S>, name: &str) -> Result<FolderId, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    session
        .layout()
        .folder_named(name)
        .map(|folder| folder.id)
        .ok_or_else(|| Refusal::NoSuchFolder {
            name: name.to_owned(),
        })
}

fn added_id<D, I, S>(session: &Held<D, I, S>, text: &str) -> Result<BrowserId, Refusal>
where
    D: Directories,
    I: InstalledBrowsers,
    S: Starter,
{
    if let Some(browser) = added_browser(text) {
        return Ok(browser);
    }
    let found = session.found_folders();
    let named = named(&found.iter().collect::<Vec<_>>());
    let found = browser_named(text, &named)?;
    match found.source.origin {
        Origin::Added(browser) => Ok(browser),
        Origin::Listed { .. } | Origin::Unlisted => Err(Refusal::FoundBrowser {
            reference: found.reference.clone(),
        }),
    }
}

fn absolute(path: &Path) -> Result<PathBuf, Refusal> {
    std::path::absolute(path).map_err(|source| Refusal::NotAbsolute {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests;
