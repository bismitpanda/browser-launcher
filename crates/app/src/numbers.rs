#[cfg(test)]
mod tests;

use std::time::Duration;

pub const SHOWN_AFTER: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Primary {
    #[default]
    Up,
    Waiting,
    Shown,
    Spent,
}

impl Primary {
    #[must_use]
    pub const fn modifiers(self, primary_alone: bool) -> Self {
        match (self, primary_alone) {
            (_, false) => Self::Up,
            (Self::Up, true) => Self::Waiting,
            (held, true) => held,
        }
    }

    #[must_use]
    pub const fn waited(self) -> Self {
        match self {
            Self::Waiting => Self::Shown,
            held => held,
        }
    }

    #[must_use]
    pub const fn key(self) -> Self {
        match self {
            Self::Up => Self::Up,
            Self::Waiting | Self::Shown | Self::Spent => Self::Spent,
        }
    }

    #[must_use]
    pub const fn shown(self) -> bool {
        matches!(self, Self::Shown)
    }
}
