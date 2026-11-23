#[cfg(test)]
mod tests;

use browser_launcher_core::identity::PROGRAM;
use browser_launcher_core::instance::{Refusal, Request};
use browser_launcher_core::launch::{LaunchRequest, Link, shortened};
use clap::Parser;

use crate::notice::refused_link_line;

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
    Refused(String),
}

#[must_use]
pub fn arrival(arguments: &[String]) -> Arrival {
    match arguments {
        [] => Arrival::Nothing,
        [argument] => match argument.parse::<Link>() {
            Ok(link) => Arrival::Pending(link),
            Err(error) => Arrival::Refused(refused_link_line(&error)),
        },
        [_, _, ..] => Arrival::Refused(handed_refusal_line(Refusal::NotALink).to_owned()),
    }
}

#[must_use]
pub fn handed_over(arrival: &Arrival) -> Request {
    match arrival {
        Arrival::Pending(link) => Request::Open(link.clone()),
        Arrival::Nothing => Request::Show,
        Arrival::Refused(_) => Request::Refused(Refusal::NotALink),
    }
}

#[must_use]
pub fn banner_line(link: &Link) -> String {
    format!("Choose the profile to open {}", shortened(link.as_str()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closing {
    Close,
    Stay(Vec<Request>),
}

#[must_use]
pub fn closing(waiting: Vec<Request>) -> Closing {
    if waiting.is_empty() {
        Closing::Close
    } else {
        Closing::Stay(waiting)
    }
}

#[must_use]
pub const fn closes_after_start(request: &LaunchRequest, close_after_launch: bool) -> bool {
    request.link.is_some() || close_after_launch
}

#[must_use]
pub const fn handed_refusal_line(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotALink => {
            "A link given to the launcher was not opened, because it is not a web \
             address. A link that opens starts with http:// or https://."
        }
        Refusal::TooLong => {
            "A link given to the launcher was not opened, because it is too long to pass to this \
             window. Close the launcher and open the link again."
        }
    }
}
