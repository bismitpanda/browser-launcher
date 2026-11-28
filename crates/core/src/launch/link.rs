use std::str::FromStr;

use unicode_segmentation::UnicodeSegmentation;
use url::{Position, Url};

use crate::launch::Host;

pub const LONGEST_LINK: usize = 32_000;

const LONGEST_SHOWN: usize = 80;
const SHOWN_START: usize = 56;
const SHOWN_END: usize = 23;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link(Url);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error("{} is not a web address", quoted(.text))]
    NotAUrl {
        text: String,
        #[source]
        source: url::ParseError,
    },
    #[error("{} is a {} address", quoted(.text), shortened(.scheme))]
    NotWeb { text: String, scheme: String },
    #[error("The link is too long to give to a browser")]
    TooLong,
}

impl Link {
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    #[must_use]
    pub fn host(&self) -> Host {
        Host::new(&self.0[Position::BeforeHost..Position::AfterHost])
    }

    #[must_use]
    pub fn parts(&self) -> LinkParts<'_> {
        LinkParts {
            scheme: &self.0[..Position::BeforeUsername],
            host: &self.0[Position::BeforeHost..Position::AfterHost],
            port: &self.0[Position::AfterHost..Position::AfterPort],
            path: &self.0[Position::AfterPort..],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkParts<'a> {
    pub scheme: &'a str,
    pub host: &'a str,
    pub port: &'a str,
    pub path: &'a str,
}

impl FromStr for Link {
    type Err = LinkError;

    fn from_str(text: &str) -> Result<Self, LinkError> {
        let url = Url::parse(text).map_err(|source| LinkError::NotAUrl {
            text: text.to_owned(),
            source,
        })?;
        match url.scheme() {
            "http" | "https" if url.as_str().len() > LONGEST_LINK => Err(LinkError::TooLong),
            "http" | "https" => Ok(Self(url)),
            scheme => Err(LinkError::NotWeb {
                text: text.to_owned(),
                scheme: scheme.to_owned(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    #[error("{} is not the name of a site, such as github.com", quoted(.text))]
    NotASite { text: String },
}

impl FromStr for Host {
    type Err = HostError;

    fn from_str(text: &str) -> Result<Self, HostError> {
        let refused = || HostError::NotASite {
            text: text.to_owned(),
        };
        let after_brackets = text.rsplit(']').next().unwrap_or(text);
        if text.is_empty()
            || after_brackets.contains(':')
            || text.contains(['/', '\\', '?', '#', '@'])
            || text.contains(|letter: char| letter.is_whitespace() || letter.is_control())
        {
            return Err(refused());
        }
        let link: Link = format!("https://{text}/").parse().map_err(|_| refused())?;
        let parts = link.parts();
        if parts.host.is_empty() || !parts.port.is_empty() || parts.path != "/" {
            return Err(refused());
        }
        Ok(link.host())
    }
}

#[must_use]
pub fn shortened(text: &str) -> String {
    let pieces: Vec<String> = text.graphemes(true).map(str::to_owned).collect();
    shown(&pieces)
}

#[must_use]
pub fn printable(text: &str) -> String {
    text.graphemes(true).map(escaped).collect()
}

fn quoted(text: &str) -> String {
    let pieces: Vec<String> = text.graphemes(true).map(escaped).collect();
    format!("“{}”", shown(&pieces))
}

fn escaped(grapheme: &str) -> String {
    let mut shown = String::new();
    for letter in grapheme.chars() {
        if letter == '\'' {
            shown.push(letter);
        } else {
            shown.extend(letter.escape_debug());
        }
    }
    shown
}

fn shown(pieces: &[String]) -> String {
    if pieces
        .iter()
        .map(|piece| piece.chars().count())
        .sum::<usize>()
        <= LONGEST_SHOWN
    {
        return pieces.concat();
    }
    format!(
        "{}…{}",
        leading(pieces, SHOWN_START),
        trailing(pieces, SHOWN_END)
    )
}

fn leading(pieces: &[String], budget: usize) -> String {
    let mut taken = String::new();
    let mut used = 0;
    for piece in pieces {
        used += piece.chars().count();
        if used > budget {
            break;
        }
        taken.push_str(piece);
    }
    if taken.is_empty() {
        return pieces
            .iter()
            .flat_map(|piece| piece.chars())
            .take(budget)
            .collect();
    }
    taken
}

fn trailing(pieces: &[String], budget: usize) -> String {
    let reversed: Vec<String> = pieces
        .iter()
        .rev()
        .map(|piece| piece.chars().rev().collect())
        .collect();
    leading(&reversed, budget).chars().rev().collect()
}
