use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};
use std::{fs, thread};

use super::{CLAIM_FILE, Claim, ClaimError, Holder, REPLY_WAIT, Request, Requests, claim};
use crate::fixture::launcher_at;
use crate::installed::Identifier;
use crate::locate::Directories;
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

fn claimed(launcher_dir: &Path) -> Claim {
    claim(&launcher_at(launcher_dir), |_| {})
}

fn holding(launcher_dir: &Path) -> (Holder, Receiver<Request>) {
    let (sender, received) = mpsc::channel();
    match claim(&launcher_at(launcher_dir), move |request| {
        sender.send(request).ok();
    }) {
        Claim::Holding(holder) => (holder, received),
        other => panic!("the first claimant does not hold the role: {other:?}"),
    }
}

fn claim_file(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join(CLAIM_FILE)
}

fn named_port(launcher_dir: &Path) -> u16 {
    fs::read_to_string(claim_file(launcher_dir))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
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
    fs::write(claim_file(launcher_dir), format!("{port}\n")).unwrap();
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
        said_back(named_port(launcher_dir.path()), "show\n"),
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
fn a_holder_closes_the_connection_without_a_reply_to_a_line_that_is_no_request() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, _) = holding(launcher_dir.path());

    assert_eq!(
        said_back(named_port(launcher_dir.path()), "open the kettle\n"),
        ""
    );
}

#[test]
fn a_holder_keeps_answering_after_a_line_that_is_no_request() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (_holder, received) = holding(launcher_dir.path());
    said_back(named_port(launcher_dir.path()), "SHOW\n");

    assert!(matches!(claimed(launcher_dir.path()), Claim::Answered));
    assert_eq!(received.recv_timeout(REPLY_WAIT * 5), Ok(Request::Show));
}

#[test]
fn a_file_naming_a_port_that_refuses_the_connection_is_taken_over() {
    let launcher_dir = tempfile::tempdir().unwrap();
    name_port(launcher_dir.path(), a_refused_port());

    assert!(is_holding(&claimed(launcher_dir.path())));
    assert_eq!(
        said_back(named_port(launcher_dir.path()), "show\n"),
        "browser-launcher holds the window\n"
    );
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
        claim(&NoLauncherDir, |_| {}),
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
