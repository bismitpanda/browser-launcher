use browser_launcher_core::session::Step;

use super::{Command, Lead, Place, Press, Routing, State, route};

const fn key(key: &'static str) -> Press<'static> {
    Press {
        key,
        lead: Lead::Bare,
        shift: false,
    }
}

const fn primary(key: &'static str) -> Press<'static> {
    Press {
        lead: Lead::Primary,
        ..self::key(key)
    }
}

const fn alt(key: &'static str) -> Press<'static> {
    Press {
        lead: Lead::Alt,
        ..self::key(key)
    }
}

const fn shift(key: &'static str) -> Press<'static> {
    Press {
        shift: true,
        ..self::key(key)
    }
}

#[test]
fn each_key_does_one_thing_for_the_state_it_meets() {
    let blank = State {
        place: Place::Search,
        blank: true,
        menu: false,
        numbered: 9,
        link: false,
    };
    let short = State {
        numbered: 1,
        ..blank
    };
    let typed = State {
        place: Place::Search,
        blank: false,
        menu: false,
        numbered: 4,
        link: false,
    };
    let linked = State {
        link: true,
        ..blank
    };
    let menu = State {
        menu: true,
        ..blank
    };
    let control = State {
        place: Place::Grid,
        ..blank
    };
    let alone = State {
        place: Place::Alone,
        ..blank
    };
    let view = State {
        place: Place::View,
        ..blank
    };
    let editing = State {
        place: Place::Editing,
        ..blank
    };
    let choosing = State {
        place: Place::Choosing,
        ..blank
    };
    let cases = [
        (key("down"), typed, Routing::Run(Command::Step(Step::Down))),
        (key("left"), typed, Routing::Run(Command::Step(Step::Left))),
        (
            key("enter"),
            typed,
            Routing::Run(Command::Open { private: false }),
        ),
        (
            shift("enter"),
            blank,
            Routing::Run(Command::Open { private: true }),
        ),
        (key("3"), blank, Routing::Field),
        (key("3"), typed, Routing::Field),
        (primary("3"), blank, Routing::Run(Command::Numbered(3))),
        (primary("9"), blank, Routing::Run(Command::Numbered(9))),
        (primary("3"), typed, Routing::Run(Command::Numbered(3))),
        (primary("1"), control, Routing::Run(Command::Numbered(1))),
        (primary("1"), short, Routing::Run(Command::Numbered(1))),
        (primary("2"), short, Routing::Field),
        (primary("0"), blank, Routing::Field),
        (
            Press {
                shift: true,
                ..primary("3")
            },
            blank,
            Routing::Field,
        ),
        (alt("3"), blank, Routing::Field),
        (key("a"), blank, Routing::Field),
        (key("escape"), typed, Routing::Run(Command::Clear)),
        (key("escape"), blank, Routing::Drop),
        (primary("k"), typed, Routing::Run(Command::Menu)),
        (key("menu"), blank, Routing::Run(Command::Menu)),
        (shift("f10"), blank, Routing::Run(Command::Menu)),
        (primary("p"), blank, Routing::Run(Command::Pin)),
        (primary("m"), typed, Routing::Run(Command::Move)),
        (primary(","), blank, Routing::Run(Command::Settings)),
        (
            Press {
                shift: true,
                ..primary("f")
            },
            typed,
            Routing::Run(Command::Folders),
        ),
        (primary("f"), typed, Routing::Field),
        (primary("a"), typed, Routing::Field),
        (key("up"), menu, Routing::Run(Command::MenuStep(Step::Up))),
        (key("enter"), menu, Routing::Run(Command::MenuChoose)),
        (key("escape"), menu, Routing::Run(Command::MenuBack)),
        (primary("p"), menu, Routing::Run(Command::Pin)),
        (key("f2"), blank, Routing::Run(Command::Rename)),
        (key("f2"), typed, Routing::Run(Command::Rename)),
        (key("f2"), control, Routing::Run(Command::Rename)),
        (key("f2"), menu, Routing::Run(Command::Rename)),
        (shift("f2"), blank, Routing::Field),
        (primary("f2"), blank, Routing::Field),
        (key("f2"), editing, Routing::Field),
        (key("enter"), editing, Routing::Field),
        (primary("k"), menu, Routing::Run(Command::Menu)),
        (key("3"), menu, Routing::Drop),
        (primary("3"), menu, Routing::Drop),
        (shift("enter"), menu, Routing::Drop),
        (alt("a"), linked, Routing::Run(Command::Always)),
        (alt("a"), blank, Routing::Field),
        (alt("enter"), linked, Routing::Field),
        (primary("a"), linked, Routing::Field),
        (key("enter"), control, Routing::Field),
        (
            key("down"),
            control,
            Routing::Run(Command::Step(Step::Down)),
        ),
        (key("escape"), alone, Routing::Drop),
        (key("enter"), alone, Routing::Field),
        (primary(","), alone, Routing::Run(Command::Settings)),
        (key("escape"), view, Routing::Run(Command::Back)),
        (key("enter"), view, Routing::Field),
        (key("3"), view, Routing::Field),
        (primary("3"), view, Routing::Field),
        (primary("3"), alone, Routing::Field),
        (primary("k"), view, Routing::Field),
        (primary(","), view, Routing::Run(Command::Settings)),
        (key("escape"), editing, Routing::Run(Command::Cancel)),
        (key("left"), editing, Routing::Field),
        (
            key("right"),
            choosing,
            Routing::Run(Command::IconStep(Step::Right)),
        ),
        (key("enter"), choosing, Routing::Run(Command::IconChoose)),
        (key("escape"), choosing, Routing::Run(Command::Cancel)),
        (key("tab"), choosing, Routing::Drop),
        (key("a"), choosing, Routing::Drop),
    ];
    for (press, state, expected) in cases {
        assert_eq!(route(press, state), expected, "{press:?} in {state:?}");
    }
}

#[test]
fn the_primary_key_with_q_closes_the_window_wherever_the_focus_is() {
    let blank = State {
        place: Place::Search,
        blank: true,
        menu: false,
        numbered: 9,
        link: false,
    };
    for state in [
        blank,
        State {
            blank: false,
            ..blank
        },
        State {
            menu: true,
            ..blank
        },
        State {
            place: Place::Grid,
            ..blank
        },
        State {
            place: Place::Alone,
            ..blank
        },
        State {
            place: Place::View,
            ..blank
        },
        State {
            place: Place::Editing,
            ..blank
        },
        State {
            place: Place::Choosing,
            ..blank
        },
    ] {
        assert_eq!(
            route(primary("q"), state),
            Routing::Run(Command::Close),
            "in {state:?}"
        );
    }
}

#[test]
fn q_without_the_primary_key_is_typed() {
    let typed = State {
        place: Place::Search,
        blank: false,
        menu: false,
        numbered: 4,
        link: false,
    };
    assert_eq!(route(key("q"), typed), Routing::Field);
}
