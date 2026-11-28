use std::time::SystemTime;

use crate::catalog::ProfileId;
use crate::installed::InstalledBrowsers;
use crate::instance::{Refusal, Request};
use crate::launch::{LaunchRequest, Link, Starter};
use crate::locate::Directories;
use crate::session::{Arriving, Filter, Launched, Session, SessionError, default_selection, view};
use crate::store::EditError;

// NOTE: no window draws this view, and the default selection is the same for any row length.
const UNDRAWN_ROW: usize = 1;

#[derive(Debug)]
pub enum Unruled {
    Gone,
    Unread,
    NotStarted {
        profile: ProfileId,
        error: SessionError,
    },
}

#[derive(Debug)]
pub struct Asking {
    pub link: Link,
    pub unruled: Option<Unruled>,
    pub held: bool,
}

#[derive(Debug)]
pub enum Delivered {
    Started(Launched),
    Asking(Asking),
}

#[derive(Debug, Default)]
pub struct Opening {
    pub window: bool,
    pub asking: Option<Asking>,
    pub refused: Option<Refusal>,
    pub unrecorded: Vec<EditError>,
    arrived: bool,
}

impl Opening {
    pub const fn started_plainly(&mut self, links_by_callback: bool) {
        if !links_by_callback || !self.arrived {
            self.window = true;
        }
    }
}

impl<D: Directories, I: InstalledBrowsers, S: Starter> Session<D, I, S> {
    pub fn deliver(&mut self, link: Link, at: SystemTime) -> Delivered {
        let unruled = match self.arriving(&link) {
            Arriving::Awaited => {
                return Delivered::Asking(Asking {
                    link,
                    unruled: None,
                    held: true,
                });
            }
            Arriving::Ask => None,
            Arriving::RuleGone => Some(Unruled::Gone),
            Arriving::RuleUnread => Some(Unruled::Unread),
            Arriving::ByRule(profile) => match self.launch(&profile, &opening(&link), at, false) {
                Ok(launched) => return Delivered::Started(launched),
                Err(error) => Some(Unruled::NotStarted { profile, error }),
            },
        };
        Delivered::Asking(Asking {
            link,
            unruled,
            held: false,
        })
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    pub fn arrive(&mut self, opening: &mut Opening, request: Request, at: SystemTime) {
        match request {
            Request::Changed => {
                self.read_store_again();
                return;
            }
            Request::Show => opening.window = true,
            Request::Refused(refusal) => {
                opening.window = true;
                opening.refused = Some(refusal);
            }
            Request::Open(link) => match self.deliver(link, at) {
                Delivered::Started(launched) => opening.unrecorded.extend(launched.unrecorded),
                Delivered::Asking(asking) => {
                    opening.window = true;
                    opening.asking = Some(asking);
                }
            },
        }
        opening.arrived = true;
    }

    pub fn start_unasked(
        &mut self,
        link: &Link,
        at: SystemTime,
    ) -> Option<Result<Launched, SessionError>> {
        self.refresh();
        let profile = match self.arriving(link) {
            Arriving::ByRule(profile) => profile,
            Arriving::Ask | Arriving::Awaited | Arriving::RuleUnread | Arriving::RuleGone => {
                let shown = view(
                    self.profiles(),
                    self.layout(),
                    "",
                    Filter::Every,
                    UNDRAWN_ROW,
                );
                default_selection(&shown, self.layout(), Some(link))?
                    .id
                    .clone()
            }
        };
        Some(self.launch(&profile, &opening(link), at, false))
    }
}

fn opening(link: &Link) -> LaunchRequest {
    LaunchRequest {
        private_window: false,
        link: Some(link.clone()),
    }
}
