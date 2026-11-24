use std::path::PathBuf;

use crate::catalog::Source;
use crate::icon::read_image;
use crate::installed::{DataDirError, data_dir_family};
use crate::settings::model::{AddedBrowser, BrowserId};

#[derive(Debug, thiserror::Error)]
#[error(
    "The profiles of {name}, a browser added by hand, in {} cannot be read",
    data_dir.display()
)]
pub struct UnreadableBrowser {
    pub browser: BrowserId,
    pub name: String,
    pub data_dir: PathBuf,
    #[source]
    pub reason: DataDirError,
}

#[derive(Debug, Default)]
pub struct AddedSources {
    pub sources: Vec<Source>,
    pub unreadable: Vec<UnreadableBrowser>,
}

#[must_use]
pub fn added_sources(added: &[AddedBrowser]) -> AddedSources {
    let mut found = AddedSources::default();
    for browser in added {
        match data_dir_family(&browser.data_dir) {
            Ok(family) => found.sources.push(Source {
                browser: browser.name.clone(),
                family,
                launch: family.launch_arguments(),
                command: browser.command(),
                data_dir: browser.data_dir.clone(),
                icon: browser.icon.as_deref().and_then(read_image),
            }),
            Err(reason) => found.unreadable.push(UnreadableBrowser {
                browser: browser.id,
                name: browser.name.clone(),
                data_dir: browser.data_dir.clone(),
                reason,
            }),
        }
    }
    found
}
