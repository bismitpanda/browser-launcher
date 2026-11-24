#[cfg(test)]
mod tests;

use crate::link::Pending;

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
    Unread,
    Unclaimed,
    Font,
    Link,
}

#[derive(Debug, Default)]
pub struct Held {
    pub unreadable: Option<Message>,
    pub unread: Vec<Message>,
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
            Self::Start | Self::Refused | Self::Change | Self::Link
        )
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Unreadable => "card-unreadable",
            Self::Start => "card-start",
            Self::Refused => "card-refused",
            Self::Change => "card-change",
            Self::Unread => "card-unread",
            Self::Unclaimed => "card-unclaimed",
            Self::Font => "card-font",
            Self::Link => "card-link",
        }
    }
}

impl Events {
    pub fn dismiss(&mut self, slot: Slot) {
        match slot {
            Slot::Start => self.start = None,
            Slot::Refused => self.refused = None,
            Slot::Change => self.change = None,
            Slot::Unreadable | Slot::Unread | Slot::Unclaimed | Slot::Font | Slot::Link => {}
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
