use std::time::SystemTime;

use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::launch::LaunchRequest;
use browser_launcher_core::layout::Edit;
use browser_launcher_core::session::{Step, View, kept, moved};
use gpui_kit::{Context, Keystroke, Pixels, Point, ScrollHandle, Window, point};

use super::{Chosen, Picker, shown};
use crate::action::{
    Choice, Cursor, Spot, TileAction, action_at, hovered, menu, opened, pin_toggle, stepped,
};
use crate::keys::{Command, Routing, State, press, route};
use crate::link::closes_after_start;
use crate::metrics::{MENU_WIDTH, SPACE_M, SPACE_XS};
use crate::notice::{not_kept, not_started, unrecorded};
use crate::placement;
use crate::tile_menu::{MenuEvent, TileMenu};
use crate::tip::{DELAY, Tip, TipOwner};

impl Picker {
    pub(super) fn key(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.touched();
        self.hide_tip(cx);
        let place = self.place(window, cx);
        let mut filter = self.filter;
        let state = State {
            place,
            blank: matches!(
                shown(&self.session, &self.query, &mut filter, self.columns),
                View::Zones { .. }
            ),
            menu: self.menu.is_some() || self.more.is_some(),
            numbered: self.numbered.len(),
            link: self.link.is_some(),
        };
        match route(press(keystroke, cx), state) {
            Routing::Field => {}
            Routing::Drop => cx.stop_propagation(),
            Routing::Run(command) => {
                cx.stop_propagation();
                self.hide_tip(cx);
                self.run(command, window, cx);
            }
        }
    }

    fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.more.is_some() && self.run_more(command, cx) {
            return;
        }
        match command {
            Command::Step(step) => self.step(step, cx),
            Command::Open { private } => {
                if let Some(id) = self.current() {
                    self.open_profile(&id, private, window, cx);
                }
            }
            Command::Numbered(number) => {
                if let Some(id) = number
                    .checked_sub(1)
                    .and_then(|index| self.numbered.get(index))
                    .cloned()
                {
                    self.selected = Some(id.clone());
                    self.open_profile(&id, false, window, cx);
                }
            }
            Command::Always => self.toggle_always(cx),
            Command::Menu => {
                if self.menu.take().is_none() {
                    self.open_menu_by_key(false, window, cx);
                }
                cx.notify();
            }
            Command::Move => {
                if self.menu.is_none() {
                    self.open_menu_by_key(true, window, cx);
                } else {
                    self.open_move();
                }
                cx.notify();
            }
            Command::Pin => {
                self.menu = None;
                if let Some(id) = self.current() {
                    let action = pin_toggle(self.session.layout().is_pinned(&id));
                    self.act(&id, action, window, cx);
                }
            }
            Command::Rename => {
                self.menu = None;
                if let Some(id) = self.current() {
                    self.start_naming(id, window, cx);
                }
            }
            Command::Clear => self.clear_query(window, cx),
            Command::Close => {
                if self.may_close(cx) {
                    window.remove_window();
                }
            }
            Command::Settings => {
                self.menu = None;
                self.open_settings(window, cx);
            }
            Command::Folders => {
                self.menu = None;
                self.open_folders(window, cx);
            }
            Command::MenuStep(step) => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.cursor = stepped(&menu.lines, menu.cursor, step);
                    if let Some(sub) = menu.cursor.sub {
                        menu.scroll.scroll_to_item(sub);
                    }
                }
                cx.notify();
            }
            Command::MenuChoose => {
                if let Some(spot) = self.menu.as_ref().map(|menu| menu.cursor.spot()) {
                    self.choose_spot(spot, window, cx);
                }
            }
            Command::MenuBack => {
                if let Some(menu) = self.menu.as_mut()
                    && menu.cursor.sub.take().is_none()
                {
                    self.menu = None;
                }
                cx.notify();
            }
            Command::Back => self.show_grid(window, cx),
            Command::Cancel => self.cancel(window, cx),
            Command::IconStep(step) => self.step_icon(step, cx),
            Command::IconChoose => self.choose_at_cursor(cx),
        }
    }

    fn run_more(&mut self, command: Command, cx: &mut Context<Self>) -> bool {
        let count = self.folded.len();
        let Some(more) = self.more.as_mut() else {
            return false;
        };
        match command {
            Command::MenuStep(step) if count > 0 => {
                more.cursor = match step {
                    Step::Up | Step::Left => more.cursor.checked_sub(1).unwrap_or(count - 1),
                    Step::Down | Step::Right => (more.cursor + 1) % count,
                };
                more.scroll.scroll_to_item(more.cursor);
            }
            Command::MenuChoose => {
                let chosen = self.folded.get(more.cursor).map(|entry| entry.filter);
                self.more = None;
                if let Some(filter) = chosen {
                    self.select_filter(filter, cx);
                }
            }
            Command::MenuBack | Command::Menu => self.more = None,
            _ => return false,
        }
        cx.notify();
        true
    }

    fn current(&self) -> Option<ProfileId> {
        let mut filter = self.filter;
        let shown = shown(&self.session, &self.query, &mut filter, self.columns);
        kept(
            self.selected.as_ref(),
            &shown,
            self.session.layout(),
            self.link.as_ref().map(|pending| &pending.link),
        )
        .map(|profile| profile.id.clone())
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        let Some(from) = self.current() else {
            return;
        };
        let shown = shown(&self.session, &self.query, &mut self.filter, self.columns);
        if let Some(to) = moved(&shown, self.columns, &from, step) {
            self.selected = Some(to.id.clone());
            self.reveal = true;
            cx.notify();
        }
    }

    pub(super) fn open_profile(
        &mut self,
        id: &ProfileId,
        private: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        self.hide_tip(cx);
        self.selected = Some(id.clone());
        let action = if private {
            TileAction::OpenPrivate
        } else {
            TileAction::Open
        };
        self.act(id, action, window, cx);
    }

    fn act(
        &mut self,
        id: &ProfileId,
        action: TileAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action.choice(id, self.link.as_ref().map(|pending| &pending.link)) {
            Choice::Launch(request) => self.start(id, &request, window, cx),
            Choice::Edit(edit) => self.edit(&edit, cx),
            Choice::Folders => self.open_new_folder(window, cx),
            Choice::Rename => self.start_naming(id.clone(), window, cx),
            Choice::UseBrowsersName => self.use_browsers_name(id, window, cx),
        }
    }

    fn start(
        &mut self,
        id: &ProfileId,
        request: &LaunchRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chosen) = self
            .session
            .profiles()
            .iter()
            .find(|profile| profile.id == *id)
            .map(Chosen::from)
        else {
            return;
        };
        let always =
            request.link.is_some() && self.link.as_ref().is_some_and(|pending| pending.always);
        match self
            .session
            .launch(&chosen.id, request, SystemTime::now(), always)
        {
            Ok(launched) => {
                self.events.start = None;
                self.events.change = launched.unrecorded.as_ref().map(unrecorded);
                if request.link.is_some() {
                    self.link = None;
                }
                if closes_after_start(request, self.session.settings().close_after_launch)
                    && self.may_close(cx)
                {
                    window.remove_window();
                }
            }
            Err(error) => {
                self.events.start = Some(not_started(&chosen.name, &chosen.browser, &error));
            }
        }
        cx.notify();
    }

    fn edit(&mut self, edit: &Edit, cx: &mut Context<Self>) {
        self.events.change = self
            .session
            .edit_layout(edit)
            .err()
            .map(|error| not_kept(&error));
        cx.notify();
    }

    pub(super) fn clear_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.query.clear();
        self.selected = None;
        cx.notify();
    }

    pub(super) fn menu_for(&self, id: ProfileId, at: Point<Pixels>, leftward: bool) -> TileMenu {
        let layout = self.session.layout();
        let renamed_from = self
            .session
            .profiles()
            .iter()
            .find(|profile| profile.id == id && profile.local_name.is_some())
            .map(|profile| profile.name.as_str());
        let lines = menu(
            layout.is_pinned(&id),
            layout.folder_of(&id).map(|folder| folder.id),
            &layout.folders,
            renamed_from,
        );
        TileMenu {
            profile: id,
            at,
            lines,
            cursor: Cursor::default(),
            leftward,
            scroll: ScrollHandle::new(),
        }
    }

    fn open_move(&mut self) {
        if let Some(menu) = self.menu.as_mut() {
            menu.cursor = opened(&menu.lines, menu.cursor);
            if let Some(sub) = menu.cursor.sub {
                menu.scroll.scroll_to_item(sub);
            }
        }
    }

    fn open_menu_by_key(&mut self, moving: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(id) = self.current() else {
            return;
        };
        let Some(bounds) = self.selected_bounds.get() else {
            self.reveal = true;
            let picker = cx.weak_entity();
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |window, cx| {
                    picker
                        .update(cx, |picker, cx| {
                            if picker.menu.is_none() && picker.selected_bounds.get().is_some() {
                                picker.open_menu_by_key(moving, window, cx);
                                cx.notify();
                            }
                        })
                        .ok();
                });
            });
            return;
        };
        let right = bounds.right() + SPACE_XS;
        let fits_right = right + MENU_WIDTH + SPACE_M <= placement::content(window).right();
        let left = if fits_right {
            right
        } else {
            bounds.left() - SPACE_XS - MENU_WIDTH
        };
        let at = point(left, bounds.top());
        self.menu = Some(self.menu_for(id, at, !fits_right));
        if moving {
            self.open_move();
        }
        self.hide_tip(cx);
    }

    pub(super) fn open_menu(&mut self, id: ProfileId, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.selected = Some(id.clone());
        self.menu = Some(self.menu_for(id, at, false));
        self.hide_tip(cx);
        cx.notify();
    }

    pub(super) fn menu_event(
        &mut self,
        event: &MenuEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            MenuEvent::Hover(spot) => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.cursor = hovered(&menu.lines, menu.cursor, *spot);
                }
            }
            MenuEvent::Choose(spot) => self.choose_spot(*spot, window, cx),
            MenuEvent::Dismiss => self.menu = None,
        }
        cx.notify();
    }

    fn choose_spot(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        match action_at(&menu.lines, menu.cursor, spot) {
            Some(action) => {
                let id = menu.profile.clone();
                self.menu = None;
                self.act(&id, action, window, cx);
            }
            None => menu.cursor = opened(&menu.lines, menu.cursor),
        }
        cx.notify();
    }

    pub(super) fn hover_tip(&mut self, hovered: bool, tip: Tip, cx: &mut Context<Self>) {
        if hovered {
            let owner = tip.owner.clone();
            let wait = cx.background_executor().timer(DELAY);
            let showing = cx.spawn(async move |picker, cx| {
                wait.await;
                picker
                    .update(cx, |picker, cx| {
                        picker.tip_wait = None;
                        picker.tip = Some(tip);
                        cx.notify();
                    })
                    .ok();
            });
            self.tip_wait = Some((owner, showing));
        } else {
            let owns = |owner: &TipOwner| *owner == tip.owner;
            if self.tip_wait.as_ref().is_some_and(|(owner, _)| owns(owner)) {
                self.tip_wait = None;
            }
            if self.tip.as_ref().is_some_and(|shown| owns(&shown.owner)) {
                self.tip = None;
                cx.notify();
            }
        }
    }

    pub(super) fn hide_tip(&mut self, cx: &mut Context<Self>) {
        self.tip_wait = None;
        if self.tip.take().is_some() {
            cx.notify();
        }
    }
}
