use std::ffi::OsString;
use std::path::PathBuf;

use redb::{ReadTransaction, ReadableTable, TableDefinition, WriteTransaction};

use crate::catalog::{Order, ProfileId};
use crate::layout::{Folder, FolderId, Layout};
use crate::store::existing;

const FOLDERS: TableDefinition<u64, (u64, &str)> = TableDefinition::new("folders");

const FILED: TableDefinition<(&str, &str), u64> = TableDefinition::new("filed");

const PINNED: TableDefinition<u64, (&str, &str)> = TableDefinition::new("pinned");

pub const ORDER: TableDefinition<(), u8> = TableDefinition::new("order");

type Key<'a> = (&'a str, &'a str);

pub struct UnknownOrder(pub u8);

pub struct Encoded<'a> {
    folders: Vec<(u64, &'a str)>,
    filed: Vec<(Key<'a>, u64)>,
    pinned: Vec<Key<'a>>,
    order: u8,
}

pub fn key(profile: &ProfileId) -> Option<Key<'_>> {
    Some((profile.data_dir.to_str()?, profile.selector.to_str()?))
}

pub fn encode(layout: &Layout) -> Result<Encoded<'_>, &ProfileId> {
    let stored = |profile| key(profile).ok_or(profile);
    Ok(Encoded {
        folders: layout
            .folders
            .iter()
            .map(|folder| (folder.id.0, folder.name.as_str()))
            .collect(),
        filed: layout
            .filed
            .iter()
            .map(|(profile, folder)| Ok((stored(profile)?, folder.0)))
            .collect::<Result<_, _>>()?,
        pinned: layout.pinned.iter().map(stored).collect::<Result<_, _>>()?,
        order: order_code(layout.order),
    })
}

pub fn write(transaction: &WriteTransaction, encoded: &Encoded) -> Result<(), redb::Error> {
    let mut folders = transaction.open_table(FOLDERS)?;
    folders.retain(|_, _| false)?;
    for (position, folder) in (0_u64..).zip(&encoded.folders) {
        folders.insert(position, folder)?;
    }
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
    transaction.open_table(ORDER)?.insert((), encoded.order)?;
    Ok(())
}

pub fn read(transaction: &ReadTransaction) -> Result<Result<Layout, UnknownOrder>, redb::Error> {
    let mut layout = Layout::default();
    if let Some(table) = existing(transaction, FOLDERS)? {
        for entry in table.iter()? {
            let (_, folder) = entry?;
            let (id, name) = folder.value();
            layout.folders.push(Folder {
                id: FolderId(id),
                name: name.to_owned(),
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
    if let Some(table) = existing(transaction, ORDER)?
        && let Some(code) = table.get(())?
    {
        match order(code.value()) {
            Some(order) => layout.order = order,
            None => return Ok(Err(UnknownOrder(code.value()))),
        }
    }
    Ok(Ok(layout))
}

fn profile_id((data_dir, selector): Key) -> ProfileId {
    ProfileId {
        data_dir: PathBuf::from(data_dir),
        selector: OsString::from(selector),
    }
}

const fn order_code(order: Order) -> u8 {
    match order {
        Order::Name => 0,
        Order::Recent => 1,
        Order::Browser => 2,
    }
}

const fn order(code: u8) -> Option<Order> {
    match code {
        0 => Some(Order::Name),
        1 => Some(Order::Recent),
        2 => Some(Order::Browser),
        _ => None,
    }
}
