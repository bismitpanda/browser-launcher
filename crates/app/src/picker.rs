mod commands;
mod dialogs;

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::{iter, mem};

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::instance::{ClaimError, Holder, Request, Requests};
use browser_launcher_core::launch::Link;
use browser_launcher_core::session::{Filter, Session, Shown, View, kept, view};
use browser_launcher_core::settings::{SettingsEdit, Theme};
use browser_launcher_core::window::{Activations, Frame, SETTLING, Settle, settle};
use browser_launcher_platform::{SystemBrowsers, SystemDirectories, SystemStarter};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClickEvent, Context, Div, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseDownEvent, ParentElement as _, Pixels, Point,
    Render, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Task, Window, div,
};

use crate::action::{Hint, OPEN};
use crate::avatar::{Avatar, avatar};
use crate::empty::{Remedy, empty_state};
use crate::filter_row::{entries, surviving};
use crate::folders_view::{self, FolderForm};
use crate::fonts::{FAMILY, FontError};
use crate::footer::{Detail, IconButton, MORE, PRIVATE, footer, icon_button};
use crate::images::Images;
use crate::keys::{FOLDERS, MENU, SETTINGS, cap};
use crate::link::{Arrival, Closing, banner_line, closing, handed_refusal_line};
use crate::metrics::{
    GUTTER, HAIRLINE, LINE, NAME_TILE_LIFT, SMALL, SPACE_2XL, SPACE_3XL, SPACE_M,
    columns as columns_for,
};
use crate::name::NameLines;
use crate::notice::{edit_line, explained, font_line, store_line, unclaimed_line};
use crate::palette::{self, Palette};
use crate::placement::{frame, framing};
use crate::settings_view::{self, SettingsForm};
use crate::theme;
use crate::tile::{Face, Handlers, Look, Name, name_lines, tile};
use crate::tile_menu::{MenuEvent, OnMenu, TileMenu, menu_layer};
use crate::tip::{Tip, TipOwner, tip_layer};
use crate::top_row::{Select, search_field, top_row};

pub type SystemSession = Session<SystemDirectories, SystemBrowsers, SystemStarter>;

const KEY_CONTEXT: &str = "Picker";
const QUICK_ROW_TITLE: &str = "Pinned and recent";
const DISMISS_LINK: &str = "Dismiss the link";

pub struct Picker {
    session: SystemSession,
    images: Images,
    message: Option<String>,
    link: Option<Link>,
    holder: Rc<Option<Holder>>,
    requests: Arc<Requests>,
    search: Entity<InputState>,
    query: String,
    filter: Filter,
    scroll: ScrollHandle,
    drawn: Option<Criteria>,
    folders: FolderForm,
    settings: SettingsForm,
    setbacks: Setbacks,
    seen: Frame,
    pending: Option<SettingsEdit>,
    settling: Option<Task<()>>,
    activations: Activations,
    selected: Option<ProfileId>,
    columns: usize,
    reveal: bool,
    menu: Option<TileMenu>,
    tip: Option<Tip>,
    tip_wait: Option<(TipOwner, Task<()>)>,
    selected_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _subscriptions: [Subscription; 9],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Criteria {
    query: String,
    filter: Filter,
}

pub struct Setbacks {
    pub unclaimed: Option<ClaimError>,
    pub font: Option<FontError>,
}

fn typeface(setbacks: &Setbacks) -> Option<&'static str> {
    setbacks.font.is_none().then_some(FAMILY)
}

struct Chosen {
    id: ProfileId,
    name: String,
    browser: String,
}

impl Picker {
    pub fn new(
        session: SystemSession,
        setbacks: Setbacks,
        arrival: Arrival,
        holder: Rc<Option<Holder>>,
        requests: Arc<Requests>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let closing = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            closing.update(cx, Self::may_close).unwrap_or(true)
        });
        let (link, message) = match arrival {
            Arrival::Nothing => (None, None),
            Arrival::Pending(link) => (Some(link), None),
            Arrival::Refused(line) => (None, Some(line)),
        };
        theme::apply(session.settings().theme, typeface(&setbacks), window, cx);
        let appearance = cx.observe_window_appearance(window, |picker, window, cx| {
            let chosen = picker.session.settings().theme;
            if chosen == Theme::System {
                theme::apply(chosen, typeface(&picker.setbacks), window, cx);
            }
        });
        let search = cx.new(|cx| search_field(window, cx));
        search.update(cx, |state, cx| state.focus(window, cx));
        let searching = cx.subscribe_in(&search, window, |picker, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                picker.query = state.read(cx).value().to_string();
                picker.selected = None;
                picker.menu = None;
                picker.hide_tip(cx);
                cx.notify();
            }
        });
        let composing = cx.observe(&search, |_, _, cx| cx.notify());
        let routing = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let ours = event
                .context_stack
                .iter()
                .any(|context| context.contains(KEY_CONTEXT));
            if ours && !window.has_active_dialog(cx) {
                routing
                    .update(cx, |picker, cx| picker.key(&event.keystroke, window, cx))
                    .ok();
            }
        });
        let folders = FolderForm::new(window, cx);
        let adding = cx.subscribe_in(&folders.name, window, |picker, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                picker.add_folder(window, cx);
            }
        });
        let renaming =
            cx.subscribe_in(&folders.new_name, window, |picker, _, event, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    picker.save_rename(window, cx);
                }
            });
        let moved = cx.observe_window_bounds(window, |picker, window, cx| picker.moved(window, cx));
        let activated = cx.observe_window_activation(window, |picker, window, cx| {
            if picker.activations.refreshes(window.is_window_active()) {
                picker.refresh(cx);
            }
        });
        let closed = cx.on_release(|picker, _| {
            picker.record_pending();
        });
        Self {
            session,
            images: Images::default(),
            message,
            link,
            holder,
            requests,
            search,
            query: String::new(),
            filter: Filter::Every,
            scroll: ScrollHandle::new(),
            drawn: None,
            folders,
            settings: SettingsForm::new(window, cx),
            setbacks,
            seen: frame(window),
            pending: None,
            settling: None,
            activations: Activations::opened(window.is_window_active()),
            selected: None,
            columns: columns_for(window.viewport_size().width),
            reveal: false,
            menu: None,
            tip: None,
            tip_wait: None,
            selected_bounds: Rc::new(Cell::new(None)),
            _subscriptions: [
                appearance, searching, composing, keys, adding, renaming, moved, activated, closed,
            ],
        }
    }

    pub fn answer(&mut self, request: Request, cx: &mut Context<Self>) {
        match request {
            Request::Show => {}
            Request::Open(link) => self.link = Some(link),
            Request::Refused(refusal) => {
                self.message = Some(handed_refusal_line(refusal).to_owned());
            }
        }
        cx.notify();
    }

    fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        let holder = Rc::clone(&self.holder);
        let holder = holder.as_ref().as_ref();
        if let Some(holder) = holder {
            holder.stop_answering();
        }
        match closing(iter::from_fn(|| self.requests.take()).collect()) {
            Closing::Close => {
                release(holder);
                true
            }
            Closing::Stay(waiting) => {
                for request in waiting {
                    self.answer(request, cx);
                }
                if let Some(holder) = holder {
                    holder.answer_again();
                }
                false
            }
        }
    }

    fn dismiss_link(&mut self, cx: &mut Context<Self>) {
        self.link = None;
        cx.notify();
    }

    fn forget_images(&mut self) {
        self.images.clear();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.session.refresh() == Shown::Changed {
            self.forget_images();
            cx.notify();
        }
    }

    fn moved(&mut self, window: &Window, cx: &Context<Self>) {
        let now = frame(window);
        match settle(mem::replace(&mut self.seen, now), now, framing(window)) {
            Settle::Keep => {}
            Settle::Drop => {
                self.pending = None;
                self.settling = None;
            }
            Settle::Wait(edit) => {
                self.pending = Some(edit);
                let settled = cx.background_executor().timer(SETTLING);
                self.settling = Some(cx.spawn(async move |picker, cx| {
                    settled.await;
                    picker
                        .update(cx, |picker, cx| {
                            if let Some(line) = picker.record_pending() {
                                picker.message = Some(line);
                                cx.notify();
                            }
                        })
                        .ok();
                }));
            }
        }
    }

    fn record_pending(&mut self) -> Option<String> {
        let edit = self.pending.take()?;
        if self.session.store_failure().is_some() {
            return None;
        }
        self.session
            .edit_settings(&edit)
            .err()
            .map(|error| edit_line(&error))
    }

    fn select_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        self.menu = None;
        self.hide_tip(cx);
        cx.notify();
    }

    fn remedy(&mut self, remedy: Remedy, window: &mut Window, cx: &mut Context<Self>) {
        match remedy {
            Remedy::OpenSettings => self.open_settings(window, cx),
            Remedy::ClearSearch => self.clear_query(window, cx),
            Remedy::ShowEvery => self.filter = Filter::Every,
        }
        cx.notify();
    }
}

fn shown<'a>(session: &'a SystemSession, query: &str, filter: &mut Filter) -> View<'a> {
    *filter = surviving(*filter, session.layout());
    view(session.profiles(), session.layout(), query, *filter)
}

fn scroll_to_top_on_change(drawn: &mut Option<Criteria>, scroll: &ScrollHandle, now: Criteria) {
    if drawn.as_ref() != Some(&now) {
        scroll.set_offset(Point::default());
        *drawn = Some(now);
    }
}

impl From<&Profile> for Chosen {
    fn from(profile: &Profile) -> Self {
        Self {
            id: profile.id.clone(),
            name: profile.name.clone(),
            browser: profile.browser.clone(),
        }
    }
}

struct Placed<'a> {
    profile: &'a Profile,
    digit: Option<usize>,
    emphasis: &'a [Range<usize>],
}

enum Block<'a> {
    Label(String),
    Row(Vec<Placed<'a>>),
    Separator,
}

fn blocks<'a>(shown: &'a View<'a>, columns: usize) -> Vec<Block<'a>> {
    let placed = |profile, digit| Placed {
        profile,
        digit,
        emphasis: &[],
    };
    match shown {
        View::Zones { quick, rest } => {
            let mut blocks = Vec::new();
            if !quick.is_empty() {
                blocks.push(Block::Label(QUICK_ROW_TITLE.to_owned()));
                blocks.push(Block::Row(
                    quick
                        .iter()
                        .enumerate()
                        .map(|(index, profile)| placed(*profile, Some(index + 1)))
                        .collect(),
                ));
                if !rest.is_empty() {
                    blocks.push(Block::Separator);
                }
            }
            blocks.extend(
                rest.chunks(columns).map(|row| {
                    Block::Row(row.iter().map(|profile| placed(*profile, None)).collect())
                }),
            );
            blocks
        }
        View::Matches(found) => {
            let mut blocks: Vec<Block> = (!found.is_empty())
                .then(|| Block::Label(matches_label(found.len())))
                .into_iter()
                .collect();
            blocks.extend(found.chunks(columns).map(|row| {
                Block::Row(
                    row.iter()
                        .map(|found| Placed {
                            profile: found.profile,
                            digit: None,
                            emphasis: &found.emphasis,
                        })
                        .collect(),
                )
            }));
            blocks
        }
    }
}

fn matches_label(count: usize) -> String {
    if count == 1 {
        "1 profile matches".to_owned()
    } else {
        format!("{count} profiles match")
    }
}

struct Drawing<'a> {
    images: &'a mut Images,
    selected: Option<&'a ProfileId>,
    shared: &'a Rc<Cell<Option<Bounds<Pixels>>>>,
    family: &'a SharedString,
    palette: &'a Palette,
    matching: bool,
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = palette::current(cx);
        let columns = columns_for(window.viewport_size().width);
        self.columns = columns;
        let select: Select = Rc::new(cx.listener(|picker, filter: &Filter, _, cx| {
            picker.select_filter(*filter, cx);
        }));
        let dismiss = cx.listener(|picker, _: &ClickEvent, _, cx| picker.dismiss_link(cx));
        let on_menu: OnMenu = Rc::new(cx.listener(|picker, event: &MenuEvent, window, cx| {
            picker.menu_event(event, window, cx);
        }));
        let family = cx.theme().font_family.clone();
        let mut children: Vec<AnyElement> = self.failure_lines(&palette);
        let Self {
            session,
            images,
            message,
            link,
            search,
            query,
            filter,
            scroll,
            drawn,
            selected,
            reveal,
            menu,
            tip,
            selected_bounds,
            ..
        } = self;
        let layout = session.layout();
        let shown = shown(session, query, filter);
        scroll_to_top_on_change(
            drawn,
            scroll,
            Criteria {
                query: query.clone(),
                filter: *filter,
            },
        );
        *selected = kept(selected.as_ref(), &shown, layout, link.as_ref())
            .map(|profile| profile.id.clone());
        let current = selected.as_ref().and_then(|id| {
            shown
                .profiles()
                .into_iter()
                .find(|profile| profile.id == *id)
        });
        if menu
            .as_ref()
            .is_some_and(|menu| current.is_none_or(|profile| profile.id != menu.profile))
        {
            *menu = None;
        }
        let empty = empty_state(
            session.browsers(),
            session.profiles(),
            &shown,
            query,
            *filter,
            layout,
        );
        let mut drawing = Drawing {
            images,
            selected: selected.as_ref(),
            shared: selected_bounds,
            family: &family,
            palette: &palette,
            matching: matches!(shown, View::Matches(_)),
        };
        let (mut first_row, mut revealed) = (None, None);
        for block in blocks(&shown, columns) {
            let element = match block {
                Block::Label(text) => zone_label(text, &palette).into_any_element(),
                Block::Separator => div()
                    .mt(SPACE_2XL)
                    .mb(SPACE_2XL - HAIRLINE)
                    .mx(SPACE_M)
                    .h(HAIRLINE)
                    .bg(palette.line)
                    .into_any_element(),
                Block::Row(placed) => {
                    first_row.get_or_insert(children.len());
                    if placed
                        .iter()
                        .any(|placed| Some(&placed.profile.id) == drawing.selected)
                    {
                        revealed = Some(children.len());
                    }
                    let tiles: Vec<AnyElement> = placed
                        .iter()
                        .map(|placed| tile_element(placed, &mut drawing, window, cx))
                        .collect();
                    h_flex().items_start().children(tiles).into_any_element()
                }
            };
            children.push(element);
        }
        if let Some(index) = revealed.filter(|_| mem::take(reveal)) {
            if Some(index) == first_row {
                scroll.set_offset(Point::default());
            } else {
                scroll.scroll_to_item(index);
            }
        }
        let remedy = empty.as_ref().and_then(|empty| empty.remedy).map(|remedy| {
            Button::new("remedy")
                .outline()
                .label(remedy.label())
                .on_click(cx.listener(move |picker, _: &ClickEvent, window, cx| {
                    picker.remedy(remedy, window, cx);
                }))
        });
        let detail = current.map(|profile| Detail {
            icon: drawing.images.icon(profile),
            browser: profile.browser.clone(),
            account: profile.account.clone(),
        });
        let buttons = vec![
            Self::footer_button(FOLDERS_BUTTON, cap(FOLDERS, cx), &palette, cx),
            Self::footer_button(SETTINGS_BUTTON, cap(SETTINGS, cx), &palette, cx),
        ];
        let hints = vec![
            (Hint::Enter, OPEN),
            (Hint::ShiftEnter, PRIVATE),
            (Hint::Shortcut(MENU), MORE),
        ];
        let menu = menu
            .as_ref()
            .map(|menu| menu_layer(menu, window.viewport_size(), &palette, &on_menu, cx));
        let tip = tip.as_ref().map(|tip| tip_layer(tip, &palette));
        let muted = palette.secondary;
        let top = top_row(
            search,
            search.read(cx).value().is_empty(),
            &entries(layout),
            *filter,
            &select,
            &palette,
        );
        v_flex()
            .key_context(KEY_CONTEXT)
            .size_full()
            .bg(palette.window)
            .text_color(palette.text)
            .child(top)
            .child(
                v_flex()
                    .flex_shrink_0()
                    .px(GUTTER)
                    .gap_3()
                    .when_some(link.as_ref().map(banner_line), |this, line| {
                        this.pt_3().child(link_banner(line, dismiss, cx))
                    })
                    .when_some(message.clone(), |this, line| {
                        this.pt_3().child(text_line(line, palette.error))
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("profiles")
                            .size_full()
                            .track_scroll(scroll)
                            .overflow_y_scroll()
                            .px(GUTTER)
                            .pt(SPACE_3XL)
                            .pb(SPACE_2XL)
                            .children(children)
                            .when_some(empty, |this, empty| {
                                this.child(
                                    v_flex()
                                        .pt_16()
                                        .items_center()
                                        .gap_3()
                                        .child(div().text_color(muted).child(empty.sentence))
                                        .children(remedy),
                                )
                            }),
                    )
                    .vertical_scrollbar(scroll),
            )
            .child(footer(detail, hints, buttons, &palette, cx))
            .children(menu)
            .children(tip)
    }
}

fn tile_element(
    placed: &Placed<'_>,
    drawing: &mut Drawing<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> AnyElement {
    let Placed {
        profile,
        digit,
        emphasis,
    } = *placed;
    let palette = drawing.palette;
    let selected = drawing.selected == Some(&profile.id);
    let face = match avatar(profile) {
        Avatar::Picture(bytes) => Face::Picture(drawing.images.picture(profile, bytes)),
        Avatar::Initials { letters, swatch } => Face::Initials {
            letters,
            colours: palette.swatches[swatch],
        },
    };
    let NameLines { text, kept, cut } = name_lines(&profile.name, window, drawing.family);
    let emphasis = emphasis
        .iter()
        .filter(|range| range.start < kept)
        .map(|range| range.start..range.end.min(kept))
        .collect();
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let owner = TipOwner::Tile(profile.id.clone());
    let (id, menu_id) = (profile.id.clone(), profile.id.clone());
    let full_name = SharedString::from(profile.name.clone());
    let hovered_bounds = Rc::clone(&bounds);
    let shared = Rc::clone(drawing.shared);
    let look = Look {
        label: format!("{} in {}", profile.name, profile.browser),
        face,
        badge: drawing.images.icon(profile),
        digit,
        selected,
        name: Name {
            text,
            emphasis,
            matching: drawing.matching,
        },
    };
    let handlers = Handlers {
        open: cx.listener(move |picker, _: &ClickEvent, window, cx| {
            picker.open_profile(&id, false, window, cx);
        }),
        menu: cx.listener(move |picker, event: &MouseDownEvent, _, cx| {
            picker.open_menu(menu_id.clone(), event.position, cx);
        }),
        hover: cx.listener(move |picker, hovered: &bool, _, cx| {
            if cut {
                let mut tip = Tip::above(owner.clone(), full_name.clone(), hovered_bounds.get());
                tip.lift = NAME_TILE_LIFT;
                picker.hover_tip(*hovered, tip, cx);
            }
        }),
        bounds: move |tile: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            bounds.set(tile);
            if selected {
                shared.set(Some(tile));
            }
        },
    };
    tile(
        SharedString::from(format!(
            "tile-{}-{}",
            profile.id.data_dir.display(),
            profile.id.selector.display()
        )),
        look,
        palette,
        handlers,
    )
    .into_any_element()
}

impl Picker {
    fn failure_lines(&self, palette: &Palette) -> Vec<AnyElement> {
        self.session
            .store_failure()
            .map(|failure| store_line(failure))
            .into_iter()
            .chain(
                self.session
                    .failures()
                    .iter()
                    .map(|failure| explained(failure)),
            )
            .chain(self.setbacks.unclaimed.as_ref().map(unclaimed_line))
            .chain(
                self.setbacks
                    .font
                    .as_ref()
                    .map(|font| font_line(font).to_owned()),
            )
            .map(|line| text_line(line, palette.error).pb_2().into_any_element())
            .collect()
    }

    fn footer_button(
        place: FooterPlace,
        key: String,
        palette: &Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let FooterPlace {
            id,
            icon,
            label,
            open,
        } = place;
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let hovered_bounds = Rc::clone(&bounds);
        icon_button(
            IconButton {
                id,
                icon,
                label,
                click: cx.listener(move |picker, _: &ClickEvent, window, cx| {
                    picker.hide_tip(cx);
                    open(picker, window, cx);
                }),
                hover: cx.listener(move |picker, hovered: &bool, _, cx| {
                    let mut tip = Tip::above(TipOwner::Button(id), label, hovered_bounds.get());
                    tip.key = Some(key.clone());
                    picker.hide_tip(cx);
                    picker.hover_tip(*hovered, tip, cx);
                }),
                bounds: move |button: Bounds<Pixels>, _: &mut Window, _: &mut App| {
                    bounds.set(button);
                },
            },
            palette,
        )
    }
}

#[derive(Clone, Copy)]
struct FooterPlace {
    id: &'static str,
    icon: IconName,
    label: &'static str,
    open: fn(&mut Picker, &mut Window, &mut Context<Picker>),
}

const FOLDERS_BUTTON: FooterPlace = FooterPlace {
    id: "folders",
    icon: IconName::Folder,
    label: folders_view::TITLE,
    open: Picker::open_folders,
};

const SETTINGS_BUTTON: FooterPlace = FooterPlace {
    id: "settings",
    icon: IconName::Settings,
    label: settings_view::TITLE,
    open: Picker::open_settings,
};

fn zone_label(text: String, palette: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .pl(SPACE_M)
        .mb(SPACE_M)
        .text_size(SMALL)
        .line_height(LINE)
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.secondary)
        .child(text)
}

pub fn release(holder: Option<&Holder>) {
    if let Some(Err(error)) = holder.map(Holder::release) {
        eprintln!("The note telling a second start where to reach this one stays behind: {error}");
    }
}

pub fn text_line(line: String, colour: Hsla) -> Div {
    div().text_sm().text_color(colour).child(line)
}

fn link_banner(
    line: String,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    h_flex()
        .gap_2()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .child(Icon::new(gpui_kit::component::IconName::Globe))
        .child(div().flex_1().min_w_0().truncate().text_sm().child(line))
        .child(
            Button::new("dismiss-link")
                .ghost()
                .xsmall()
                .icon(gpui_kit::component::IconName::Close)
                .tooltip(DISMISS_LINK)
                .accessibility_label(DISMISS_LINK)
                .on_click(dismiss),
        )
}
