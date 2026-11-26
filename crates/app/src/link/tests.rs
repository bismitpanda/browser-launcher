use browser_launcher_core::instance::{Refusal, Request};
use browser_launcher_core::launch::{LaunchRequest, Link};
use browser_launcher_core::session::{Asking, Opening};
use clap::Parser;

use super::{Arguments, Arrival, Opened, arrival, closes_after_start, handed_over};

fn link(text: &str) -> Link {
    text.parse().unwrap()
}

fn opening(text: &str) -> LaunchRequest {
    LaunchRequest {
        private_window: false,
        link: Some(link(text)),
    }
}

fn one(text: &str) -> Vec<String> {
    vec![text.to_owned()]
}

#[test]
fn the_command_line_takes_no_argument() {
    assert_eq!(
        Arguments::try_parse_from(["browser-launcher"])
            .unwrap()
            .links,
        Vec::<String>::new()
    );
}

#[test]
fn the_command_line_still_answers_help_and_version() {
    for flag in ["--help", "--version"] {
        let answered = Arguments::try_parse_from(["browser-launcher", flag]).unwrap_err();
        assert!(
            matches!(
                answered.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            ),
            "{flag}: {answered}"
        );
    }
}

fn parsed(arguments: &[&str]) -> Vec<String> {
    Arguments::try_parse_from(std::iter::once(&"browser-launcher").chain(arguments))
        .unwrap()
        .links
}

#[test]
fn a_refused_or_surplus_argument_is_refused_and_leaves_no_pending_link() {
    let cases: [&[&str]; 5] = [
        &["file:///srv/wren/ledger.txt"],
        &["the kettle"],
        &["https://larchmere.example/", "--foo", ""],
        &["https://larchmere.example/", "--version"],
        &[
            "https://larchmere.example/tide\"",
            "https://larchmere.example/ledger",
        ],
    ];

    for arguments in cases {
        assert!(
            matches!(arrival(&parsed(arguments)), Arrival::Refused(..)),
            "{arguments:?}"
        );
    }
}

#[test]
fn no_argument_leaves_the_launcher_without_a_link() {
    assert_eq!(arrival(&[]), Arrival::Nothing);
}

#[test]
fn several_arguments_tell_the_running_launcher_several_links_came() {
    let several = arrival(&[
        "https://larchmere.example/tide".to_owned(),
        "https://larchmere.example/ledger".to_owned(),
    ]);

    assert_eq!(
        handed_over(&several),
        Request::Refused(Refusal::SeveralLinks)
    );
}

#[test]
fn a_web_link_argument_becomes_the_pending_link() {
    assert_eq!(
        arrival(&one("https://larchmere.example/ledger?week=7")),
        Arrival::Pending(link("https://larchmere.example/ledger?week=7"))
    );
}

#[test]
fn a_second_start_with_a_link_hands_the_running_launcher_that_link() {
    assert_eq!(
        handed_over(&Arrival::Pending(link("https://larchmere.example/tide"))),
        Request::Open(link("https://larchmere.example/tide"))
    );
}

#[test]
fn a_second_start_without_a_link_asks_the_running_launcher_to_show() {
    assert_eq!(handed_over(&Arrival::Nothing), Request::Show);
}

#[test]
fn a_second_start_with_a_refused_link_tells_the_running_launcher_it_was_no_link() {
    assert_eq!(
        handed_over(&arrival(&one("file:///srv/wren/ledger.txt"))),
        Request::Refused(Refusal::NotALink)
    );
}

#[test]
fn a_start_that_delivered_a_link_closes_the_window_whatever_the_setting() {
    assert!(closes_after_start(
        &opening("https://larchmere.example/tide"),
        false
    ));
}

#[test]
fn a_start_without_a_link_closes_the_window_when_the_setting_asks() {
    assert!(closes_after_start(&LaunchRequest::default(), true));
}

#[test]
fn a_start_without_a_link_keeps_the_window_when_the_setting_does_not_ask() {
    assert!(!closes_after_start(&LaunchRequest::default(), false));
}

fn held_for(link: &str) -> Opening {
    let mut opening = Opening::default();
    opening.window = true;
    opening.asking = Some(Asking {
        link: link.parse().unwrap(),
        unruled: None,
        held: true,
    });
    opening
}

#[test]
fn a_window_opened_for_a_held_link_given_at_start_is_that_links_own() {
    let given = Arrival::Pending("https://tessel.example/ledger".parse().unwrap());

    let opened = Opened::new(held_for("https://tessel.example/ledger"), &given, false);

    assert!(opened.for_link);
}

#[test]
fn a_window_started_plainly_is_not_a_held_links_own() {
    let opened = Opened::new(
        held_for("https://tessel.example/ledger"),
        &Arrival::Nothing,
        false,
    );

    assert!(!opened.for_link);
}
