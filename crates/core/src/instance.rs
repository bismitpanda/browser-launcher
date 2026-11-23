#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::error::Error;
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};
use std::{fs, thread};

use tempfile::NamedTempFile;

use crate::launch::Link;
use crate::locate::Directories;

const CLAIM_FILE: &str = "instance.port";

const SHOW: &str = "show";

const OPEN: &str = "open ";

const REFUSED: &str = "refused ";

const REPLY: &str = "browser-launcher holds the window";

const REPLY_WAIT: Duration = Duration::from_secs(1);

const LONGEST_REPLY: usize = 256;

const LONGEST_REQUEST: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Show,
    Open(Link),
    Refused(Refusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotALink,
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
    #[error("The folder {} cannot be created for the launcher's files", path.display())]
    LauncherDirUncreatable {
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

#[derive(Debug, Default)]
pub struct Requests {
    waiting: Mutex<(VecDeque<Request>, Option<Waker>)>,
}

impl Request {
    #[must_use]
    pub fn for_link(text: &str) -> Option<Self> {
        text.parse().ok().map(Self::Open)
    }

    fn line(&self) -> String {
        match self {
            Self::Show => SHOW.to_owned(),
            Self::Open(link) => format!("{OPEN}{}", link.as_str()),
            Self::Refused(refusal) => format!("{REFUSED}{}", refusal.word()),
        }
    }

    fn handed(&self) -> String {
        let line = self.line();
        if line.len() <= LONGEST_REQUEST {
            line
        } else {
            Self::Refused(Refusal::TooLong).line()
        }
    }

    fn read(line: &str) -> Option<Self> {
        if line == SHOW {
            return Some(Self::Show);
        }
        if let Some(word) = line.strip_prefix(REFUSED) {
            return Refusal::EVERY
                .into_iter()
                .find(|refusal| refusal.word() == word)
                .map(Self::Refused);
        }
        line.strip_prefix(OPEN).and_then(Self::for_link)
    }
}

impl Refusal {
    const EVERY: [Self; 2] = [Self::NotALink, Self::TooLong];

    const fn word(self) -> &'static str {
        match self {
            Self::NotALink => "not-a-link",
            Self::TooLong => "too-long",
        }
    }
}

impl Requests {
    pub fn push(&self, request: Request) {
        let waker = {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.0.push_back(request);
            waiting.1.take()
        };
        waker.into_iter().for_each(Waker::wake);
    }

    pub fn take(&self) -> Option<Request> {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .pop_front()
    }

    pub fn poll_next(&self, cx: &Context<'_>) -> Poll<Request> {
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

pub fn claim(
    directories: &impl Directories,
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
    if named_port(&file).is_some_and(|port| answered(port, request)) {
        return Claim::Answered;
    }
    hold(&launcher_dir, file, answer).map_or_else(Claim::Unclaimed, Claim::Holding)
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
        if named_port(&self.file) == Some(self.port) {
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

fn named_port(file: &Path) -> Option<u16> {
    fs::read_to_string(file).ok()?.trim().parse().ok()
}

fn answered(port: u16, request: &Request) -> bool {
    let reached = TcpStream::connect_timeout(&loopback(port), REPLY_WAIT).and_then(|stream| {
        writeln!(&stream, "{}", request.handed())?;
        Ok(stream)
    });
    reached.is_ok_and(|stream| read_line(&stream, LONGEST_REPLY).as_deref() == Some(REPLY))
}

fn hold(
    launcher_dir: &Path,
    file: PathBuf,
    answer: impl Fn(Request) + Send + Sync + 'static,
) -> Result<Holder, ClaimError> {
    fs::create_dir_all(launcher_dir).map_err(|source| ClaimError::LauncherDirUncreatable {
        path: launcher_dir.to_path_buf(),
        source,
    })?;
    let listener =
        TcpListener::bind(loopback(0)).map_err(|source| ClaimError::Socket { source })?;
    let port = listener
        .local_addr()
        .map_err(|source| ClaimError::Socket { source })?
        .port();
    write_whole(launcher_dir, &file, port).map_err(|source| ClaimError::Unwritable {
        path: file.clone(),
        source,
    })?;
    let answering = Arc::new(Mutex::new(true));
    let listening = Arc::clone(&answering);
    thread::Builder::new()
        .name("instance".to_owned())
        .spawn(move || listen(&listener, &listening, &Arc::new(answer)))
        .map_err(|source| ClaimError::Thread { source })?;
    Ok(Holder {
        file,
        port,
        answering,
    })
}

fn write_whole(launcher_dir: &Path, file: &Path, port: u16) -> io::Result<()> {
    let mut written = NamedTempFile::new_in(launcher_dir)?;
    writeln!(written, "{port}")?;
    written.persist(file).map_err(|failure| failure.error)?;
    Ok(())
}

fn listen(
    listener: &TcpListener,
    answering: &Arc<Mutex<bool>>,
    answer: &Arc<impl Fn(Request) + Send + Sync + 'static>,
) {
    for stream in listener.incoming().flatten() {
        let (answering, answer) = (Arc::clone(answering), Arc::clone(answer));
        thread::Builder::new()
            .name("instance request".to_owned())
            .spawn(move || serve(&stream, &answering, &*answer))
            .ok();
    }
}

fn serve(stream: &TcpStream, answering: &Mutex<bool>, answer: &impl Fn(Request)) {
    let Some(request) = read_line(stream, LONGEST_REQUEST)
        .as_deref()
        .and_then(Request::read)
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
