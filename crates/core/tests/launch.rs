use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use browser_launcher_core::catalog::{FirefoxPicture, Picture, Profile, ProfileId};
use browser_launcher_core::installed::Command;
use browser_launcher_core::launch::{
    LaunchRequest, Link, LinkError, StartError, Starter, arguments, launch,
};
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
        source: 3,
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
        picture: Picture::Firefox(FirefoxPicture {
            avatar: Some("briefcase".to_owned()),
            theme_foreground: Some("#fbfbfe".to_owned()),
            theme_background: Some("#42414d".to_owned()),
        }),
        last_used: None,
        browser_order: 5,
        is_managed: true,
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

fn refusal(text: &str) -> LinkError {
    text.parse::<Link>().unwrap_err()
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

#[derive(Default)]
struct Recording(RefCell<Vec<(PathBuf, Vec<OsString>)>>);

impl Starter for Recording {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        self.0
            .borrow_mut()
            .push((program.to_path_buf(), arguments.to_vec()));
        Ok(())
    }
}

struct Missing;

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
