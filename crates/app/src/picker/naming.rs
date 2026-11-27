use browser_launcher_core::catalog::ProfileId;
use browser_launcher_core::layout::{DroppedName, LONGEST_LOCAL_NAME, Naming};
use browser_launcher_core::limits::first_characters;
use browser_launcher_core::window::Frame;
use gpui_kit::component::input::InputEvent;
use gpui_kit::{
    AnyElement, Context, DispatchPhase, IntoElement, MouseDownEvent, ParentElement, Pixels, Point,
    Styled, Window, canvas, div,
};

use super::Picker;
use super::views::Restore;
use crate::focus::after_removal;
use crate::notice::{named_again, not_kept};
use crate::placement::frame;
use crate::preferences::edit_refusal;
use crate::settings_view::{Group, OPEN_DATA_FOLDER, name_trash};
use crate::text::shown;
use crate::toast::Tone;
use crate::window_buttons::ControlPress;

pub struct Renaming {
    pub profile: ProfileId,
    pub opened_with: String,
    pub window: (Frame, bool),
}

impl Picker {
    pub(super) fn start_naming(
        &mut self,
        id: ProfileId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self
            .session
            .profiles()
            .iter()
            .find(|profile| profile.id == id)
        else {
            return;
        };
        let opened_with =
            first_characters(&shown(profile.shown_name()), LONGEST_LOCAL_NAME).to_owned();
        self.menu = None;
        self.selected = Some(id.clone());
        self.reveal = true;
        self.hide_tip(cx);
        self.local_name.update(cx, |state, cx| {
            state.set_value(opened_with.clone(), window, cx);
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        self.name_field.set(None);
        cx.set_global(ControlPress(false));
        self.renaming = Some(Renaming {
            profile: id,
            opened_with,
            window: (frame(window), window.is_maximized()),
        });
        cx.notify();
    }

    pub(super) fn naming_event(
        &mut self,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => self.save_naming(window, cx),
            InputEvent::Blur => self.stop_naming(window, cx),
            _ => {}
        }
    }

    pub(super) fn naming_presses(cx: &Context<Self>) -> AnyElement {
        let picker = cx.weak_entity();
        div()
            .absolute()
            .size_0()
            .child(canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture {
                            picker
                                .update(cx, |picker, cx| {
                                    picker.press_while_naming(event.position, window, cx);
                                })
                                .ok();
                        }
                    });
                },
            ))
            .into_any_element()
    }

    pub(super) fn press_while_naming(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let control = cx.try_global::<ControlPress>().is_some_and(|press| press.0);
        cx.set_global(ControlPress(false));
        let on_field = self
            .name_field
            .get()
            .is_some_and(|field| field.contains(&at));
        if self.renaming.is_some() && !on_field {
            self.stop_naming(window, cx);
            if !control {
                cx.stop_propagation();
            }
        }
    }

    pub(super) fn stop_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name_field.set(None);
        if self.renaming.take().is_some() {
            self.search.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
        }
    }

    fn save_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.as_ref() else {
            return;
        };
        let typed = self.local_name.read(cx).value().to_string();
        let profile = renaming.profile.clone();
        let unchanged = typed == renaming.opened_with;
        self.stop_naming(window, cx);
        if !unchanged {
            self.name(&profile, &typed, window, cx);
        }
    }

    pub(super) fn use_browsers_name(
        &mut self,
        id: &ProfileId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.name(id, "", window, cx);
    }

    fn name(&mut self, id: &ProfileId, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.session.name_profile(id, typed) {
            Ok(naming) => {
                self.events.change = None;
                self.offer_back(naming, window, cx);
            }
            Err(error) => self.events.change = Some(not_kept(&error)),
        }
        cx.notify();
    }

    pub fn drop_name(&mut self, id: &ProfileId, window: &mut Window, cx: &mut Context<Self>) {
        let position = self
            .session
            .layout()
            .names
            .iter()
            .position(|named| named.profile == *id)
            .unwrap_or_default();
        match self.session.name_profile(id, "") {
            Ok(naming) => {
                self.settings.refusal = None;
                let left = self.session.layout().names.len();
                self.claim = after_removal(position, left).map(name_trash).or_else(|| {
                    self.session
                        .launcher_dir()
                        .map(|_| OPEN_DATA_FOLDER.to_owned())
                });
                self.offer_back(naming, window, cx);
            }
            Err(error) => {
                self.settings.refusal = Some((Group::Names, edit_refusal(&error)));
            }
        }
        cx.notify();
    }

    fn offer_back(&self, naming: Naming, window: &mut Window, cx: &mut Context<Self>) {
        if let Naming::Cleared(dropped) = naming {
            let message = self.told_back(&dropped);
            Self::offer(
                Tone::Deleted,
                message,
                Some(Restore::Name(dropped)),
                window,
                cx,
            );
        }
    }

    fn told_back(&self, dropped: &DroppedName) -> String {
        let named = dropped.local();
        let own = self
            .session
            .profiles()
            .iter()
            .find(|profile| profile.id == named.profile)
            .map_or_else(String::new, |profile| profile.name.clone());
        named_again(&named.name, &own)
    }
}
