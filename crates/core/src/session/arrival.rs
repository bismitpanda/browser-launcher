use crate::installed::InstalledBrowsers;
use crate::instance::{Refusal, Request};
use crate::launch::{LaunchRequest, Link, Starter};
use crate::locate::Directories;
use crate::session::{Answered, Arriving, Read, Session};
use crate::store::EditError;

#[derive(Debug)]
pub struct Asking {
    pub link: Link,
    pub always: bool,
    pub unkept: Option<EditError>,
}

impl Asking {
    #[must_use]
    pub const fn new(link: Link) -> Self {
        Self {
            link,
            always: false,
            unkept: None,
        }
    }

    #[must_use]
    pub fn request(&self) -> Request {
        if self.always {
            Request::Unruled(self.link.clone())
        } else {
            Request::Open(self.link.clone())
        }
    }
}

#[derive(Debug)]
pub enum Delivered {
    Opened,
    Asking(Asking),
}

#[derive(Debug, Default)]
pub struct Opening {
    pub window: bool,
    pub asking: Option<Asking>,
    pub refused: Option<Refusal>,
    arrived: bool,
}

impl Opening {
    pub const fn started_plainly(&mut self, links_by_callback: bool) {
        if !links_by_callback || !self.arrived {
            self.window = true;
        }
    }

    pub fn delivered(&mut self, delivered: Delivered) {
        if let Delivered::Asking(asking) = delivered {
            self.window = true;
            self.asking = Some(asking);
        }
        self.arrived = true;
    }
}

impl<D: Directories, I: InstalledBrowsers, S: Starter> Session<D, I, S> {
    pub fn deliver(&mut self, link: Link) -> Delivered {
        match self.arriving(&link) {
            Arriving::Ask => return Delivered::Asking(Asking::new(link)),
            Arriving::ByRule(profile) => {
                if self.start_profile(&profile, &opening(&link)).is_ok() {
                    return Delivered::Opened;
                }
            }
            Arriving::Unusable => {}
        }
        let unkept = self
            .forget_rule(&link.host())
            .err()
            .filter(|error| !matches!(error, EditError::Unavailable(_)));
        Delivered::Asking(Asking {
            link,
            always: true,
            unkept,
        })
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers,
    S: Starter,
{
    pub fn arrive(&mut self, opening: &mut Opening, request: Request) {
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
            Request::Open(link) => {
                opening.window = true;
                opening.asking = Some(Asking::new(link));
            }
            Request::Unruled(link) => {
                self.read_store_again();
                opening.window = true;
                opening.asking = Some(Asking {
                    always: true,
                    ..Asking::new(link)
                });
            }
        }
        opening.arrived = true;
    }
}

impl<D, I, S> Session<D, I, S>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers + Send + Sync + 'static,
    S: Starter,
{
    pub fn receive(
        &mut self,
        link: Link,
        mut answered: impl FnMut(Vec<Read>) -> Option<Answered>,
    ) -> Delivered {
        if self.layout().rule_for(&link.host()).is_some() {
            self.reread();
            while self.awaits(&link) {
                let Some(answer) = answered(self.reads()) else {
                    break;
                };
                self.take(answer);
            }
        }
        self.deliver(link)
    }
}

fn opening(link: &Link) -> LaunchRequest {
    LaunchRequest {
        private_window: false,
        link: Some(link.clone()),
    }
}
