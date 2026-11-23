#[cfg(test)]
mod tests;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::LaunchRequest;
use browser_launcher_core::layout::Edit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    Open,
    OpenPrivate,
    Pin,
    Unpin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Launch(LaunchRequest),
    Edit(Edit),
}

impl CardAction {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::OpenPrivate => "Open in a private window",
            Self::Pin => "Pin",
            Self::Unpin => "Unpin",
        }
    }

    #[must_use]
    pub fn choice(self, profile: &ProfileId) -> Choice {
        match self {
            Self::Open => Choice::Launch(LaunchRequest::default()),
            Self::OpenPrivate => Choice::Launch(LaunchRequest {
                private_window: true,
                link: None,
            }),
            Self::Pin => Choice::Edit(Edit::Pin(profile.clone())),
            Self::Unpin => Choice::Edit(Edit::Unpin(profile.clone())),
        }
    }
}

#[must_use]
pub const fn pin_toggle(pinned: bool) -> CardAction {
    if pinned {
        CardAction::Unpin
    } else {
        CardAction::Pin
    }
}

#[must_use]
pub const fn menu(pinned: bool) -> [CardAction; 3] {
    [
        CardAction::Open,
        CardAction::OpenPrivate,
        pin_toggle(pinned),
    ]
}
