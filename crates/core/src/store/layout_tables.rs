use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use redb::{ReadTransaction, ReadableTable, TableDefinition, WriteTransaction};

use crate::catalog::ProfileId;
use crate::launch::Host;
use crate::layout::{Folder, FolderIcon, FolderId, Layout, LocalName, Site, Use};
use crate::store::{EditError, existing};

pub const FOLDERS: TableDefinition<u64, (u64, &str, u8)> = TableDefinition::new("folders");

pub const FILED: TableDefinition<(&str, &str), u64> = TableDefinition::new("filed");

pub const PINNED: TableDefinition<u64, (&str, &str)> = TableDefinition::new("pinned");

pub const USES: TableDefinition<(&str, &str), (u64, u32, u64)> = TableDefinition::new("uses");

const RULES: TableDefinition<u64, (&str, &str, &str)> = TableDefinition::new("rules");

const LAST_OPENED: TableDefinition<u64, (&str, &str, &str)> = TableDefinition::new("last_opened");

const NAMES: TableDefinition<u64, (&str, &str, &str)> = TableDefinition::new("names");

type Key<'a> = (&'a str, &'a str);

type StoredSite<'a> = (&'a str, &'a str, &'a str);

type StoredName<'a> = (&'a str, &'a str, &'a str);

pub enum Unknown {
    FolderIcon(u8),
    Time(u64),
}

pub struct Encoded<'a> {
    folders: Vec<(u64, &'a str, u8)>,
    filed: Vec<(Key<'a>, u64)>,
    pinned: Vec<Key<'a>>,
    uses: Vec<(Key<'a>, (u64, u32, u64))>,
    rules: Vec<StoredSite<'a>>,
    last_opened: Vec<StoredSite<'a>>,
    names: Vec<StoredName<'a>>,
}

pub fn key(profile: &ProfileId) -> Option<Key<'_>> {
    Some((profile.data_dir.to_str()?, profile.selector.to_str()?))
}

pub fn encode(layout: &Layout) -> Result<Encoded<'_>, EditError> {
    Ok(Encoded {
        folders: layout
            .folders
            .iter()
            .map(|folder| (folder.id.0, folder.name.as_str(), folder.icon.code()))
            .collect(),
        filed: layout
            .filed
            .iter()
            .map(|(profile, folder)| Ok((stored(profile)?, folder.0)))
            .collect::<Result<_, EditError>>()?,
        pinned: layout.pinned.iter().map(stored).collect::<Result<_, _>>()?,
        uses: layout
            .uses
            .iter()
            .map(|(profile, used)| {
                let since = used
                    .last
                    .duration_since(UNIX_EPOCH)
                    .map_err(|_| EditError::BeforeEpoch { at: used.last })?;
                Ok((
                    stored(profile)?,
                    (since.as_secs(), since.subsec_nanos(), used.count),
                ))
            })
            .collect::<Result<_, EditError>>()?,
        rules: stored_sites(&layout.rules)?,
        last_opened: stored_sites(&layout.last_opened)?,
        names: layout
            .names
            .iter()
            .map(|named| {
                let (data_dir, selector) = stored(&named.profile)?;
                Ok((data_dir, selector, named.name.as_str()))
            })
            .collect::<Result<_, EditError>>()?,
    })
}

pub fn write(transaction: &WriteTransaction, encoded: &Encoded) -> Result<(), redb::Error> {
    write_folders(transaction, &encoded.folders)?;
    let mut filed = transaction.open_table(FILED)?;
    filed.retain(|_, _| false)?;
    for (profile, folder) in &encoded.filed {
        filed.insert(profile, folder)?;
    }
    let mut pinned = transaction.open_table(PINNED)?;
    pinned.retain(|_, _| false)?;
    for (position, profile) in (0_u64..).zip(&encoded.pinned) {
        pinned.insert(position, profile)?;
    }
    let mut uses = transaction.open_table(USES)?;
    uses.retain(|_, _| false)?;
    for (profile, used) in &encoded.uses {
        uses.insert(profile, used)?;
    }
    for (definition, rows) in [
        (RULES, &encoded.rules),
        (LAST_OPENED, &encoded.last_opened),
        (NAMES, &encoded.names),
    ] {
        let mut table = transaction.open_table(definition)?;
        table.retain(|_, _| false)?;
        for (position, row) in (0_u64..).zip(rows) {
            table.insert(position, row)?;
        }
    }
    Ok(())
}

pub fn write_folders(
    transaction: &WriteTransaction,
    folders: &[(u64, &str, u8)],
) -> Result<(), redb::Error> {
    let mut table = transaction.open_table(FOLDERS)?;
    table.retain(|_, _| false)?;
    for (position, folder) in (0_u64..).zip(folders) {
        table.insert(position, folder)?;
    }
    Ok(())
}

pub fn read(transaction: &ReadTransaction) -> Result<Result<Layout, Unknown>, redb::Error> {
    let mut layout = Layout::default();
    if let Some(table) = existing(transaction, FOLDERS)? {
        for entry in table.iter()? {
            let (_, folder) = entry?;
            let (id, name, code) = folder.value();
            let Some(icon) = FolderIcon::from_code(code) else {
                return Ok(Err(Unknown::FolderIcon(code)));
            };
            layout.folders.push(Folder {
                id: FolderId(id),
                name: name.to_owned(),
                icon,
            });
        }
    }
    if let Some(table) = existing(transaction, FILED)? {
        for entry in table.iter()? {
            let (profile, folder) = entry?;
            layout
                .filed
                .insert(profile_id(profile.value()), FolderId(folder.value()));
        }
    }
    if let Some(table) = existing(transaction, PINNED)? {
        for entry in table.iter()? {
            layout.pinned.push(profile_id(entry?.1.value()));
        }
    }
    if let Some(table) = existing(transaction, USES)? {
        for entry in table.iter()? {
            let (profile, used) = entry?;
            let (seconds, nanoseconds, count) = used.value();
            let Some(last) = Duration::from_secs(seconds)
                .checked_add(Duration::from_nanos(nanoseconds.into()))
                .and_then(|since| UNIX_EPOCH.checked_add(since))
            else {
                return Ok(Err(Unknown::Time(seconds)));
            };
            layout
                .uses
                .insert(profile_id(profile.value()), Use { last, count });
        }
    }
    layout.rules = read_sites(transaction, RULES)?;
    layout.last_opened = read_sites(transaction, LAST_OPENED)?;
    if let Some(table) = existing(transaction, NAMES)? {
        for entry in table.iter()? {
            let (_, named) = entry?;
            let (data_dir, selector, name) = named.value();
            layout.names.push(LocalName {
                profile: profile_id((data_dir, selector)),
                name: name.to_owned(),
            });
        }
    }
    Ok(Ok(layout))
}

fn stored(profile: &ProfileId) -> Result<Key<'_>, EditError> {
    key(profile).ok_or_else(|| EditError::ProfileNotUnicode {
        profile: profile.clone(),
    })
}

fn stored_sites(sites: &[Site]) -> Result<Vec<StoredSite<'_>>, EditError> {
    sites
        .iter()
        .map(|site| {
            let (data_dir, selector) = stored(&site.profile)?;
            Ok((site.host.as_str(), data_dir, selector))
        })
        .collect()
}

fn read_sites(
    transaction: &ReadTransaction,
    definition: TableDefinition<u64, StoredSite>,
) -> Result<Vec<Site>, redb::Error> {
    let Some(table) = existing(transaction, definition)? else {
        return Ok(Vec::new());
    };
    table
        .iter()?
        .map(|entry| {
            let (_, site) = entry?;
            let (host, data_dir, selector) = site.value();
            Ok(Site {
                host: Host::new(host),
                profile: profile_id((data_dir, selector)),
            })
        })
        .collect()
}

fn profile_id((data_dir, selector): Key) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from(data_dir),
        selector: OsString::from(selector),
    }
}
