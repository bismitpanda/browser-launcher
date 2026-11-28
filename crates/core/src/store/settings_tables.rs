use std::path::{Path, PathBuf};

use redb::{ReadableTable, TableDefinition, WriteTransaction};

use crate::settings::{
    AddedBrowser, BrowserId, Geometry, Position, Settings, Size, SortBy, Spacing, Theme, WorkMark,
};
use crate::store::Tables;

pub const THEME: TableDefinition<(), u8> = TableDefinition::new("theme");

pub const CLOSE_AFTER_LAUNCH: TableDefinition<(), bool> =
    TableDefinition::new("close_after_launch");

pub const WINDOW: TableDefinition<(), (i32, i32, i32, i32)> = TableDefinition::new("window");

pub const ADDED: TableDefinition<u64, (&str, &str, &str)> = TableDefinition::new("added_browsers");

pub const ADDED_ICONS: TableDefinition<u64, &str> = TableDefinition::new("added_browser_icons");

pub const WORK_MARK: TableDefinition<(), u8> = TableDefinition::new("work_mark");

pub const SPACING: TableDefinition<(), u8> = TableDefinition::new("spacing");

pub const SORT_BY: TableDefinition<(), u8> = TableDefinition::new("sort_by");

pub enum UnknownSetting {
    Theme(u8),
    WorkMark(u8),
    Spacing(u8),
    SortBy(u8),
}

pub struct Encoded<'a> {
    theme: u8,
    close_after_launch: bool,
    window: Option<(i32, i32, i32, i32)>,
    added: Vec<(u64, (&'a str, &'a str, &'a str))>,
    icons: Vec<(u64, &'a str)>,
    work_mark: u8,
    spacing: u8,
    sort_by: u8,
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
        icons: settings
            .added
            .iter()
            .filter_map(|browser| Some((browser.id.0, browser.icon.as_deref()?)))
            .map(|(id, icon)| Ok((id, stored(icon)?)))
            .collect::<Result<_, _>>()?,
        work_mark: work_mark_code(settings.work_mark),
        spacing: spacing_code(settings.spacing),
        sort_by: sort_by_code(settings.sort_by),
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
    let mut icons = transaction.open_table(ADDED_ICONS)?;
    icons.retain(|_, _| false)?;
    for (id, icon) in &encoded.icons {
        icons.insert(id, icon)?;
    }
    transaction
        .open_table(WORK_MARK)?
        .insert((), encoded.work_mark)?;
    transaction
        .open_table(SPACING)?
        .insert((), encoded.spacing)?;
    transaction
        .open_table(SORT_BY)?
        .insert((), encoded.sort_by)?;
    Ok(())
}

pub fn read(tables: &impl Tables) -> Result<Result<Settings, UnknownSetting>, redb::Error> {
    let mut settings = Settings::default();
    if let Some(table) = tables.existing(THEME)?
        && let Some(code) = table.get(())?
    {
        match theme(code.value()) {
            Some(theme) => settings.theme = theme,
            None => return Ok(Err(UnknownSetting::Theme(code.value()))),
        }
    }
    if let Some(table) = tables.existing(CLOSE_AFTER_LAUNCH)?
        && let Some(close) = table.get(())?
    {
        settings.close_after_launch = close.value();
    }
    if let Some(table) = tables.existing(WORK_MARK)?
        && let Some(code) = table.get(())?
    {
        match work_mark(code.value()) {
            Some(mark) => settings.work_mark = mark,
            None => return Ok(Err(UnknownSetting::WorkMark(code.value()))),
        }
    }
    if let Some(table) = tables.existing(SPACING)?
        && let Some(code) = table.get(())?
    {
        match spacing(code.value()) {
            Some(spacing) => settings.spacing = spacing,
            None => return Ok(Err(UnknownSetting::Spacing(code.value()))),
        }
    }
    if let Some(table) = tables.existing(SORT_BY)?
        && let Some(code) = table.get(())?
    {
        match sort_by(code.value()) {
            Some(order) => settings.sort_by = order,
            None => return Ok(Err(UnknownSetting::SortBy(code.value()))),
        }
    }
    if let Some(table) = tables.existing(WINDOW)?
        && let Some(window) = table.get(())?
    {
        let (x, y, width, height) = window.value();
        settings.geometry = Size::new(width, height).map(|size| Geometry {
            position: Position { x, y },
            size,
        });
    }
    let icons = tables.existing(ADDED_ICONS)?;
    if let Some(table) = tables.existing(ADDED)? {
        for entry in table.iter()? {
            let (id, browser) = entry?;
            let (name, executable, data_dir) = browser.value();
            let icon = match &icons {
                Some(icons) => icons
                    .get(id.value())?
                    .map(|icon| PathBuf::from(icon.value())),
                None => None,
            };
            settings.added.push(AddedBrowser {
                id: BrowserId(id.value()),
                name: name.to_owned(),
                executable: PathBuf::from(executable),
                data_dir: PathBuf::from(data_dir),
                icon,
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

const fn work_mark_code(mark: WorkMark) -> u8 {
    match mark {
        WorkMark::Badge => 0,
        WorkMark::BeforeName => 1,
        WorkMark::Unmarked => 2,
    }
}

const fn work_mark(code: u8) -> Option<WorkMark> {
    match code {
        0 => Some(WorkMark::Badge),
        1 => Some(WorkMark::BeforeName),
        2 => Some(WorkMark::Unmarked),
        _ => None,
    }
}

const fn spacing_code(spacing: Spacing) -> u8 {
    match spacing {
        Spacing::Compact => 0,
        Spacing::Comfortable => 1,
        Spacing::Spacious => 2,
    }
}

const fn spacing(code: u8) -> Option<Spacing> {
    match code {
        0 => Some(Spacing::Compact),
        1 => Some(Spacing::Comfortable),
        2 => Some(Spacing::Spacious),
        _ => None,
    }
}

const fn sort_by_code(order: SortBy) -> u8 {
    match order {
        SortBy::Name => 0,
        SortBy::RecentlyUsed => 1,
    }
}

const fn sort_by(code: u8) -> Option<SortBy> {
    match code {
        0 => Some(SortBy::Name),
        1 => Some(SortBy::RecentlyUsed),
        _ => None,
    }
}
