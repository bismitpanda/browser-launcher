mod link;

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

pub use self::link::{HostError, LONGEST_LINK, Link, LinkError, LinkParts, printable, shortened};
use crate::catalog::Profile;
use crate::limits::SystemLimits;
use crate::table::ProfileSelector;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Host(String);

impl Host {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn unicode(&self) -> String {
        let unicode = url::quirks::domain_to_unicode(&self.0);
        if unicode.is_empty() {
            self.0.clone()
        } else {
            unicode
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaunchRequest {
    pub private_window: bool,
    pub link: Option<Link>,
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("No program file can be found at {}", program.display())]
    NoProgram { program: PathBuf },
    #[error("The system refused to start {}", program.display())]
    Refused {
        program: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub trait Starter: SystemLimits {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError>;
}

#[derive(Debug, thiserror::Error)]
pub enum OpenFolderError {
    #[error("{program} is not found, and this system shows a folder through it")]
    NoOpener { program: &'static str },
    #[error(transparent)]
    Start(#[from] StartError),
}

pub trait FolderOpener {
    fn open_folder(&self, folder: &Path) -> Result<(), OpenFolderError>;
}

#[must_use]
pub fn arguments(profile: &Profile, request: &LaunchRequest) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = profile
        .command
        .leading_arguments
        .iter()
        .map(OsString::from)
        .collect();
    let selector = &profile.id.selector;
    match profile.launch.profile {
        ProfileSelector::Joined { prefix } => {
            let mut joined = OsString::from(prefix);
            joined.push(selector);
            arguments.push(joined);
        }
        ProfileSelector::Separate { flag } => {
            arguments.push(flag.into());
            arguments.push(selector.clone());
        }
    }
    if request.private_window {
        arguments.push(profile.launch.private_window.into());
    }
    if let Some(link) = &request.link {
        arguments.push(link.as_str().into());
    }
    arguments
}

pub fn launch(
    profile: &Profile,
    request: &LaunchRequest,
    starter: &impl Starter,
) -> Result<(), StartError> {
    starter.start(&profile.command.program, &arguments(profile, request))
}
