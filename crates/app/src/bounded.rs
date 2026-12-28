#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::ops::Range;

use browser_launcher_core::catalog::LONGEST_QUERY;
use browser_launcher_core::layout::{LONGEST_FOLDER_NAME, LONGEST_LOCAL_NAME};
use browser_launcher_core::limits::{SystemLimits, characters, first_characters, fitting};
use browser_launcher_platform::starter;
use gpui_kit::component::input::InputState;
use gpui_kit::{App, ClipboardItem, Entity, Window};

const COUNTED_FROM: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Query,
    FolderName,
    LocalName,
    Path,
}

impl Bound {
    #[must_use]
    pub fn most(self) -> usize {
        match self {
            Self::Query => LONGEST_QUERY,
            Self::FolderName => LONGEST_FOLDER_NAME,
            Self::LocalName => LONGEST_LOCAL_NAME,
            Self::Path => starter().limits().path,
        }
    }

    #[must_use]
    pub fn length(self, text: &str) -> usize {
        match self {
            Self::Query | Self::FolderName | Self::LocalName => characters(text),
            Self::Path => starter().length(OsStr::new(text)),
        }
    }

    #[must_use]
    pub fn fits(self, text: &str) -> bool {
        self.length(text) <= self.most()
    }

    #[must_use]
    pub fn kept<'a>(self, value: &str, selected: Range<usize>, pasted: &'a str) -> &'a str {
        let around = self.length(&value[..selected.start]) + self.length(&value[selected.end..]);
        let room = self.most().saturating_sub(around);
        match self {
            Self::Query | Self::FolderName | Self::LocalName => first_characters(pasted, room),
            Self::Path => fitting(&starter(), pasted, room),
        }
    }
}

#[must_use]
pub fn name_count(value: &str, bound: Bound) -> Option<String> {
    let length = bound.length(value);
    (length >= COUNTED_FROM).then(|| format!("{length}/{}", bound.most()))
}

pub fn bounded(input: InputState, bound: Bound) -> InputState {
    input.validate(move |text, _| bound.fits(text))
}

pub fn pasting(
    state: &Entity<InputState>,
    bound: Bound,
) -> impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static {
    let state = state.clone();
    move |clipboard, window, cx| cut_paste(&state, bound, clipboard, window, cx)
}

fn cut_paste(
    state: &Entity<InputState>,
    bound: Bound,
    clipboard: &ClipboardItem,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(copied) = clipboard.text() else {
        return false;
    };
    let pasted = copied.replace(['\n', '\r'], "");
    let (value, selected) = {
        let input = state.read(cx);
        (input.value().to_string(), input.selected_range())
    };
    let kept = bound.kept(&value, selected, &pasted);
    if kept.len() == copied.len() {
        return false;
    }
    let kept = kept.to_owned();
    state.update(cx, |input, cx| input.replace(kept, window, cx));
    true
}
