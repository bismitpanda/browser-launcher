#[cfg(test)]
mod tests;

use std::time::Duration;

use browser_launcher_core::identity::PROGRAM;
use browser_launcher_core::instance::{Refusal, Request};
use browser_launcher_core::launch::{LaunchRequest, Link, LinkError};
use browser_launcher_core::session::{Asking, Opening};
use clap::Parser;

use crate::message::Message;
use crate::notice::{handed_refusal, refused_link};

#[derive(Debug, Parser)]
#[command(name = PROGRAM, version)]
#[doc = "Choose the browser profile to open, or the profile a web link opens in."]
pub struct Arguments {
    #[arg(value_name = "LINK", num_args = 0.., trailing_var_arg = true, allow_hyphen_values = true)]
    #[doc = "A web link, starting with http:// or https://, to open in the profile chosen"]
    pub links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    Nothing,
    Pending(Link),
    Refused(Message, Refusal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reached {
    Request(Request),
    Link(Link),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub link: Link,
    pub always: bool,
}

pub const BARE_START_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub struct Opened {
    pub asking: Option<Asking>,
    pub refused: Option<Message>,
    pub bare: bool,
}

impl Opened {
    #[must_use]
    pub fn new(opening: Opening, arrival: &Arrival, awaits_callback: bool) -> Self {
        let refused = match arrival {
            Arrival::Refused(message, _) => Some(message.clone()),
            Arrival::Nothing | Arrival::Pending(_) => opening.refused.map(handed_refusal),
        };
        Self {
            bare: awaits_callback && opening.asking.is_none() && refused.is_none(),
            asking: opening.asking,
            refused,
        }
    }
}

#[must_use]
pub fn arrival(arguments: &[String]) -> Arrival {
    match arguments {
        [] => Arrival::Nothing,
        [argument] => match argument.parse::<Link>() {
            Ok(link) => Arrival::Pending(link),
            Err(LinkError::TooLong) => {
                Arrival::Refused(handed_refusal(Refusal::TooLong), Refusal::TooLong)
            }
            Err(error) => Arrival::Refused(refused_link(&error), Refusal::NotALink),
        },
        [_, _, ..] => {
            Arrival::Refused(handed_refusal(Refusal::SeveralLinks), Refusal::SeveralLinks)
        }
    }
}

#[must_use]
pub fn handed_over(arrival: &Arrival, asking: Option<&Asking>) -> Request {
    match (arrival, asking) {
        (_, Some(asking)) => asking.request(),
        (Arrival::Pending(link), None) => Request::Open(link.clone()),
        (Arrival::Nothing, None) => Request::Show,
        (Arrival::Refused(_, refusal), None) => Request::Refused(*refusal),
    }
}

#[must_use]
pub fn reached(url: &str) -> Option<Reached> {
    match url.parse() {
        Ok(link) => Some(Reached::Link(link)),
        Err(LinkError::TooLong) => Some(Reached::Request(Request::Refused(Refusal::TooLong))),
        Err(_) => None,
    }
}

#[must_use]
pub const fn closes_after_start(request: &LaunchRequest, close_after_launch: bool) -> bool {
    request.link.is_some() || close_after_launch
}
