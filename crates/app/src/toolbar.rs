use std::rc::Rc;

use browser_launcher_core::catalog::Order;
use browser_launcher_core::session::Filter;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::TabBar;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::{App, ClickEvent, Context, Div, Entity, ParentElement as _, Styled as _, Window};

use crate::filter_row::Entry;
use crate::ordering::{ORDERS, label};

const SEARCH: &str = "Search profiles";
const REFRESH: &str = "Read the profiles again";
const FOLDERS: &str = "Folders";
const SETTINGS: &str = "Settings";

pub type ChooseOrder = Rc<dyn Fn(&Order, &mut Window, &mut App)>;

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

pub fn top_row<R, F, S>(
    search: &Entity<InputState>,
    order: Order,
    choose_order: ChooseOrder,
    actions: Actions<R, F, S>,
) -> Div
where
    R: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    S: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let ordering = Button::new("order")
        .outline()
        .label(label(order))
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| {
            ORDERS.into_iter().fold(menu, |menu, offered| {
                let choose_order = Rc::clone(&choose_order);
                menu.item(
                    PopupMenuItem::new(label(offered))
                        .checked(offered == order)
                        .on_click(move |_, window, cx| choose_order(&offered, window, cx)),
                )
            })
        });
    h_flex()
        .gap_2()
        .child(
            Input::new(search)
                .flex_1()
                .aria_label(SEARCH)
                .prefix(Icon::new(IconName::Search))
                .cleanable(true),
        )
        .child(ordering)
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
