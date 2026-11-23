use browser_launcher_core::session::Filter;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tab::TabBar;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::{App, ClickEvent, Context, Div, Entity, ParentElement as _, Styled as _, Window};

use crate::filter_row::Entry;

const SEARCH: &str = "Search profiles";
const REFRESH: &str = "Read the profiles again";
const FOLDERS: &str = "Folders";
const SETTINGS: &str = "Settings";

pub struct Actions<R, F, S> {
    pub refresh: R,
    pub folders: F,
    pub settings: S,
}

pub fn search_field(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx)
        .placeholder(SEARCH)
        .clean_on_escape()
}

pub fn top_row<R, F, S>(search: &Entity<InputState>, actions: Actions<R, F, S>) -> Div
where
    R: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    S: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    h_flex()
        .gap_2()
        .child(
            Input::new(search)
                .flex_1()
                .aria_label(SEARCH)
                .prefix(Icon::new(IconName::Search))
                .cleanable(true),
        )
        .child(icon_button("refresh", IconName::RefreshCw, REFRESH).on_click(actions.refresh))
        .child(icon_button("folders", IconName::Folder, FOLDERS).on_click(actions.folders))
        .child(icon_button("settings", IconName::Settings, SETTINGS).on_click(actions.settings))
}

fn icon_button(id: &'static str, icon: IconName, label: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .icon(icon)
        .tooltip(label)
        .accessibility_label(label)
}

pub fn filter_row(
    entries: &[Entry],
    selected: Filter,
    select: impl Fn(&Filter, &mut Window, &mut App) + 'static,
) -> TabBar {
    let filters: Vec<Filter> = entries.iter().map(|entry| entry.filter).collect();
    let chosen = filters
        .iter()
        .position(|filter| *filter == selected)
        .unwrap_or_default();
    TabBar::new("folders")
        .pill()
        .small()
        .selected_index(chosen)
        .children(entries.iter().map(|entry| entry.label.clone()))
        .on_click(move |index, window, cx| {
            if let Some(filter) = filters.get(*index) {
                select(filter, window, cx);
            }
        })
}
