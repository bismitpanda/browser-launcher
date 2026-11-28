#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::error::Error;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use std::{fmt, fs, thread};

use tempfile::NamedTempFile;

use crate::launch::{LONGEST_LINK, Link, LinkError};
use crate::locate::{Directories, Privacy};

const CLAIM_FILE: &str = "instance.port";

const SHOW: &str = "show";

const OPEN: &str = "open ";

const UNRULED: &str = "unruled ";

const REFUSED: &str = "refused ";

const CHANGED: &str = "changed";

const REPLY: &str = "browser-launcher holds the window";

const REPLY_WAIT: Duration = Duration::from_secs(1);

const LONGEST_REPLY: usize = 256;

const LONGEST_REQUEST: usize = UNRULED.len() + LONGEST_LINK;

const TOKEN_LENGTH: usize = 32;

const LONGEST_LINE: usize = TOKEN_LENGTH + 1 + LONGEST_REQUEST;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Show,
    Open(Link),
    Unruled(Link),
    Refused(Refusal),
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotALink,
    SeveralLinks,
    TooLong,
}

#[derive(Debug)]
pub enum Claim {
    Holding(Holder),
    Answered,
    Unclaimed(ClaimError),
}

#[derive(Debug, thiserror::Error)]
pub enum ClaimError {
    #[error("The folder the launcher keeps its files in cannot be found")]
    LauncherDirUnresolved {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("The folder {} cannot be created for the launcher’s files", path.display())]
    LauncherDirUncreatable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("The folder {} cannot be kept readable by this person alone", path.display())]
    LauncherDirUnprotected {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("No connection on this computer can be opened for a second start to reach this one")]
    Socket {
        #[source]
        source: io::Error,
    },
    #[error("{} cannot be written to tell a second start where to reach this one", path.display())]
    Unwritable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(
        "No secret can be drawn from the system to tell a second start of this person from \
             anyone else’s"
    )]
    NoRandomness {
        #[source]
        source: getrandom::Error,
    },
    #[error("No thread can be started to wait for a second start")]
    Thread {
        #[source]
        source: io::Error,
    },
}

#[derive(Debug)]
pub struct Holder {
    file: PathBuf,
    port: u16,
    answering: Arc<Mutex<bool>>,
}

#[derive(Clone, PartialEq, Eq)]
struct Token(String);

#[derive(Debug)]
pub struct Requests<T> {
    waiting: Mutex<(VecDeque<T>, Option<Waker>)>,
}

impl<T> Default for Requests<T> {
    fn default() -> Self {
        Self {
            waiting: Mutex::new((VecDeque::new(), None)),
        }
    }
}

impl Request {
    fn line(&self) -> String {
        match self {
            Self::Show => SHOW.to_owned(),
            Self::Open(link) => format!("{OPEN}{}", link.as_str()),
            Self::Unruled(link) => format!("{UNRULED}{}", link.as_str()),
            Self::Refused(refusal) => format!("{REFUSED}{}", refusal.word()),
            Self::Changed => CHANGED.to_owned(),
        }
    }

    fn read(line: &str) -> Option<Self> {
        if line == SHOW {
            return Some(Self::Show);
        }
        if line == CHANGED {
            return Some(Self::Changed);
        }
        if let Some(word) = line.strip_prefix(REFUSED) {
            return Refusal::EVERY
                .into_iter()
                .find(|refusal| refusal.word() == word)
                .map(Self::Refused);
        }
        if let Some(text) = line.strip_prefix(UNRULED) {
            return Some(Self::Unruled(text.parse().ok()?));
        }
        match line.strip_prefix(OPEN)?.parse() {
            Ok(opened) => Some(Self::Open(opened)),
            Err(LinkError::TooLong) => Some(Self::Refused(Refusal::TooLong)),
            Err(_) => None,
        }
    }
}

impl Refusal {
    const EVERY: [Self; 3] = [Self::NotALink, Self::SeveralLinks, Self::TooLong];

    const fn word(self) -> &'static str {
        match self {
            Self::NotALink => "not-a-link",
            Self::SeveralLinks => "several-links",
            Self::TooLong => "too-long",
        }
    }
}

impl<T> Requests<T> {
    pub fn push(&self, request: T) {
        let waker = {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.0.push_back(request);
            waiting.1.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .is_empty()
    }

    pub fn take(&self) -> Option<T> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .pop_front()
    }

    pub fn poll_next(&self, cx: &Context<'_>) -> Poll<T> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.0.pop_front().map_or_else(
            || {
                waiting.1 = Some(cx.waker().clone());
                Poll::Pending
            },
            Poll::Ready,
        )
    }
}

impl Token {
    fn new() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; TOKEN_LENGTH / 2];
        getrandom::fill(&mut bytes)?;
        let mut hex = String::with_capacity(TOKEN_LENGTH);
        for byte in bytes {
            write!(hex, "{byte:02x}").ok();
        }
        Ok(Self(hex))
    }

    fn read(text: &str) -> Option<Self> {
        (text.len() == TOKEN_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| Self(text.to_owned()))
    }

    fn matches(&self, given: &str) -> bool {
        given.len() == self.0.len()
            && given
                .bytes()
                .zip(self.0.bytes())
                .fold(0, |differs, (one, other)| differs | (one ^ other))
                == 0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(…)")
    }
}

pub fn claim(
    directories: &impl Directories,
    privacy: &impl Privacy,
    request: &Request,
    answer: impl Fn(Request) + Send + Sync + 'static,
) -> Claim {
    let launcher_dir = match directories.launcher_dir() {
        Ok(launcher_dir) => launcher_dir,
        Err(source) => {
            return Claim::Unclaimed(ClaimError::LauncherDirUnresolved {
                source: Box::new(source),
            });
        }
    };
    let file = launcher_dir.join(CLAIM_FILE);
    if named(&file).is_some_and(|(port, token)| answered(port, &token, request)) {
        return Claim::Answered;
    }
    hold(&launcher_dir, file, privacy, answer).map_or_else(Claim::Unclaimed, Claim::Holding)
}

pub fn keep_launcher_dir_private(
    directories: &impl Directories,
    privacy: &impl Privacy,
) -> Result<PathBuf, ClaimError> {
    let launcher_dir =
        directories
            .launcher_dir()
            .map_err(|source| ClaimError::LauncherDirUnresolved {
                source: Box::new(source),
            })?;
    kept_private(&launcher_dir, privacy)?;
    Ok(launcher_dir)
}

fn kept_private(launcher_dir: &Path, privacy: &impl Privacy) -> Result<(), ClaimError> {
    fs::create_dir_all(launcher_dir).map_err(|source| ClaimError::LauncherDirUncreatable {
        path: launcher_dir.to_path_buf(),
        source,
    })?;
    privacy
        .keep_dir_private(launcher_dir)
        .map_err(|source| ClaimError::LauncherDirUnprotected {
            path: launcher_dir.to_path_buf(),
            source,
        })
}

pub fn close<T>(holder: Option<&Holder>, requests: &Requests<T>) -> io::Result<()> {
    if let Some(holder) = holder {
        holder.stop_answering();
    }
    requests
        .waiting
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .0
        .clear();
    holder.map_or(Ok(()), Holder::release)
}

pub fn tell_changed(directories: &impl Directories) -> bool {
    directories.launcher_dir().is_ok_and(|launcher_dir| {
        named(&launcher_dir.join(CLAIM_FILE))
            .is_some_and(|(port, token)| answered(port, &token, &Request::Changed))
    })
}

impl Holder {
    pub fn stop_answering(&self) {
        self.answer(false);
    }

    pub fn answer_again(&self) {
        self.answer(true);
    }

    pub fn release(&self) -> io::Result<()> {
        self.stop_answering();
        if named(&self.file).is_some_and(|(port, _)| port == self.port) {
            fs::remove_file(&self.file)?;
        }
        Ok(())
    }

    fn answer(&self, answering: bool) {
        *self
            .answering
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = answering;
    }
}

fn named(file: &Path) -> Option<(u16, Token)> {
    let text = fs::read_to_string(file).ok()?;
    let (port, token) = text.strip_suffix('\n')?.split_once(' ')?;
    Some((port.parse().ok()?, Token::read(token)?))
}

fn answered(port: u16, token: &Token, request: &Request) -> bool {
    let reached = TcpStream::connect_timeout(&loopback(port), REPLY_WAIT).and_then(|stream| {
        writeln!(&stream, "{} {}", token.0, request.line())?;
        Ok(stream)
    });
    reached.is_ok_and(|stream| read_line(&stream, LONGEST_REPLY).as_deref() == Some(REPLY))
}

fn hold(
    launcher_dir: &Path,
    file: PathBuf,
    privacy: &impl Privacy,
    answer: impl Fn(Request) + Send + Sync + 'static,
) -> Result<Holder, ClaimError> {
    kept_private(launcher_dir, privacy)?;
    let listener =
        TcpListener::bind(loopback(0)).map_err(|source| ClaimError::Socket { source })?;
    let port = listener
        .local_addr()
        .map_err(|source| ClaimError::Socket { source })?
        .port();
    let token = Token::new().map_err(|source| ClaimError::NoRandomness { source })?;
    write_whole(launcher_dir, &file, &format!("{port} {}", token.0), privacy).map_err(
        |source| ClaimError::Unwritable {
            path: file.clone(),
            source,
        },
    )?;
    let answering = Arc::new(Mutex::new(true));
    let listening = Arc::clone(&answering);
    thread::Builder::new()
        .name("instance".to_owned())
        .spawn(move || listen(&listener, &token, &listening, &Arc::new(answer)))
        .map_err(|source| ClaimError::Thread { source })?;
    Ok(Holder {
        file,
        port,
        answering,
    })
}

fn write_whole(
    launcher_dir: &Path,
    file: &Path,
    line: &str,
    privacy: &impl Privacy,
) -> io::Result<()> {
    let mut written = NamedTempFile::new_in(launcher_dir)?;
    privacy.keep_file_private(written.path())?;
    writeln!(written, "{line}")?;
    written.persist(file).map_err(|failure| failure.error)?;
    Ok(())
}

fn listen(
    listener: &TcpListener,
    token: &Token,
    answering: &Arc<Mutex<bool>>,
    answer: &Arc<impl Fn(Request) + Send + Sync + 'static>,
) {
    for stream in listener.incoming().flatten() {
        let (token, answering, answer) = (token.clone(), Arc::clone(answering), Arc::clone(answer));
        thread::Builder::new()
            .name("instance request".to_owned())
            .spawn(move || serve(&stream, &token, &answering, &*answer))
            .ok();
    }
}

fn serve(stream: &TcpStream, token: &Token, answering: &Mutex<bool>, answer: &impl Fn(Request)) {
    let Some(request) = read_line(stream, LONGEST_LINE)
        .as_deref()
        .and_then(|line| line.split_once(' '))
        .filter(|(given, _)| token.matches(given))
        .and_then(|(_, line)| Request::read(line))
    else {
        return;
    };
    let answering = answering.lock().unwrap_or_else(PoisonError::into_inner);
    if *answering {
        writeln!(&*stream, "{REPLY}").ok();
        answer(request);
    }
}

fn read_line(mut stream: &TcpStream, longest: usize) -> Option<String> {
    let deadline = Instant::now() + REPLY_WAIT;
    let mut line = Vec::new();
    let mut chunk = [0; 64];
    loop {
        stream
            .set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())))
            .ok()?;
        let read = stream.read(&mut chunk).ok().filter(|read| *read > 0)?;
        line.extend_from_slice(&chunk[..read]);
        if let Some(end) = line.iter().position(|byte| *byte == b'\n') {
            return (end <= longest).then(|| String::from_utf8_lossy(&line[..end]).into_owned());
        }
        if line.len() > longest {
            return None;
        }
    }
}

fn loopback(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}
