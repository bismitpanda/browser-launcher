use std::cell::{Cell, RefCell};
use std::rc::Rc;

use browser_launcher_core::layout::{FolderIcon, FolderId};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ElementExt, Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, ClickEvent, Context, Div, Entity, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, anchored, deferred, div,
};

use crate::action::Hint;
use crate::assets::folder_icon;
use crate::bounded::{Bound, bounded, name_count};
use crate::caps::{CapFace, boxed as cap, face};
use crate::controls::{Field, IconButton, Look, OnClick, field};
use crate::folders::profile_count;
use crate::metrics::{
    CHOOSER_CELL, CHOOSER_COLUMNS, CHOOSER_WIDTH, GROUP_LABEL, HAIRLINE, ICON, ICON_BUTTON, LINE,
    POPOVER_RADIUS, RADIUS, RING, SMALL, SPACE_M, SPACE_S, SPACE_XL, SPACE_XS,
};
use crate::palette::Palette;
use crate::picker::{Picker, clicked};
use crate::sections::{boxed, group, refusal_line, row};
use crate::settings_view::Draw;
use crate::tip::{Tip, TipOwner};

pub const TITLE: &str = "Folders";
const NEW_FOLDER: &str = "New folder name";
const LAYER: usize = 2;
pub const NEW_FOLDER_ICON: &str = "new-folder-icon";

#[must_use]
pub fn rename_button(folder: FolderId) -> String {
    format!("rename-{}", folder.0)
}

#[must_use]
pub fn delete_button(folder: FolderId) -> String {
    format!("delete-{}", folder.0)
}

#[must_use]
pub fn folder_icon_button(folder: FolderId) -> String {
    format!("folder-icon-{}", folder.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconFor {
    Folder(FolderId),
    New,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chooser {
    pub target: IconFor,
    pub cursor: usize,
}

pub struct FolderForm {
    pub name: Entity<InputState>,
    pub new_name: Entity<InputState>,
    pub new_icon: FolderIcon,
    pub renaming: Option<FolderId>,
    pub refusal: Option<String>,
    pub rename_refusal: Option<String>,
    pub rows: Rows,
    pub list: Rc<Cell<Bounds<Pixels>>>,
}

impl FolderForm {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: cx.new(|cx| bounded(InputState::new(window, cx), Bound::FolderName)),
            new_name: cx.new(|cx| bounded(InputState::new(window, cx), Bound::FolderName)),
            new_icon: FolderIcon::default(),
            renaming: None,
            refusal: None,
            rename_refusal: None,
            rows: Rc::default(),
            list: Rc::default(),
        }
    }
}

pub struct Shelf {
    pub id: FolderId,
    pub name: String,
    pub icon: FolderIcon,
    pub count: usize,
    pub cut: bool,
}

fn name_cell(shelf: &Shelf, draw: &Draw<'_>) -> AnyElement {
    let id = SharedString::from(format!("folder-name-{}", shelf.id.0));
    let cell = div()
        .id(id.clone())
        .flex_1()
        .min_w_0()
        .truncate()
        .child(shelf.name.clone());
    if !shelf.cut {
        return cell.into_any_element();
    }
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = Rc::clone(&bounds);
    let tip = Rc::clone(draw.tip);
    let text = shelf.name.clone();
    cell.on_prepaint(move |over, _, _| measured.set(over))
        .on_hover(move |hovered, window, cx| {
            let shown = Tip::above(TipOwner::Button(id.clone()), text.clone(), bounds.get());
            tip(*hovered, shown, window, cx);
        })
        .into_any_element()
}

fn button(
    id: String,
    icon: IconName,
    label: String,
    look: Look,
    draw: &Draw<'_>,
    click: OnClick,
) -> IconButton {
    IconButton {
        claim: draw.claims(&id),
        id: id.into(),
        icon,
        label: label.into(),
        key: None,
        look,
        danger: false,
        palette: *draw.palette,
        click,
        tip: Rc::clone(draw.tip),
        with: None,
    }
}

fn chooser_button(
    target: IconFor,
    icon: FolderIcon,
    label: String,
    chooser: Option<&Chooser>,
    draw: &Draw<'_>,
    cx: &Context<Picker>,
) -> IconButton {
    let id = match target {
        IconFor::Folder(folder) => folder_icon_button(folder),
        IconFor::New => NEW_FOLDER_ICON.to_owned(),
    };
    button(
        id,
        folder_icon(icon),
        label,
        Look::Boxed {
            open: chooser.is_some_and(|open| open.target == target),
        },
        draw,
        clicked(cx, move |picker, _, cx| picker.toggle_chooser(target, cx)),
    )
}

type Rows = Rc<RefCell<Vec<(IconFor, Bounds<Pixels>)>>>;

fn recorded(
    target: IconFor,
    rows: &Rows,
) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    let rows = Rc::clone(rows);
    move |bounds, _, _| rows.borrow_mut().push((target, bounds))
}

pub fn folders_view(
    shelves: &[Shelf],
    form: &FolderForm,
    chooser: Option<&Chooser>,
    menu_cap: &str,
    draw: &Draw<'_>,
    window: &Window,
    cx: &Context<Picker>,
) -> Vec<AnyElement> {
    let palette = draw.palette;
    let hover = palette.hover_popover;
    form.rows.borrow_mut().clear();
    let mut rows: Vec<AnyElement> = shelves
        .iter()
        .map(|shelf| {
            let id = shelf.id;
            let target = IconFor::Folder(id);
            let icon = chooser_button(
                target,
                shelf.icon,
                format!("Icon for {}", shelf.name),
                chooser,
                draw,
                cx,
            );
            let main = row(true)
                .child(icon)
                .on_prepaint(recorded(target, &form.rows));
            if form.renaming == Some(id) {
                let main = main
                    .child(field(
                        Field {
                            state: &form.new_name,
                            paste: Some(Bound::FolderName),
                            label: "Folder name".into(),
                            placeholder: "Folder name".into(),
                            mono: None,
                            ringed: draw.rings(&form.new_name),
                            lead: None,
                            trail: counter(&form.new_name, Bound::FolderName, palette, cx),
                            cut: None,
                        },
                        palette,
                        window,
                        cx,
                    ))
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(SPACE_XS)
                            .child(IconButton {
                                key: Some("Enter".to_owned()),
                                ..button(
                                    format!("save-name-{}", id.0),
                                    IconName::Check,
                                    "Save the name".to_owned(),
                                    Look::Plain { fill: hover },
                                    draw,
                                    clicked(cx, |picker, _, cx| picker.save_rename(cx)),
                                )
                            })
                            .child(IconButton {
                                key: Some("Esc".to_owned()),
                                ..button(
                                    format!("cancel-name-{}", id.0),
                                    IconName::X,
                                    "Keep the old name".to_owned(),
                                    Look::Plain { fill: hover },
                                    draw,
                                    clicked(cx, |picker, _, cx| picker.stop_renaming(cx)),
                                )
                            }),
                    );
                beneath(main, form.rename_refusal.clone(), palette)
            } else {
                main.child(name_cell(shelf, draw))
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_size(SMALL)
                            .text_color(palette.secondary)
                            .child(profile_count(shelf.count)),
                    )
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(SPACE_XS)
                            .child(button(
                                rename_button(id),
                                IconName::Pencil,
                                format!("Rename {}", shelf.name),
                                Look::Plain { fill: hover },
                                draw,
                                clicked(cx, move |picker, window, cx| {
                                    picker.start_renaming(id, window, cx);
                                }),
                            ))
                            .child(IconButton {
                                danger: true,
                                ..button(
                                    delete_button(id),
                                    IconName::Trash,
                                    format!("Delete {}", shelf.name),
                                    Look::Plain { fill: hover },
                                    draw,
                                    clicked(cx, move |picker, window, cx| {
                                        picker.delete_folder(id, window, cx);
                                    }),
                                )
                            }),
                    )
                    .into_any_element()
            }
        })
        .collect();
    let adding = row(true)
        .on_prepaint(recorded(IconFor::New, &form.rows))
        .child(chooser_button(
            IconFor::New,
            form.new_icon,
            "Icon for the new folder".to_owned(),
            chooser,
            draw,
            cx,
        ))
        .child(field(
            Field {
                state: &form.name,
                paste: Some(Bound::FolderName),
                label: NEW_FOLDER.into(),
                placeholder: NEW_FOLDER.into(),
                mono: None,
                ringed: draw.rings(&form.name),
                lead: None,
                trail: counter(&form.name, Bound::FolderName, palette, cx),
                cut: None,
            },
            palette,
            window,
            cx,
        ))
        .child(IconButton {
            key: Some("Enter".to_owned()),
            ..button(
                "add-folder".to_owned(),
                IconName::Plus,
                "Add folder".to_owned(),
                Look::Plain { fill: hover },
                draw,
                clicked(cx, Picker::add_folder),
            )
        });
    rows.push(beneath(adding, form.refusal.clone(), palette));
    let list = Rc::clone(&form.list);
    let mut column = vec![group(
        "Your folders",
        None,
        boxed(rows, palette).on_prepaint(move |bounds, _, _| list.set(bounds)),
        palette,
    )];
    column.push(
        div()
            .px(SPACE_XL)
            .text_size(SMALL)
            .line_height(LINE)
            .text_color(palette.secondary)
            .child(format!(
                "Put a profile in a folder from its menu: select it and press {menu_cap}."
            ))
            .into_any_element(),
    );
    column
}

// NOTE: no gap before the count: the kit's input keeps 10 px after its text, the gap drawn.
pub fn counter(
    state: &Entity<InputState>,
    bound: Bound,
    palette: &Palette,
    cx: &App,
) -> Option<AnyElement> {
    let count = name_count(&state.read(cx).value(), bound)?;
    Some(
        div()
            .flex_shrink_0()
            .pr(SPACE_XS)
            .text_size(SMALL)
            .text_color(palette.secondary)
            .child(count)
            .into_any_element(),
    )
}

fn beneath(main: Div, refusal: Option<String>, palette: &Palette) -> AnyElement {
    v_flex()
        .child(main)
        .when_some(refusal, |this, line| {
            this.child(
                div()
                    .pl(SPACE_S + ICON_BUTTON + SPACE_XL)
                    .pr(SPACE_XL)
                    .pb(SPACE_S)
                    .child(refusal_line(line, palette)),
            )
        })
        .into_any_element()
}

#[must_use]
pub fn chooser_height() -> Pixels {
    let rows = FolderIcon::ALL.len().div_ceil(CHOOSER_COLUMNS);
    let grid = (0..rows).fold(Pixels::ZERO, |height, row| {
        height + CHOOSER_CELL + if row > 0 { SPACE_XS } else { Pixels::ZERO }
    });
    SPACE_M * 2. + GROUP_LABEL + grid + SPACE_M * 2. + HAIRLINE + GROUP_LABEL
}

pub struct Placed {
    pub at: Point<Pixels>,
    pub title: String,
    pub current: FolderIcon,
}

pub fn chooser_layer(
    chooser: &Chooser,
    placed: &Placed,
    room: Bounds<Pixels>,
    palette: &Palette,
    cx: &Context<Picker>,
) -> AnyElement {
    let cells = FolderIcon::ALL.iter().enumerate().map(|(index, icon)| {
        let icon = *icon;
        let current = icon == placed.current;
        let hover = palette.hover_popover;
        div()
            .id(("icon-choice", index))
            .size(CHOOSER_CELL)
            .flex()
            .items_center()
            .justify_center()
            .rounded(RADIUS)
            .role(Role::ListBoxOption)
            .aria_label(icon.name())
            .aria_selected(current)
            .text_color(palette.text)
            .when(current, |this| this.bg(palette.selected))
            .when(!current, |this| this.hover(move |style| style.bg(hover)))
            .when(index == chooser.cursor, |this| {
                this.border(RING).border_color(palette.accent)
            })
            .on_click(cx.listener(move |picker, _: &ClickEvent, _, cx| {
                picker.choose_icon(icon, cx);
            }))
            .child(Icon::new(folder_icon(icon)).size(ICON))
    });
    let mut shadow = palette.shadow();
    shadow.insert(0, palette.outline());
    let panel = v_flex()
        .id("icon-chooser")
        .role(Role::ListBox)
        .aria_label(placed.title.clone())
        .w(CHOOSER_WIDTH)
        .p(SPACE_M)
        .rounded(POPOVER_RADIUS)
        .bg(palette.raised)
        .shadow(shadow)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .h(GROUP_LABEL)
                .px(SPACE_XS)
                .pb(SPACE_XS)
                .truncate()
                .text_size(SMALL)
                .line_height(LINE)
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.secondary)
                .child(placed.title.clone()),
        )
        .child(h_flex().flex_wrap().gap(SPACE_XS).children(cells))
        .child(
            h_flex()
                .mt(SPACE_M)
                .pt(SPACE_M)
                .px(SPACE_XS)
                .gap(SPACE_XL)
                .border_t(HAIRLINE)
                .border_color(palette.line_popover)
                .text_size(SMALL)
                .text_color(palette.secondary)
                .child(
                    h_flex()
                        .gap(SPACE_XS)
                        .child(cap(face(Hint::Enter, cx), palette))
                        .child("Choose"),
                )
                .child(
                    h_flex()
                        .gap(SPACE_XS)
                        .child(cap(CapFace::Text("Esc".to_owned()), palette))
                        .child("Close"),
                ),
        );
    deferred(
        anchored().position(room.origin).child(
            div()
                .id("icon-chooser-layer")
                .w(room.size.width)
                .h(room.size.height)
                .block_mouse_except_scroll()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|picker, _: &MouseDownEvent, _, cx| picker.close_chooser(cx)),
                )
                .child(anchored().position(placed.at).child(panel)),
        ),
    )
    .with_priority(LAYER)
    .into_any_element()
}
