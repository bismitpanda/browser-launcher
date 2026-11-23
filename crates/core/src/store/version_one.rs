use redb::{ReadableTable, TableDefinition, WriteTransaction};

use crate::layout::FolderIcon;
use crate::store::{layout_tables, settings_tables};

pub const VERSION: u64 = 1;

pub const FOLDERS: TableDefinition<u64, (u64, &str)> = TableDefinition::new("folders");

pub const ORDER: TableDefinition<(), u8> = TableDefinition::new("order");

pub fn migrate(transaction: &WriteTransaction) -> Result<(), redb::Error> {
    let table = transaction.open_table(FOLDERS)?;
    let folders = table
        .iter()?
        .map(|entry| {
            let (_, folder) = entry?;
            let (id, name) = folder.value();
            Ok((id, name.to_owned()))
        })
        .collect::<Result<Vec<(u64, String)>, redb::Error>>()?;
    transaction.delete_table(table)?;
    transaction.delete_table(ORDER)?;
    transaction
        .open_table(settings_tables::CLOSE_AFTER_LAUNCH)?
        .retain(|(), close| close)?;
    let icon = FolderIcon::default().code();
    let migrated: Vec<(u64, &str, u8)> = folders
        .iter()
        .map(|(id, name)| (*id, name.as_str(), icon))
        .collect();
    layout_tables::write_folders(transaction, &migrated)
}
