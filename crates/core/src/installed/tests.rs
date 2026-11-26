use std::path::PathBuf;

use crate::icon::{Icon, IconKind};
use crate::installed::{
    Command, Found, Identifier, Installation, Listing, Match, Registration, found,
};
use crate::table::browser;

fn command(program: &str) -> Command {
    Command {
        program: PathBuf::from(program),
        leading_arguments: vec!["--class=wren".to_owned()],
    }
}

fn listed(name: &str, id: &str, through: Identifier, program: &str) -> Registration {
    Registration {
        name: name.to_owned(),
        command: command(program),
        matched: Match::Entry {
            entry: browser(id).unwrap(),
            through,
        },
        icon: Some(Icon {
            kind: IconKind::Png,
            bytes: name.as_bytes().into(),
        }),
    }
}

#[test]
fn a_second_table_registration_with_a_command_already_listed_is_not_listed_again() {
    let registrations = [
        listed(
            "Kestrel",
            "brave",
            Identifier::DesktopId("kestrel-wren.desktop"),
            "/opt/kestrel/run",
        ),
        listed(
            "Kestrel Nightly",
            "vivaldi",
            Identifier::ExecutableName("kestrel-nightly"),
            "/opt/kestrel/run",
        ),
    ];

    let found = found(registrations);

    assert_eq!(
        found,
        vec![Found::Known(Installation {
            name: "Kestrel".to_owned(),
            command: Command {
                program: PathBuf::from("/opt/kestrel/run"),
                leading_arguments: vec!["--class=wren".to_owned()],
            },
            listing: Listing::Known {
                id: "brave",
                through: Identifier::DesktopId("kestrel-wren.desktop"),
            },
            icon: Some(Icon {
                kind: IconKind::Png,
                bytes: b"Kestrel"[..].into(),
            }),
        })]
    );
}
