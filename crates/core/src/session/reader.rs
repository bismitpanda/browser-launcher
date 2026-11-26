use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use crate::session::{Answered, Read};

#[derive(Default)]
pub struct Reader {
    inbox: Mutex<(VecDeque<Answered>, Option<Waker>)>,
    arrived: Condvar,
}

impl Reader {
    pub fn ask(self: &Arc<Self>, reads: Vec<Read>) {
        for read in reads {
            let held = Arc::new(Mutex::new(Some(read)));
            let (reader, taken) = (Arc::clone(self), Arc::clone(&held));
            let spawned = thread::Builder::new()
                .name("reading".to_owned())
                .spawn(move || {
                    if let Some(read) = take(&taken) {
                        reader.put(read.answer());
                    }
                });
            if spawned.is_err()
                && let Some(read) = take(&held)
            {
                self.put(read.answer());
            }
        }
    }

    pub fn wait(&self) -> Answered {
        let mut inbox = self.inbox.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(answered) = inbox.0.pop_front() {
                return answered;
            }
            inbox = self
                .arrived
                .wait(inbox)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn wait_for(&self, at_most: Duration) -> Option<Answered> {
        let mut inbox = self.inbox.lock().unwrap_or_else(PoisonError::into_inner);
        if inbox.0.is_empty() {
            inbox = self
                .arrived
                .wait_timeout(inbox, at_most)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        inbox.0.pop_front()
    }

    pub fn take(&self) -> Option<Answered> {
        self.inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .pop_front()
    }

    pub fn poll_next(&self, cx: &Context<'_>) -> Poll<Answered> {
        let mut inbox = self.inbox.lock().unwrap_or_else(PoisonError::into_inner);
        inbox.0.pop_front().map_or_else(
            || {
                inbox.1 = Some(cx.waker().clone());
                Poll::Pending
            },
            Poll::Ready,
        )
    }

    fn put(&self, answered: Answered) {
        let waker = {
            let mut inbox = self.inbox.lock().unwrap_or_else(PoisonError::into_inner);
            inbox.0.push_back(answered);
            inbox.1.take()
        };
        self.arrived.notify_all();
        waker.into_iter().for_each(Waker::wake);
    }
}

fn take(held: &Mutex<Option<Read>>) -> Option<Read> {
    held.lock().unwrap_or_else(PoisonError::into_inner).take()
}
