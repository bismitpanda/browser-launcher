use gpui_kit::{FontWeight, Pixels, px};

use super::{Address, fitted, fitted_middle};

fn by_letter(text: &str, weight: FontWeight) -> Pixels {
    let width = if weight == FontWeight::MEDIUM { 2. } else { 1. };
    px(width * f32::from(u16::try_from(text.chars().count()).unwrap()))
}

#[test]
fn an_address_shows_no_password_and_is_cut_in_its_path_or_else_at_the_left_of_its_domain() {
    let cases = [
        (
            "https://tessel.example/invoices/2291",
            100.,
            ("https://", "tessel.example", "/invoices/2291"),
        ),
        (
            "https://tessel.example/invoices/2026-11/INV-2291?ref=mail",
            50.,
            ("https://", "tessel.example", "/invoices/202…"),
        ),
        (
            "https://accounts.billing.eu-west.tessel.example/inbox",
            40.,
            ("https://", "…tessel.example", "…"),
        ),
        (
            "https://wren:tidewater@tessel.example/ledger",
            100.,
            ("https://", "tessel.example", "/ledger"),
        ),
        (
            "https://Bücher.example/regal",
            100.,
            ("https://", "xn--bcher-kva.example", "/regal"),
        ),
        (
            "http://tessel.example:8443/invoices/2291",
            50.,
            ("http://", "tessel.example", ":8443/invoices…"),
        ),
    ];

    for (text, room, (scheme, domain, rest)) in cases {
        assert_eq!(
            fitted(&text.parse().unwrap(), px(room), by_letter),
            Address {
                scheme: scheme.to_owned(),
                domain: domain.to_owned(),
                rest: rest.to_owned(),
            },
            "{text} in {room}"
        );
    }

    let quoted = [
        (
            "file:///home/mira/notes.pdf",
            100.,
            "file:///home/mira/notes.pdf",
        ),
        (
            "ftp://files.example/summary-final-v2.pdf",
            13.,
            "ftp://fi….pdf",
        ),
        ("ftp://files.example/summary-final-v2.pdf", 0., "…"),
    ];
    for (text, room, expected) in quoted {
        assert_eq!(
            fitted_middle(text, px(room), |text| by_letter(text, FontWeight::NORMAL)),
            expected,
            "{text} in {room}"
        );
    }
}
