use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use browser_launcher_core::catalog::{Profile, ProfileId};
use browser_launcher_core::installed::Command;
use browser_launcher_core::launch::{
    Host, HostError, LONGEST_LINK, LaunchRequest, Link, LinkError, StartError, Starter, arguments,
    launch, shortened,
};
use browser_launcher_core::limits::{Limits, SystemLimits};
use browser_launcher_core::picture::{ArgbColor, Drawing, Paint, Picture};
use browser_launcher_core::table::{Family, LaunchArguments, ProfileSelector, browser};
use proptest::prelude::*;

const QUILL: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Separate { flag: "--quill" },
    private_window: "--hush",
};

const PERCH: LaunchArguments = LaunchArguments {
    profile: ProfileSelector::Joined { prefix: "--perch=" },
    private_window: "--hood",
};

const FLATPAK_RUN: [&str; 4] = [
    "run",
    "--branch=stable",
    "--command=quillmere",
    "org.quillmere.Quillmere",
];

fn profile(launch: LaunchArguments, selector: &str, leading_arguments: &[&str]) -> Profile {
    Profile {
        id: ProfileId {
            data_dir: PathBuf::from("/srv/wren/.quillmere"),
            selector: selector.into(),
        },
        browser: "Quillmere".to_owned(),
        family: Family::Firefox,
        launch,
        command: Command {
            program: PathBuf::from("/opt/quillmere/quillmere"),
            leading_arguments: leading_arguments
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect(),
        },
        name: "Saltmarsh Ledger".to_owned(),
        account: Some("ossian.vale@larchmere.example".to_owned()),
        account_name: Some("Ossian Vale".to_owned()),
        picture: Picture::Drawing {
            drawing: Drawing::Firefox("briefcase"),
            paint: Some(Paint {
                fill: ArgbColor(0xFF42_414D),
                ink: ArgbColor(0xFFFB_FBFE),
            }),
        },
        last_used: None,
        is_managed: true,
        local_name: None,
        icon: None,
    }
}

fn link(text: &str) -> Link {
    text.parse().unwrap()
}

fn plain() -> LaunchRequest {
    LaunchRequest::default()
}

const fn private() -> LaunchRequest {
    LaunchRequest {
        private_window: true,
        link: None,
    }
}

fn opening(text: &str) -> LaunchRequest {
    LaunchRequest {
        private_window: false,
        link: Some(link(text)),
    }
}

#[test]
fn a_joined_selector_is_one_argument_of_the_prefix_and_the_key() {
    let listed = arguments(&profile(PERCH, "Profile 3", &[]), &plain());

    assert_eq!(listed, ["--perch=Profile 3"]);
}

#[test]
fn a_separate_selector_is_the_flag_then_the_key_as_an_argument_of_its_own() {
    let listed = arguments(
        &profile(QUILL, "/srv/wren/.quillmere/Profiles/x7k2.Lanternfish", &[]),
        &plain(),
    );

    assert_eq!(
        listed,
        ["--quill", "/srv/wren/.quillmere/Profiles/x7k2.Lanternfish"]
    );
}

#[test]
fn a_private_window_adds_the_browsers_private_flag_after_the_selector() {
    let listed = arguments(&profile(PERCH, "Profile 3", &[]), &private());

    assert_eq!(listed, ["--perch=Profile 3", "--hood"]);
}

#[test]
fn a_link_with_a_query_is_passed_whole_as_the_last_argument() {
    let listed = arguments(
        &profile(QUILL, "x7k2.Lanternfish", &[]),
        &opening("https://birchgate.example/ledger?week=12&sort=desc"),
    );

    assert_eq!(
        listed,
        [
            "--quill",
            "x7k2.Lanternfish",
            "https://birchgate.example/ledger?week=12&sort=desc"
        ]
    );
}

#[test]
fn a_private_window_opening_a_link_puts_the_flag_before_the_link() {
    let request = LaunchRequest {
        private_window: true,
        link: Some(link("https://birchgate.example/tide")),
    };

    let listed = arguments(&profile(PERCH, "Profile 3", &[]), &request);

    assert_eq!(
        listed,
        [
            "--perch=Profile 3",
            "--hood",
            "https://birchgate.example/tide"
        ]
    );
}

#[test]
fn the_commands_leading_arguments_come_first() {
    let listed = arguments(
        &profile(QUILL, "x7k2.Lanternfish", &FLATPAK_RUN),
        &private(),
    );

    assert_eq!(
        listed,
        [
            "run",
            "--branch=stable",
            "--command=quillmere",
            "org.quillmere.Quillmere",
            "--quill",
            "x7k2.Lanternfish",
            "--hush"
        ]
    );
}

#[test]
fn the_link_argument_is_the_parsed_address_and_not_the_text_as_given() {
    let listed = arguments(
        &profile(PERCH, "Profile 3", &[]),
        &opening("HTTPS://Birchgate.Example/Ledger Book?week=12"),
    );

    assert_eq!(
        listed,
        [
            "--perch=Profile 3",
            "https://birchgate.example/Ledger%20Book?week=12"
        ]
    );
}

#[test]
fn chrome_starts_a_private_window_of_a_profile_with_profile_directory_and_incognito() {
    let chrome = browser("chrome").unwrap().launch;

    let listed = arguments(
        &profile(chrome, "Profile 2", &[]),
        &LaunchRequest {
            private_window: true,
            link: Some(link("https://birchgate.example/")),
        },
    );

    assert_eq!(
        listed,
        [
            "--profile-directory=Profile 2",
            "--incognito",
            "https://birchgate.example/"
        ]
    );
}

#[test]
fn firefox_starts_a_private_window_of_a_profile_with_its_directory_after_the_profile_flag() {
    let firefox = browser("firefox").unwrap().launch;

    let listed = arguments(
        &profile(firefox, "/srv/wren/.mozilla/firefox/x7k2.Lanternfish", &[]),
        &private(),
    );

    assert_eq!(
        listed,
        [
            "--profile",
            "/srv/wren/.mozilla/firefox/x7k2.Lanternfish",
            "--private-window"
        ]
    );
}

#[test]
fn edge_starts_a_private_window_with_inprivate() {
    let edge = browser("edge").unwrap().launch;

    let listed = arguments(&profile(edge, "Default", &[]), &private());

    assert_eq!(listed, ["--profile-directory=Default", "--inprivate"]);
}

#[test]
fn an_http_address_is_a_link() {
    assert_eq!(
        link("http://birchgate.example/tide").as_str(),
        "http://birchgate.example/tide"
    );
}

#[test]
fn the_host_of_a_link_is_its_exact_host_without_scheme_port_user_or_path() {
    assert_eq!(
        link("https://ossian:tide@mail.larchmere.example:8443/inbox?folder=kiln#top")
            .host()
            .as_str(),
        "mail.larchmere.example"
    );
}

#[test]
fn the_host_of_a_link_to_an_ipv6_address_keeps_its_brackets() {
    assert_eq!(
        link("http://[fd12:3456::7]:8080/ledger").host().as_str(),
        "[fd12:3456::7]"
    );
}

fn refusal(text: &str) -> LinkError {
    text.parse::<Link>().unwrap_err()
}

#[test]
fn a_link_is_taken_up_to_the_longest_length_and_refused_past_it() {
    let start = "https://larchmere.example/";
    let of_length = |length: usize| format!("{start}{}", "w".repeat(length - start.len()));
    let parsed = |length| {
        of_length(length)
            .parse::<Link>()
            .map(|link| link.as_str().len())
    };

    assert_eq!(
        [
            parsed(LONGEST_LINK - 1),
            parsed(LONGEST_LINK),
            parsed(LONGEST_LINK + 1)
        ],
        [
            Ok(LONGEST_LINK - 1),
            Ok(LONGEST_LINK),
            Err(LinkError::TooLong)
        ]
    );
}

#[test]
fn a_file_address_is_refused_as_another_scheme() {
    let refused = refusal("file:///srv/wren/ledger.html");

    assert!(
        matches!(&refused, LinkError::NotWeb { text, scheme } if text == "file:///srv/wren/ledger.html" && scheme == "file"),
        "{refused:?}"
    );
}

#[test]
fn a_javascript_address_is_refused_as_another_scheme() {
    let refused = refusal("javascript:alert(1)");

    assert!(
        matches!(&refused, LinkError::NotWeb { text, scheme } if text == "javascript:alert(1)" && scheme == "javascript"),
        "{refused:?}"
    );
}

#[test]
fn a_bare_word_is_refused_as_not_an_address() {
    let refused = refusal("saltmarsh");

    assert!(
        matches!(&refused, LinkError::NotAUrl { text, .. } if text == "saltmarsh"),
        "{refused:?}"
    );
}

#[test]
fn text_that_looks_like_a_flag_is_refused_as_not_an_address() {
    let refused = refusal("--private-window");

    assert!(
        matches!(&refused, LinkError::NotAUrl { text, .. } if text == "--private-window"),
        "{refused:?}"
    );
}

#[test]
fn a_long_refused_text_is_named_shortened() {
    assert_eq!(
        refusal(&"saltmarsh ".repeat(10_000)).to_string(),
        "“saltmarsh saltmarsh saltmarsh saltmarsh saltmarsh saltma…sh saltmarsh saltmarsh ” \
         is not a web address"
    );
}

#[test]
fn a_long_refused_scheme_is_named_shortened() {
    assert_eq!(
        refusal(&format!("{}:tide", "quill".repeat(30))).to_string(),
        format!(
            "“{}…{}” is a {} address",
            "quillquillquillquillquillquillquillquillquillquillquillq",
            "illquillquillquill:tide",
            "quillquillquillquillquillquillquillquillquillquillquillq…illquillquillquillquill"
        )
    );
}

#[test]
fn a_text_of_eighty_characters_is_shown_whole() {
    assert_eq!(
        shortened(
            "https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights"
        ),
        "https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights"
    );
}

#[test]
fn a_longer_text_is_shortened_in_the_middle_keeping_its_start_and_end() {
    assert_eq!(
        shortened(
            "https://larchmere.example/saltmarsh-ledger/week-seven/tide-tables/harbour-lights/"
        ),
        "https://larchmere.example/saltmarsh-ledger/week-seven/ti…-tables/harbour-lights/"
    );
}

#[test]
fn a_shortened_text_keeps_each_accented_letter_whole() {
    let accented = "e\u{301}";

    assert_eq!(
        shortened(&accented.repeat(81)),
        format!("{}…{}", accented.repeat(28), accented.repeat(11))
    );
}

#[test]
fn a_single_letter_longer_than_the_shortened_text_is_cut_inside_it() {
    assert_eq!(
        shortened(&format!("a{}", "\u{301}".repeat(30_000))),
        format!("a{}…{}", "\u{301}".repeat(55), "\u{301}".repeat(23))
    );
}

#[test]
fn a_refused_text_of_one_long_letter_is_named_shortened_after_escaping() {
    assert_eq!(
        refusal(&format!("a{}", "\u{301}".repeat(30_000))).to_string(),
        format!(
            "“a{}\\u{{301…1}}{}” is not a web address",
            "\\u{301}".repeat(7),
            "\\u{301}".repeat(3)
        )
    );
}

#[test]
fn a_refused_text_keeps_its_apostrophe_unescaped() {
    assert_eq!(
        refusal("wren's ledger").to_string(),
        "“wren's ledger” is not a web address"
    );
}

proptest! {
    #[test]
    fn a_shortened_text_is_never_longer_than_eighty_characters(text in "\\PC{0,400}") {
        prop_assert!(shortened(&text).chars().count() <= 80);
    }
}

const ROOMY: Limits = Limits {
    name: 255,
    path: 4_096,
};

#[derive(Default)]
struct Recording(RefCell<Vec<(PathBuf, Vec<OsString>)>>);

impl SystemLimits for Recording {
    fn length(&self, text: &OsStr) -> usize {
        text.as_encoded_bytes().len()
    }

    fn limits(&self) -> Limits {
        ROOMY
    }
}

impl Starter for Recording {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        self.0
            .borrow_mut()
            .push((program.to_path_buf(), arguments.to_vec()));
        Ok(())
    }
}

struct Missing;

impl SystemLimits for Missing {
    fn length(&self, text: &OsStr) -> usize {
        text.as_encoded_bytes().len()
    }

    fn limits(&self) -> Limits {
        ROOMY
    }
}

impl Starter for Missing {
    fn start(&self, program: &Path, _arguments: &[OsString]) -> Result<(), StartError> {
        Err(StartError::NoProgram {
            program: program.to_path_buf(),
        })
    }
}

#[test]
fn launching_starts_the_profiles_program_once_with_its_argument_list() {
    let starter = Recording::default();

    launch(
        &profile(QUILL, "x7k2.Lanternfish", &FLATPAK_RUN),
        &private(),
        &starter,
    )
    .unwrap();

    assert_eq!(
        starter.0.into_inner(),
        [(
            PathBuf::from("/opt/quillmere/quillmere"),
            [
                "run",
                "--branch=stable",
                "--command=quillmere",
                "org.quillmere.Quillmere",
                "--quill",
                "x7k2.Lanternfish",
                "--hush"
            ]
            .map(OsString::from)
            .to_vec()
        )]
    );
}

#[test]
fn a_program_that_cannot_be_started_fails_the_launch() {
    let failed = launch(&profile(QUILL, "x7k2.Lanternfish", &[]), &plain(), &Missing);

    assert!(
        matches!(&failed, Err(StartError::NoProgram { program }) if *program == Path::new("/opt/quillmere/quillmere")),
        "{failed:?}"
    );
}

fn any_launch() -> impl Strategy<Value = (Profile, LaunchRequest, String, usize)> {
    (
        "[A-Z][A-Za-z0-9 ._/-]{0,15}",
        any::<bool>(),
        prop::collection::vec(
            prop::sample::select(&["run", "--branch=stable", "--arch=x86_64", "--user"][..]),
            0..4,
        ),
        any::<bool>(),
        prop::option::of("https?://[a-z]{1,8}\\.example/[a-z0-9]{0,8}"),
    )
        .prop_map(|(selector, joined, leading, private_window, link_text)| {
            let launch = if joined { PERCH } else { QUILL };
            let expected = leading.len()
                + if joined { 1 } else { 2 }
                + usize::from(private_window)
                + usize::from(link_text.is_some());
            let request = LaunchRequest {
                private_window,
                link: link_text.as_deref().map(link),
            };
            (
                profile(launch, &selector, &leading),
                request,
                selector,
                expected,
            )
        })
}

fn texts(listed: &[OsString]) -> Vec<&str> {
    listed
        .iter()
        .map(|argument| argument.to_str().unwrap())
        .collect()
}

proptest! {
    #[test]
    fn the_list_holds_exactly_the_leading_arguments_the_selector_the_flag_and_the_link_asked_for(
        (profile, request, _selector, expected) in any_launch()
    ) {
        prop_assert_eq!(arguments(&profile, &request).len(), expected);
    }

    #[test]
    fn a_link_is_the_last_argument_and_the_only_one_beginning_with_http(
        (profile, request, _selector, _expected) in any_launch()
    ) {
        let listed = arguments(&profile, &request);
        let beginning_with_http: Vec<&str> = texts(&listed)
            .into_iter()
            .filter(|argument| argument.starts_with("http"))
            .collect();

        if let Some(link) = &request.link {
            prop_assert_eq!(listed.last().and_then(|last| last.to_str()), Some(link.as_str()));
        }
        prop_assert_eq!(beginning_with_http, request.link.iter().map(Link::as_str).collect::<Vec<_>>());
    }

    #[test]
    fn the_selector_value_appears_in_exactly_one_argument(
        (profile, request, selector, _expected) in any_launch()
    ) {
        let listed = arguments(&profile, &request);
        let holding = texts(&listed)
            .into_iter()
            .filter(|argument| argument.contains(selector.as_str()))
            .count();

        prop_assert_eq!(holding, 1);
    }
}

#[test]
fn an_internationalised_host_is_shown_in_its_own_letters() {
    assert_eq!(
        link("https://xn--mnchen-3ya.example/tide").host().unicode(),
        "münchen.example"
    );
}

#[test]
fn an_address_host_is_shown_as_it_is_kept() {
    for (text, shown) in [
        ("https://[2001:db8::42]:8443/tide", "[2001:db8::42]"),
        ("https://192.0.2.10/tide", "192.0.2.10"),
    ] {
        assert_eq!(link(text).host().unicode(), shown, "{text}");
    }
}

#[test]
fn a_site_is_read_as_the_host_a_link_to_it_carries() {
    let typed: Host = "Ledger.Larchmere.Example".parse().unwrap();

    assert_eq!(
        typed,
        link("https://ledger.larchmere.example/accounts").host()
    );
}

#[test]
fn a_site_in_letters_of_another_script_is_read_as_the_host_its_link_carries() {
    let typed: Host = "bücher.larchmere.example".parse().unwrap();

    assert_eq!(typed.as_str(), "xn--bcher-kva.larchmere.example");
}

#[test]
fn a_site_written_as_an_address_in_brackets_is_read_as_the_host_its_link_carries() {
    let typed: Host = "[2001:DB8::7]".parse().unwrap();

    assert_eq!(typed, link("https://[2001:db8::7]/ledger").host());
}

#[test]
fn a_site_with_a_scheme_a_path_a_port_or_a_space_is_refused() {
    for text in [
        "",
        "https://ledger.larchmere.example",
        "ledger.larchmere.example/accounts",
        "ledger.larchmere.example:8443",
        "ledger.larchmere.example:443",
        "[2001:db8::7]:80",
        "ossian@ledger.larchmere.example",
        "ledger larchmere.example",
        "ledger.larchmere.example?q=1",
    ] {
        assert_eq!(
            text.parse::<Host>(),
            Err(HostError::NotASite {
                text: text.to_owned()
            }),
            "{text:?}"
        );
    }
}
