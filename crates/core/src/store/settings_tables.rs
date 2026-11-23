use std::path::{Path, PathBuf};

use redb::{ReadTransaction, ReadableTable, TableDefinition, WriteTransaction};

use crate::settings::{AddedBrowser, BrowserId, Geometry, Position, Settings, Size, Theme};
use crate::store::existing;

pub const THEME: TableDefinition<(), u8> = TableDefinition::new("theme");

pub const CLOSE_AFTER_LAUNCH: TableDefinition<(), bool> =
    TableDefinition::new("close_after_launch");

pub const WINDOW: TableDefinition<(), (i32, i32, i32, i32)> = TableDefinition::new("window");

pub const ADDED: TableDefinition<u64, (&str, &str, &str)> = TableDefinition::new("added_browsers");

pub struct UnknownTheme(pub u8);

pub struct Encoded<'a> {
    theme: u8,
    close_after_launch: bool,
    window: Option<(i32, i32, i32, i32)>,
    added: Vec<(u64, (&'a str, &'a str, &'a str))>,
}

pub fn encode(settings: &Settings) -> Result<Encoded<'_>, &Path> {
    Ok(Encoded {
        theme: theme_code(settings.theme),
        close_after_launch: settings.close_after_launch,
        window: settings.geometry.map(|geometry| {
            (
                geometry.position.x,
                geometry.position.y,
                geometry.size.width(),
                geometry.size.height(),
            )
        }),
        added: settings
            .added
            .iter()
            .map(|browser| {
                Ok((
                    browser.id.0,
                    (
                        browser.name.as_str(),
                        stored(&browser.executable)?,
                        stored(&browser.data_dir)?,
                    ),
                ))
            })
            .collect::<Result<_, _>>()?,
    })
}

pub fn write(transaction: &WriteTransaction, encoded: &Encoded) -> Result<(), redb::Error> {
    transaction.open_table(THEME)?.insert((), encoded.theme)?;
    transaction
        .open_table(CLOSE_AFTER_LAUNCH)?
        .insert((), encoded.close_after_launch)?;
    if let Some(window) = encoded.window {
        transaction.open_table(WINDOW)?.insert((), window)?;
    }
    let mut added = transaction.open_table(ADDED)?;
    added.retain(|_, _| false)?;
    for (id, browser) in &encoded.added {
        added.insert(id, browser)?;
    }
    Ok(())
}

pub fn read(transaction: &ReadTransaction) -> Result<Result<Settings, UnknownTheme>, redb::Error> {
    let mut settings = Settings::default();
    if let Some(table) = existing(transaction, THEME)?
        && let Some(code) = table.get(())?
    {
        match theme(code.value()) {
            Some(theme) => settings.theme = theme,
            None => return Ok(Err(UnknownTheme(code.value()))),
        }
    }
    if let Some(table) = existing(transaction, CLOSE_AFTER_LAUNCH)?
        && let Some(close) = table.get(())?
    {
        settings.close_after_launch = close.value();
    }
    if let Some(table) = existing(transaction, WINDOW)?
        && let Some(window) = table.get(())?
    {
        let (x, y, width, height) = window.value();
        settings.geometry = Size::new(width, height).map(|size| Geometry {
            position: Position { x, y },
            size,
        });
    }
    if let Some(table) = existing(transaction, ADDED)? {
        for entry in table.iter()? {
            let (id, browser) = entry?;
            let (name, executable, data_dir) = browser.value();
            settings.added.push(AddedBrowser {
                id: BrowserId(id.value()),
                name: name.to_owned(),
                executable: PathBuf::from(executable),
                data_dir: PathBuf::from(data_dir),
            });
        }
    }
    Ok(Ok(settings))
}

fn stored(path: &Path) -> Result<&str, &Path> {
    path.to_str().ok_or(path)
}

const fn theme_code(theme: Theme) -> u8 {
    match theme {
        Theme::System => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    }
}

const fn theme(code: u8) -> Option<Theme> {
    match code {
        0 => Some(Theme::System),
        1 => Some(Theme::Light),
        2 => Some(Theme::Dark),
        _ => None,
    }
}
