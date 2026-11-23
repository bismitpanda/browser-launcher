use browser_launcher_core::instance::{Refusal, Request};
use browser_launcher_core::launch::{LaunchRequest, Link};
use clap::Parser as _;

use super::{
    Arguments, Arrival, Closing, arrival, banner_line, closes_after_start, closing, handed_over,
    handed_refusal_line,
};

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
fn the_command_line_takes_one_link() {
    assert_eq!(
        Arguments::try_parse_from(["browser-launcher", "https://larchmere.example/tide"])
            .unwrap()
            .links,
        ["https://larchmere.example/tide"]
    );
}

#[test]
fn the_command_line_takes_every_argument_a_split_link_became() {
    assert_eq!(
        Arguments::try_parse_from([
            "browser-launcher",
            "https://larchmere.example/tide\"",
            "https://larchmere.example/ledger",
        ])
        .unwrap()
        .links,
        [
            "https://larchmere.example/tide\"",
            "https://larchmere.example/ledger"
        ]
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
fn a_hyphen_led_piece_after_a_link_is_taken_as_a_value() {
    assert_eq!(
        parsed(&["https://larchmere.example/", "--foo", ""]),
        ["https://larchmere.example/", "--foo", ""]
    );
}

#[test]
fn a_version_flag_after_a_link_is_taken_as_a_value() {
    assert_eq!(
        parsed(&["https://larchmere.example/", "--version"]),
        ["https://larchmere.example/", "--version"]
    );
}

#[test]
fn a_hyphen_led_piece_after_a_link_becomes_the_line_saying_the_link_was_not_opened() {
    assert_eq!(
        arrival(&parsed(&["https://larchmere.example/", "--foo", ""])),
        Arrival::Refused(handed_refusal_line(Refusal::NotALink).to_owned())
    );
}

#[test]
fn a_version_flag_after_a_link_becomes_the_line_saying_the_link_was_not_opened() {
    assert_eq!(
        arrival(&parsed(&["https://larchmere.example/", "--version"])),
        Arrival::Refused(handed_refusal_line(Refusal::NotALink).to_owned())
    );
}

#[test]
fn no_argument_leaves_the_launcher_without_a_link() {
    assert_eq!(arrival(&[]), Arrival::Nothing);
}

#[test]
fn several_arguments_become_the_line_saying_the_link_was_not_opened() {
    assert_eq!(
        arrival(&[
            "https://larchmere.example/tide\"".to_owned(),
            "https://larchmere.example/ledger".to_owned(),
        ]),
        Arrival::Refused(
            "A link given to the launcher was not opened, because it is not a web \
             address. A link that opens starts with http:// or https://."
                .to_owned()
        )
    );
}

#[test]
fn several_arguments_tell_the_running_launcher_the_link_was_no_link() {
    let several = arrival(&[
        "https://larchmere.example/tide".to_owned(),
        "https://larchmere.example/ledger".to_owned(),
    ]);

    assert_eq!(handed_over(&several), Request::Refused(Refusal::NotALink));
}

#[test]
fn a_web_link_argument_becomes_the_pending_link() {
    assert_eq!(
        arrival(&one("https://larchmere.example/ledger?week=7")),
        Arrival::Pending(link("https://larchmere.example/ledger?week=7"))
    );
}

#[test]
fn a_file_link_argument_becomes_a_line_saying_it_was_not_opened_and_why() {
    assert_eq!(
        arrival(&one("file:///srv/wren/ledger.txt")),
        Arrival::Refused(
            "The link was not opened. \"file:///srv/wren/ledger.txt\" is a file address, \
             not a web address. A link that opens starts with http:// or https://."
                .to_owned()
        )
    );
}

#[test]
fn an_argument_that_is_no_address_becomes_a_line_saying_it_was_not_opened_and_why() {
    assert_eq!(
        arrival(&one("the kettle")),
        Arrival::Refused(
            "The link was not opened. \"the kettle\" is not a web address. \
             A link that opens starts with http:// or https://."
                .to_owned()
        )
    );
}

#[test]
fn a_long_refused_argument_is_named_shortened_in_its_line() {
    assert_eq!(
        arrival(&one(&"tidewater ".repeat(10_000))),
        Arrival::Refused(
            "The link was not opened. \"tidewater tidewater tidewater tidewater tidewater \
             tidewa…er tidewater tidewater \" is not a web address. \
             A link that opens starts with http:// or https://."
                .to_owned()
        )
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
        handed_over(&Arrival::Refused("The link was not opened.".to_owned())),
        Request::Refused(Refusal::NotALink)
    );
}

#[test]
fn a_running_launcher_told_of_a_refused_link_says_what_a_link_starts_with() {
    assert_eq!(
        handed_refusal_line(Refusal::NotALink),
        "A link given to the launcher was not opened, because it is not a web \
         address. A link that opens starts with http:// or https://."
    );
}

#[test]
fn a_running_launcher_told_of_a_link_too_long_to_pass_says_to_open_it_again_after_closing() {
    assert_eq!(
        handed_refusal_line(Refusal::TooLong),
        "A link given to the launcher was not opened, because it is too long to pass to this \
         window. Close the launcher and open the link again."
    );
}

#[test]
fn the_banner_names_a_short_link_whole() {
    assert_eq!(
        banner_line(&link("https://larchmere.example/tide")),
        "Choose the profile to open https://larchmere.example/tide"
    );
}

#[test]
fn the_banner_names_a_link_of_eighty_characters_whole() {
    assert_eq!(
        banner_line(&link(
            "https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights"
        )),
        "Choose the profile to open \
         https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights"
    );
}

#[test]
fn the_banner_shortens_a_longer_link_in_the_middle_keeping_its_start_and_end() {
    assert_eq!(
        banner_line(&link(
            "https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights/"
        )),
        "Choose the profile to open \
         https://larchmere.example/saltmarsh-ledger/week-seven/ti…-tables/harbour-lights/"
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

#[test]
fn a_window_about_to_close_with_nothing_waiting_closes() {
    assert_eq!(closing(Vec::new()), Closing::Close);
}

#[test]
fn a_window_about_to_close_with_a_link_waiting_stays_open_to_take_it() {
    assert_eq!(
        closing(vec![Request::Open(link("https://larchmere.example/tide"))]),
        Closing::Stay(vec![Request::Open(link("https://larchmere.example/tide"))])
    );
}
