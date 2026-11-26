#[cfg(test)]
mod tests;

use gpui_kit::SharedString;

use crate::link::Pending;
use crate::notice::told;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub lead: &'static str,
    pub quote: Option<String>,
    pub text: String,
    pub cause: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Unreadable,
    Start,
    Refused,
    Change,
    Reading,
    Slow,
    Unread,
    Skipped(usize),
    Unclaimed,
    Font,
    Link,
}

#[derive(Debug, Default)]
pub struct Held {
    pub unreadable: Option<Message>,
    pub reading: Option<Message>,
    pub slow: Option<Message>,
    pub unread: Vec<Message>,
    pub skipped: Vec<Message>,
    pub unclaimed: Option<Message>,
    pub font: Option<Message>,
}

#[derive(Debug, Default)]
pub struct Events {
    pub start: Option<Message>,
    pub refused: Option<Message>,
    pub change: Option<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body<'a> {
    Text(Message),
    Link(&'a Pending),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card<'a> {
    pub slot: Slot,
    pub body: Body<'a>,
}

impl Slot {
    #[must_use]
    pub const fn dismissible(self) -> bool {
        matches!(
            self,
            Self::Start | Self::Refused | Self::Change | Self::Slow | Self::Skipped(_) | Self::Link
        )
    }

    #[must_use]
    pub const fn neutral(self) -> bool {
        matches!(
            self,
            Self::Reading | Self::Slow | Self::Skipped(_) | Self::Link
        )
    }

    #[must_use]
    pub fn id(self) -> SharedString {
        match self {
            Self::Unreadable => "card-unreadable".into(),
            Self::Start => "card-start".into(),
            Self::Refused => "card-refused".into(),
            Self::Change => "card-change".into(),
            Self::Reading => "card-reading".into(),
            Self::Slow => "card-slow".into(),
            Self::Unread => "card-unread".into(),
            Self::Skipped(index) => format!("card-skipped-{index}").into(),
            Self::Unclaimed => "card-unclaimed".into(),
            Self::Font => "card-font".into(),
            Self::Link => "card-link".into(),
        }
    }
}

impl Events {
    pub fn dismiss(&mut self, slot: Slot) {
        match slot {
            Slot::Start => self.start = None,
            Slot::Refused => self.refused = None,
            Slot::Change => self.change = None,
            Slot::Unreadable
            | Slot::Reading
            | Slot::Slow
            | Slot::Unread
            | Slot::Skipped(_)
            | Slot::Unclaimed
            | Slot::Font
            | Slot::Link => {}
        }
    }
}

#[must_use]
pub fn stacked<'a>(held: Held, events: &Events, link: Option<&'a Pending>) -> Vec<Card<'a>> {
    let text = |slot, message: Option<Message>| {
        message.map(|message| Card {
            slot,
            body: Body::Text(message),
        })
    };
    let mut cards: Vec<Card<'a>> = [
        text(Slot::Unreadable, held.unreadable),
        text(Slot::Start, events.start.clone()),
        text(Slot::Refused, events.refused.clone()),
        text(Slot::Change, events.change.clone()),
        text(Slot::Reading, held.reading),
        text(Slot::Slow, held.slow),
    ]
    .into_iter()
    .flatten()
    .collect();
    cards.extend(
        held.unread
            .into_iter()
            .filter_map(|message| text(Slot::Unread, Some(message))),
    );
    cards.extend(
        held.skipped
            .into_iter()
            .enumerate()
            .filter_map(|(index, message)| text(Slot::Skipped(index), Some(message))),
    );
    cards.extend(
        [
            text(Slot::Unclaimed, held.unclaimed),
            text(Slot::Font, held.font),
        ]
        .into_iter()
        .flatten(),
    );
    cards.extend(link.map(|pending| Card {
        slot: Slot::Link,
        body: Body::Link(pending),
    }));
    cards
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    One,
    Two,
    Cut,
}

#[must_use]
pub const fn card_lines(wrapped: usize) -> Lines {
    match wrapped {
        0 | 1 => Lines::One,
        2 => Lines::Two,
        _ => Lines::Cut,
    }
}

#[must_use]
pub fn card_tip(message: &Message, lines: Lines) -> Option<String> {
    if lines == Lines::Cut {
        Some(told(message))
    } else {
        message.cause.clone()
    }
}
