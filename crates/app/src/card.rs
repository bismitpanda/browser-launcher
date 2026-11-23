use std::rc::Rc;
use std::sync::Arc;

use browser_launcher_core::catalog::Profile;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Image, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Styled as _, Window, div, img, px,
};

use crate::action::{CardAction, Item, MenuEntry, pin_toggle};
use crate::face::{Mark, MarkColours};

const WIDTH: Pixels = px(168.);
const HEIGHT: Pixels = px(200.);
const PORTRAIT: Pixels = px(72.);

pub enum Portrait {
    Image(Arc<Image>),
    Mark(Mark),
}

pub type Choose = Rc<dyn Fn(&CardAction, &mut Window, &mut App)>;

pub struct Standing {
    pub pinned: bool,
    pub folder: Option<String>,
    pub menu: Vec<MenuEntry>,
}

pub fn card(
    id: ElementId,
    profile: &Profile,
    portrait: Portrait,
    standing: Standing,
    choose: &Choose,
    cx: &App,
) -> impl IntoElement + use<> {
    let Standing {
        pinned,
        folder,
        menu,
    } = standing;
    let muted = cx.theme().muted_foreground;
    let line = || div().w_full().text_center().truncate();
    let face = Button::new("open")
        .outline()
        .w(WIDTH)
        .h(HEIGHT)
        .accessibility_label(format!("{} in {}", profile.name, profile.browser))
        .on_click(acting(choose, CardAction::Open))
        .child(
            v_flex()
                .w_full()
                .items_center()
                .gap_1()
                .child(portrait_element(portrait, cx))
                .child(
                    line()
                        .pt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(profile.name.clone()),
                )
                .when_some(profile.account.clone(), |this, account| {
                    this.child(line().text_xs().text_color(muted).child(account))
                })
                .child(
                    line()
                        .text_xs()
                        .text_color(muted)
                        .child(profile.browser.clone()),
                )
                .when_some(folder, |this, folder| {
                    this.child(
                        h_flex()
                            .w_full()
                            .justify_center()
                            .gap_1()
                            .text_xs()
                            .text_color(muted)
                            .child(Icon::new(IconName::Folder).xsmall())
                            .child(div().truncate().child(folder)),
                    )
                }),
        );
    let toggle = pin_toggle(pinned);
    let pin = Button::new("pin")
        .ghost()
        .xsmall()
        .icon(if pinned {
            IconName::StarFill
        } else {
            IconName::Star
        })
        .tooltip(toggle.label.clone())
        .accessibility_label(format!("{} {}", toggle.label, profile.name))
        .on_click(acting(choose, toggle.action));
    let entries = Rc::clone(choose);
    div()
        .id(id)
        .relative()
        .child(face)
        .child(
            div()
                .absolute()
                .top_1()
                .right_1()
                .block_mouse_except_scroll()
                .child(pin),
        )
        .context_menu(move |popup, window, cx| {
            menu.iter().fold(popup, |popup, entry| match entry {
                MenuEntry::Item(item) => popup.item(menu_item(item, &entries)),
                MenuEntry::Submenu { label, items } => {
                    let (items, entries) = (items.clone(), Rc::clone(&entries));
                    popup.submenu(label.clone(), window, cx, move |submenu, _, _| {
                        fill(submenu, &items, &entries)
                    })
                }
            })
        })
}

fn fill(menu: PopupMenu, items: &[Item], choose: &Choose) -> PopupMenu {
    items
        .iter()
        .fold(menu, |menu, item| menu.item(menu_item(item, choose)))
}

fn menu_item(item: &Item, choose: &Choose) -> PopupMenuItem {
    PopupMenuItem::new(item.label.clone())
        .checked(item.checked)
        .on_click(acting(choose, item.action))
}

fn acting(
    choose: &Choose,
    action: CardAction,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
    let choose = Rc::clone(choose);
    move |_, window, cx| choose(&action, window, cx)
}

fn portrait_element(portrait: Portrait, cx: &App) -> AnyElement {
    match portrait {
        Portrait::Image(image) => img(image)
            .size(PORTRAIT)
            .rounded_full()
            .flex_shrink_0()
            .into_any_element(),
        Portrait::Mark(mark) => {
            let theme = cx.theme();
            let colours = mark.colours.unwrap_or_else(|| MarkColours {
                fill: theme.secondary.into(),
                letter: theme.secondary_foreground.into(),
            });
            div()
                .size(PORTRAIT)
                .flex_shrink_0()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(colours.fill)
                .text_color(colours.letter)
                .text_3xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(mark.letter)
                .into_any_element()
        }
    }
}
