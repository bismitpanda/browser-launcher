use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};
use std::{fs, thread};

use proptest::prelude::*;

use super::{
    CLAIM_FILE, Claim, ClaimError, Holder, LONGEST_LINE, LONGEST_REQUEST, REPLY_WAIT, Refusal,
    Request, Requests, claim, close, keep_launcher_dir_private, tell_changed,
};
use crate::fixture::{Unguarded, launcher_at};
use crate::installed::Identifier;
use crate::launch::{LONGEST_LINK, Link};
use crate::locate::{Directories, Privacy};
use crate::table::BrowserEntry;

struct NoLauncherDir;

impl Directories for NoLauncherDir {
    type LauncherDirError = io::Error;

    fn data_dirs(&self, _: &BrowserEntry, _: Identifier) -> Vec<PathBuf> {
        Vec::new()
    }

    fn launcher_dir(&self) -> Result<PathBuf, io::Error> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
}

fn link(text: &str) -> Link {
    text.parse().unwrap()
}

fn claimed(launcher_dir: &Path) -> Claim {
    claimed_with(launcher_dir, &Request::Show)
}

fn claimed_with(launcher_dir: &Path, request: &Request) -> Claim {
    claim(&launcher_at(launcher_dir), &Unguarded, request, |_| {})
}

fn holding(launcher_dir: &Path) -> (Holder, Receiver<Request>) {
    let (sender, received) = mpsc::channel();
    match claim(
        &launcher_at(launcher_dir),
        &Unguarded,
        &Request::Show,
        move |request| {
            sender.send(request).ok();
        },
    ) {
        Claim::Holding(holder) => (holder, received),
        other => panic!("the first claimant does not hold the role: {other:?}"),
    }
}

fn claim_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join(CLAIM_FILE)
}

const INVENTED_TOKEN: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f0";

fn named(launcher_dir: &Path) -> (u16, String) {
    let text = fs::read_to_string(claim_file(launcher_dir)).unwrap();
    let (port, token) = text.trim_end().split_once(' ').unwrap();
    (port.parse().unwrap(), token.to_owned())
}

fn named_port(launcher_dir: &Path) -> u16 {
    named(launcher_dir).0
}

fn asked(launcher_dir: &Path, line: &str) -> String {
    let (port, token) = named(launcher_dir);
    said_back(port, &format!("{token} {line}"))
}

fn connect(port: u16) -> TcpStream {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream.set_read_timeout(Some(REPLY_WAIT * 5)).unwrap();
    stream
}

fn said_back(port: u16, line: &str) -> String {
    let mut stream = connect(port);
    stream.write_all(line.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

fn a_refused_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn name_port(launcher_dir: &Path, port: u16) {
    fs::write(
        claim_file(launcher_dir),
        format!("{port} {INVENTED_TOKEN}\n"),
    )
    .unwrap();
}

fn serving(serve: impl FnOnce(TcpStream) + Send + 'static) -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        serve(stream);
    });
    port
}

fn is_holding(claim: &Claim) -> bool {
    matches!(claim, Claim::Holding(_))
}

#[test]
fn a_first_claimant_holds_the_role_and_names_the_port_it_listens_on() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, _) = holding(launcher_dir.path());

    assert_eq!(
        asked(launcher_dir.path(), "show\n"),
        "browser-launcher holds the window\n"
    );
}

#[test]
fn a_first_claimant_creates_the_launcher_folder_it_names_its_port_in() {
    let root = tempfile::tempdir().unwrap();
    let launcher_dir = root.path().join("wren").join("browser-launcher");

    assert!(is_holding(&claimed(&launcher_dir)));
    assert!(claim_file(&launcher_dir).is_file());
}

#[test]
fn a_second_claimant_gets_the_holders_reply_and_the_holder_is_asked_to_show() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());

    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(Request::Show));
}

#[test]
fn a_holder_answers_every_later_start_while_it_runs() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());

    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert_eq!(
        [
            received.recv_timeout(REPLY_WAIT * 5),
            received.recv_timeout(REPLY_WAIT * 5)
        ],
        [Ok(Request::Show), Ok(Request::Show)]
    );
}

#[test]
fn a_second_claimant_with_a_link_gets_the_holders_reply_and_hands_the_holder_that_link() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let request = Request::Open(link("https://larchmere.example/ledger?week=7"));

    assert!(matches!(
        claimed_with(launcher_dir.path(), &request),
        Claim::Answered
    ));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(request));
}

#[test]
fn a_link_longer_than_the_reply_reaches_the_holder_whole() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let long = format!("https://larchmere.example/{}", "saltmarsh/".repeat(60));
    let request = Request::Open(link(&long));

    assert!(matches!(
        claimed_with(launcher_dir.path(), &request),
        Claim::Answered
    ));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(request));
}

fn link_of_line_length(length: usize, word: &str) -> Link {
    let start = "https://larchmere.example/";
    link(&format!(
        "{start}{}",
        "w".repeat(length - word.len() - start.len())
    ))
}

#[test]
fn a_link_whose_line_is_the_longest_handed_over_reaches_the_holder_whole() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let request = Request::Unruled(link_of_line_length(LONGEST_REQUEST, "unruled "));

    assert!(matches!(
        claimed_with(launcher_dir.path(), &request),
        Claim::Answered
    ));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(request));
}

#[test]
fn a_holder_closes_the_connection_without_a_reply_to_an_ended_link_line_past_the_longest() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let start = "open https://larchmere.example/";
    let line = format!("{start}{}\n", "w".repeat(LONGEST_REQUEST + 1 - start.len()));

    assert_eq!(asked(launcher_dir.path(), &line), "");
    assert!(received.try_recv().is_err());
}

#[test]
fn a_second_claimant_given_a_refused_link_tells_the_holder_so() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let request = Request::Refused(Refusal::NotALink);

    assert!(matches!(
        claimed_with(launcher_dir.path(), &request),
        Claim::Answered
    ));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(request));
}

#[test]
fn the_request_telling_of_a_text_that_is_no_link_is_one_fixed_line() {
    assert_eq!(
        Request::Refused(Refusal::NotALink).line(),
        "refused not-a-link"
    );
}

#[test]
fn the_request_telling_of_a_link_too_long_is_one_fixed_line() {
    assert_eq!(
        Request::Refused(Refusal::TooLong).line(),
        "refused too-long"
    );
}

#[test]
fn the_line_telling_of_a_text_that_is_no_link_is_read_as_that_refusal() {
    assert_eq!(
        Request::read("refused not-a-link"),
        Some(Request::Refused(Refusal::NotALink))
    );
}

#[test]
fn the_line_telling_of_a_link_too_long_is_read_as_that_refusal() {
    assert_eq!(
        Request::read("refused too-long"),
        Some(Request::Refused(Refusal::TooLong))
    );
}

#[test]
fn the_request_telling_of_several_links_at_once_is_one_fixed_line() {
    assert_eq!(
        Request::Refused(Refusal::SeveralLinks).line(),
        "refused several-links"
    );
}

#[test]
fn the_line_telling_of_several_links_at_once_is_read_as_that_refusal() {
    assert_eq!(
        Request::read("refused several-links"),
        Some(Request::Refused(Refusal::SeveralLinks))
    );
}

#[test]
fn a_refusal_line_of_any_other_words_is_no_request() {
    assert_eq!(Request::read("refused the kettle at Larchmere"), None);
}

#[test]
fn the_request_to_show_is_the_line_show() {
    assert_eq!(Request::Show.line(), "show");
}

#[test]
fn the_request_for_a_link_is_the_word_open_then_the_link() {
    assert_eq!(
        Request::Open(link("https://larchmere.example/ledger?week=7#tide")).line(),
        "open https://larchmere.example/ledger?week=7#tide"
    );
}

#[test]
fn the_request_for_a_link_written_with_a_space_and_a_line_break_is_one_line_without_them() {
    assert_eq!(
        Request::Open(link("https://larchmere.example/a b\nshow")).line(),
        "open https://larchmere.example/a%20bshow"
    );
}

#[test]
fn the_request_for_a_link_whose_rule_was_removed_is_the_word_unruled_then_the_link() {
    assert_eq!(
        Request::Unruled(link("https://tessel.example/ledger?week=7")).line(),
        "unruled https://tessel.example/ledger?week=7"
    );
}

#[test]
fn a_line_of_the_word_unruled_and_a_web_link_is_read_as_that_link_with_its_rule_removed() {
    assert_eq!(
        Request::read("unruled https://tessel.example/ledger"),
        Some(Request::Unruled(link("https://tessel.example/ledger")))
    );
}

#[test]
fn a_line_of_the_word_unruled_and_a_file_link_is_no_request() {
    assert_eq!(Request::read("unruled file:///srv/wren/ledger.txt"), None);
}

#[test]
fn a_line_of_the_word_open_and_a_link_too_long_is_read_as_that_refusal() {
    let start = "open https://larchmere.example/";
    let line = format!("{start}{}", "w".repeat(LONGEST_LINK + 6 - start.len()));

    assert_eq!(
        Request::read(&line),
        Some(Request::Refused(Refusal::TooLong))
    );
}

#[test]
fn the_line_show_is_read_as_the_request_to_show() {
    assert_eq!(Request::read("show"), Some(Request::Show));
}

#[test]
fn a_line_of_the_word_open_and_a_web_link_is_read_as_that_link() {
    assert_eq!(
        Request::read("open http://larchmere.example/tide"),
        Some(Request::Open(link("http://larchmere.example/tide")))
    );
}

#[test]
fn a_line_of_the_word_open_and_a_file_link_is_no_request() {
    assert_eq!(Request::read("open file:///srv/wren/ledger.txt"), None);
}

#[test]
fn a_line_of_the_word_open_and_text_that_is_no_link_is_no_request() {
    assert_eq!(Request::read("open the kettle"), None);
}

#[test]
fn a_line_of_a_web_link_without_the_word_open_is_no_request() {
    assert_eq!(Request::read("https://larchmere.example/tide"), None);
}

proptest! {
    #[test]
    fn a_link_request_is_read_back_from_its_line_as_the_same_link(
        scheme in prop::sample::select(vec!["http", "https"]),
        host in "[a-z][a-z0-9-]{0,12}(\\.[a-z]{2,6}){1,2}"
            .prop_filter("a label beginning xn-- is punycode the parser decodes", |host| {
                !host.starts_with("xn--")
            }),
        rest in "[ -~\t\n\u{a0}-\u{2fff}]{0,60}",
    ) {
        let request = Request::Open(link(&format!("{scheme}://{host}/{rest}")));

        prop_assert_eq!(Request::read(&request.line()), Some(request));
    }

    #[test]
    fn an_unruled_link_request_is_read_back_from_its_line_as_the_same_link(
        host in "[a-z][a-z0-9-]{0,12}(\\.[a-z]{2,6}){1,2}"
            .prop_filter("a label beginning xn-- is punycode the parser decodes", |host| {
                !host.starts_with("xn--")
            }),
        rest in "[ -~\t\n\u{a0}-\u{2fff}]{0,60}",
    ) {
        let request = Request::Unruled(link(&format!("https://{host}/{rest}")));

        prop_assert_eq!(Request::read(&request.line()), Some(request));
    }
}

#[test]
fn a_holder_closes_the_connection_without_a_reply_to_a_line_whose_link_is_refused() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());

    assert_eq!(
        asked(launcher_dir.path(), "open file:///srv/wren/ledger.txt\n"),
        ""
    );
    assert!(received.try_recv().is_err());
}

#[test]
fn a_holder_closes_a_connection_whose_line_runs_past_the_longest_request_without_waiting() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let mut stream = connect(named_port(launcher_dir.path()));
    let started = Instant::now();

    stream.write_all(&vec![b'w'; LONGEST_LINE + 1]).unwrap();
    stream.read_to_end(&mut Vec::new()).ok();

    assert!(started.elapsed() < REPLY_WAIT / 2);
    assert!(received.try_recv().is_err());
}

#[test]
fn a_holder_closes_the_connection_without_a_reply_to_a_line_that_is_no_request() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, _) = holding(launcher_dir.path());

    assert_eq!(asked(launcher_dir.path(), "open the kettle\n"), "");
}

#[test]
fn a_holder_keeps_answering_after_a_line_that_is_no_request() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    asked(launcher_dir.path(), "SHOW\n");

    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(Request::Show));
}

#[test]
fn a_file_naming_a_port_that_refuses_the_connection_is_taken_over() {
    let launcher_dir = tempfile::tempdir().unwrap();
    name_port(launcher_dir.path(), a_refused_port());

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert_eq!(
        asked(launcher_dir.path(), "show\n"),
        "browser-launcher holds the window\n"
    );
}

#[test]
fn a_request_carrying_the_claims_token_is_served() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());

    assert_eq!(
        asked(launcher_dir.path(), "open https://tessel.example/ledger\n"),
        "browser-launcher holds the window\n"
    );
    assert_eq!(
        received.recv_timeout(REPLY_WAIT * 5),
        Ok(Request::Open(link("https://tessel.example/ledger")))
    );
}

#[test]
fn a_request_without_the_claims_token_gets_no_reply_and_reaches_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let port = named_port(launcher_dir.path());
    let lines = [
        format!("{INVENTED_TOKEN} open https://tessel.example/ledger\n"),
        "open https://tessel.example/ledger\n".to_owned(),
        "show\n".to_owned(),
        " open https://tessel.example/ledger\n".to_owned(),
    ];

    for line in lines {
        assert_eq!(said_back(port, &line), "", "{line:?}");
    }
    assert!(received.recv_timeout(REPLY_WAIT).is_err());
}

#[test]
fn a_file_naming_a_port_without_a_token_is_taken_over_without_asking_that_port() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_old, received) = holding(launcher_dir.path());
    fs::write(
        claim_file(launcher_dir.path()),
        format!("{}\n", named_port(launcher_dir.path())),
    )
    .unwrap();

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert!(received.try_recv().is_err());
}

#[test]
fn a_file_of_invented_text_is_taken_over() {
    let launcher_dir = tempfile::tempdir().unwrap();
    fs::write(
        claim_file(launcher_dir.path()),
        "kettle on the hob at Larchmere\n",
    )
    .unwrap();

    assert!(is_holding(&claimed(launcher_dir.path())));
}

#[test]
fn a_listener_that_accepts_and_never_replies_is_taken_over_within_the_time_limit() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    name_port(launcher_dir.path(), silent.local_addr().unwrap().port());
    let started = Instant::now();

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert!(started.elapsed() < REPLY_WAIT * 3);
}

#[test]
fn a_program_that_replies_with_another_line_is_taken_over() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let port = serving(|mut stream| {
        let mut request = [0; 5];
        stream.read_exact(&mut request).unwrap();
        stream.write_all(b"HTTP/1.1 400 Bad Request\r\n").unwrap();
        io::copy(&mut stream, &mut io::sink()).ok();
    });
    name_port(launcher_dir.path(), port);

    assert!(is_holding(&claimed(launcher_dir.path())));
}

#[test]
fn a_program_that_trickles_text_without_ending_a_line_is_taken_over_within_the_time_limit() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let port = serving(|mut stream| {
        while stream.write_all(b"w").is_ok() {
            thread::sleep(Duration::from_millis(40));
        }
    });
    name_port(launcher_dir.path(), port);
    let started = Instant::now();

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert!(started.elapsed() < REPLY_WAIT * 2);
}

#[test]
fn a_program_that_sends_a_long_text_without_ending_a_line_is_taken_over_before_the_time_limit() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let port = serving(|mut stream| {
        stream.write_all(&[b'w'; 4096]).unwrap();
        io::copy(&mut stream, &mut io::sink()).ok();
    });
    name_port(launcher_dir.path(), port);
    let started = Instant::now();

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert!(started.elapsed() < REPLY_WAIT / 2);
}

#[test]
fn a_holder_removes_its_file_at_the_end() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, _) = holding(launcher_dir.path());

    holder.release().unwrap();

    assert!(!claim_file(launcher_dir.path()).exists());
}

#[test]
fn a_holder_leaves_a_file_that_names_another_port_at_the_end() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, _) = holding(launcher_dir.path());
    let other = named_port(launcher_dir.path()).wrapping_add(1).max(1);
    name_port(launcher_dir.path(), other);

    holder.release().unwrap();

    assert_eq!(named_port(launcher_dir.path()), other);
}

#[test]
fn a_launcher_whose_folder_cannot_be_found_runs_unclaimed() {
    assert!(matches!(
        claim(&NoLauncherDir, &Unguarded, &Request::Show, |_| {}),
        Claim::Unclaimed(ClaimError::LauncherDirUnresolved { .. })
    ));
}

#[test]
fn a_launcher_whose_folder_cannot_be_created_runs_unclaimed() {
    let root = tempfile::tempdir().unwrap();
    let blocker = root.path().join("browser-launcher");
    fs::write(&blocker, "").unwrap();

    assert!(matches!(
        claimed(&blocker),
        Claim::Unclaimed(ClaimError::LauncherDirUncreatable { path, .. }) if path == blocker
    ));
}

#[test]
fn a_launcher_whose_file_cannot_be_written_runs_unclaimed() {
    let launcher_dir = tempfile::tempdir().unwrap();
    fs::create_dir(claim_file(launcher_dir.path())).unwrap();

    assert!(matches!(
        claimed(launcher_dir.path()),
        Claim::Unclaimed(ClaimError::Unwritable { path, .. })
            if path == claim_file(launcher_dir.path())
    ));
}

#[test]
fn a_connection_that_sends_nothing_does_not_keep_the_holder_from_answering_a_start() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    let _idle = connect(named_port(launcher_dir.path()));

    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(Request::Show));
}

#[test]
fn a_released_holder_no_longer_answers_and_a_later_start_takes_the_role() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, received) = holding(launcher_dir.path());
    let port = named_port(launcher_dir.path());
    holder.release().unwrap();
    name_port(launcher_dir.path(), port);

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert!(received.try_recv().is_err());
}

#[test]
fn a_holder_that_stopped_answering_does_not_answer_a_start() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, received) = holding(launcher_dir.path());

    holder.stop_answering();

    assert_eq!(asked(launcher_dir.path(), "show\n"), "");
    assert!(received.try_recv().is_err());
}

#[test]
fn a_holder_that_answers_again_answers_a_start() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, received) = holding(launcher_dir.path());
    holder.stop_answering();

    holder.answer_again();

    assert_eq!(
        asked(launcher_dir.path(), "show\n"),
        "browser-launcher holds the window\n"
    );
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(Request::Show));
}

#[test]
fn stopping_and_answering_again_leave_the_claim_file_naming_the_holders_port() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, _) = holding(launcher_dir.path());
    let port = named_port(launcher_dir.path());

    holder.stop_answering();
    let while_stopped = named_port(launcher_dir.path());
    holder.answer_again();

    assert_eq!(
        [while_stopped, named_port(launcher_dir.path())],
        [port, port]
    );
}

#[test]
fn a_waiting_request_is_taken_without_waiting_and_then_none_is() {
    let requests = Requests::default();
    requests.push(Request::Show);

    assert_eq!(
        [requests.take(), requests.take()],
        [Some(Request::Show), None]
    );
}

struct Woken(AtomicUsize);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn waker() -> (Arc<Woken>, Waker) {
    let woken = Arc::new(Woken(AtomicUsize::new(0)));
    (Arc::clone(&woken), Waker::from(woken))
}

#[test]
fn a_request_pushed_while_the_window_waits_wakes_it_and_is_then_taken() {
    let requests = Requests::default();
    let (woken, waker) = waker();
    let cx = Context::from_waker(&waker);
    assert_eq!(requests.poll_next(&cx), Poll::Pending);

    requests.push(Request::Show);

    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
    assert_eq!(requests.poll_next(&cx), Poll::Ready(Request::Show));
}

#[test]
fn a_request_pushed_from_another_thread_wakes_the_waiting_window() {
    let requests = Arc::new(Requests::default());
    let (woken, waker) = waker();
    assert_eq!(
        requests.poll_next(&Context::from_waker(&waker)),
        Poll::Pending
    );
    let pushing = Arc::clone(&requests);

    thread::spawn(move || pushing.push(Request::Show))
        .join()
        .unwrap();

    assert_eq!(woken.0.load(Ordering::SeqCst), 1);
}

#[test]
fn requests_pushed_before_the_window_waits_are_taken_one_at_a_time_without_waiting() {
    let requests = Requests::default();
    let (woken, waker) = waker();
    let cx = Context::from_waker(&waker);
    requests.push(Request::Show);
    requests.push(Request::Show);

    assert_eq!(
        [
            requests.poll_next(&cx),
            requests.poll_next(&cx),
            requests.poll_next(&cx)
        ],
        [
            Poll::Ready(Request::Show),
            Poll::Ready(Request::Show),
            Poll::Pending
        ]
    );
    assert_eq!(woken.0.load(Ordering::SeqCst), 0);
}

#[test]
fn the_request_telling_of_a_change_is_the_line_changed() {
    assert_eq!(Request::Changed.line(), "changed");
}

#[test]
fn the_line_changed_is_read_as_the_request_telling_of_a_change() {
    assert_eq!(Request::read("changed"), Some(Request::Changed));
}

#[test]
fn a_line_of_the_word_changed_and_more_is_no_request() {
    assert_eq!(Request::read("changed theme"), None);
}

fn holding_into(launcher_dir: &Path) -> (Holder, Arc<Requests<Request>>) {
    let requests = Arc::new(Requests::default());
    let pushing = Arc::clone(&requests);
    match claim(
        &launcher_at(launcher_dir),
        &Unguarded,
        &Request::Show,
        move |request| pushing.push(request),
    ) {
        Claim::Holding(holder) => (holder, requests),
        other => panic!("the first claimant does not hold the role: {other:?}"),
    }
}

fn queued_within(requests: &Requests<Request>, wait: Duration) -> Option<Request> {
    let deadline = Instant::now() + wait;
    loop {
        if let Some(request) = requests.take() {
            return Some(request);
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn telling_of_a_change_reaches_the_queue_of_the_launcher_holding_the_window() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, requests) = holding_into(launcher_dir.path());

    let told = tell_changed(&launcher_at(launcher_dir.path()));

    assert_eq!(
        (told, queued_within(&requests, REPLY_WAIT * 5)),
        (true, Some(Request::Changed))
    );
}

#[test]
fn telling_of_a_change_with_no_launcher_holding_the_window_does_nothing() {
    let root = tempfile::tempdir().unwrap();
    let launcher_dir = root.path().join("wren").join("browser-launcher");

    let told = tell_changed(&launcher_at(&launcher_dir));

    assert_eq!((told, launcher_dir.exists()), (false, false));
}

#[test]
fn a_change_line_without_the_claims_token_gets_no_reply_and_does_not_reach_the_queue() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, requests) = holding_into(launcher_dir.path());
    let port = named_port(launcher_dir.path());

    let replies: Vec<String> = [
        format!("{INVENTED_TOKEN} changed\n"),
        "changed\n".to_owned(),
    ]
    .iter()
    .map(|line| said_back(port, line))
    .collect();

    assert_eq!(
        (replies, queued_within(&requests, REPLY_WAIT)),
        (vec![String::new(), String::new()], None)
    );
}

#[derive(Default)]
struct Guarding(Mutex<Vec<PathBuf>>);

impl Privacy for Guarding {
    fn keep_dir_private(&self, dir: &Path) -> io::Result<()> {
        self.0.lock().unwrap().push(dir.to_path_buf());
        Ok(())
    }

    fn keep_file_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

struct Exposed;

impl Privacy for Exposed {
    fn keep_dir_private(&self, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }

    fn keep_file_private(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_launchers_folder_is_made_and_kept_private_without_a_claim() {
    let root = tempfile::tempdir().unwrap();
    let launcher_dir = root.path().join("tern").join("browser-launcher");
    let guarding = Guarding::default();

    let kept = keep_launcher_dir_private(&launcher_at(&launcher_dir), &guarding).unwrap();

    assert_eq!(
        (
            kept,
            launcher_dir.is_dir(),
            guarding.0.lock().unwrap().clone(),
            claim_file(&launcher_dir).exists()
        ),
        (launcher_dir.clone(), true, vec![launcher_dir], false)
    );
}

#[test]
fn a_launchers_folder_that_cannot_be_kept_private_is_its_own_refusal() {
    let root = tempfile::tempdir().unwrap();
    let launcher_dir = root.path().join("browser-launcher");

    let refused = keep_launcher_dir_private(&launcher_at(&launcher_dir), &Exposed);

    assert!(
        matches!(
            &refused,
            Err(ClaimError::LauncherDirUnprotected { path, .. }) if *path == launcher_dir
        ),
        "{refused:?}"
    );
}

#[test]
fn closing_drops_every_request_waiting_and_releases_the_claim() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, requests) = holding_into(launcher_dir.path());
    for request in [
        Request::Show,
        Request::Open(link("https://harbor.example/dock")),
        Request::Unruled(link("https://tessel.example/ledger")),
        Request::Refused(Refusal::NotALink),
        Request::Changed,
    ] {
        requests.push(request);
    }

    close(Some(&holder), &requests).unwrap();

    assert_eq!(
        (
            requests.take(),
            launcher_dir.path().join(CLAIM_FILE).exists()
        ),
        (None, false)
    );
}

#[test]
fn a_second_start_after_the_launcher_closed_takes_the_claim_over() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (holder, requests) = holding_into(launcher_dir.path());

    close(Some(&holder), &requests).unwrap();

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert_eq!(requests.take(), None);
}
