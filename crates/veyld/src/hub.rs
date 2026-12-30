//! Events: one bounded ring shared by all subscribers.
//!
//! A subscriber holds only a position in the ring. One that falls behind the
//! oldest kept event is lost and must reconnect, so it costs no memory and
//! never slows the daemon.

use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;
use veyl_proto::{Event, MAX_MESSAGE_BYTES, PROTOCOL_VERSION};

const MAX_EVENTS: usize = 4096;
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct Hub(Arc<Inner>);

struct Inner {
    ring: Mutex<Ring>,
    last: watch::Sender<u64>,
    subscribers: AtomicUsize,
}

struct Ring {
    last: u64,
    lines: VecDeque<Arc<str>>,
    bytes: usize,
}

impl Ring {
    /// Events after this one can still be read.
    fn floor(&self) -> u64 {
        self.last - self.lines.len() as u64
    }
}

pub enum Next {
    Line(Arc<str>),
    UpToDate,
    Lost,
}

pub struct Subscription {
    hub: Hub,
    cursor: u64,
    changed: watch::Receiver<u64>,
}

impl Hub {
    /// `base` is higher than any number an earlier process used, so an old
    /// `after_seq` is recognised and answered with a resync.
    pub fn new(base: u64) -> Self {
        Self(Arc::new(Inner {
            ring: Mutex::new(Ring {
                last: base,
                lines: VecDeque::new(),
                bytes: 0,
            }),
            last: watch::Sender::new(base),
            subscribers: AtomicUsize::new(0),
        }))
    }

    fn ring(&self) -> MutexGuard<'_, Ring> {
        self.0.ring.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn emit(&self, kind: &str, payload: impl Serialize) {
        let payload = match serde_json::to_value(payload) {
            Ok(payload) => payload,
            Err(e) => return tracing::error!(kind, "cannot encode an event: {e}"),
        };
        let mut ring = self.ring();
        let event = Event {
            v: PROTOCOL_VERSION,
            seq: ring.last + 1,
            kind: kind.into(),
            payload,
        };
        let mut line = serde_json::to_string(&event).expect("JSON values always serialise");
        line.push('\n');
        if line.len() > MAX_MESSAGE_BYTES {
            // Sources cut their texts, so this is a bug and not a condition.
            return tracing::error!(kind, bytes = line.len(), "an event is too long");
        }
        ring.last += 1;
        ring.bytes += line.len();
        ring.lines.push_back(line.into());
        while ring.lines.len() > MAX_EVENTS || ring.bytes > MAX_BYTES {
            let dropped = ring.lines.pop_front().map_or(0, |l| l.len());
            ring.bytes -= dropped;
        }
        let last = ring.last;
        drop(ring);
        self.0.last.send_replace(last);
    }

    pub fn seq(&self) -> u64 {
        self.ring().last
    }

    pub fn has_subscribers(&self) -> bool {
        self.0.subscribers.load(Ordering::SeqCst) > 0
    }

    /// Returns the subscription, the current number and whether the client
    /// missed events it can no longer get.
    pub fn subscribe(&self, after: Option<u64>) -> (Subscription, u64, bool) {
        self.0.subscribers.fetch_add(1, Ordering::SeqCst);
        let changed = self.0.last.subscribe();
        let ring = self.ring();
        let known = after.filter(|after| (ring.floor()..=ring.last).contains(after));
        let subscription = Subscription {
            hub: self.clone(),
            cursor: known.unwrap_or(ring.last),
            changed,
        };
        (subscription, ring.last, after.is_some() && known.is_none())
    }
}

impl Subscription {
    fn poll(&mut self) -> Next {
        let ring = self.hub.ring();
        if self.cursor == ring.last {
            return Next::UpToDate;
        }
        let Some(index) = self.cursor.checked_sub(ring.floor()) else {
            return Next::Lost;
        };
        let line = ring.lines[index as usize].clone();
        drop(ring);
        self.cursor += 1;
        Next::Line(line)
    }

    /// The next event, or `None` once this subscriber is too far behind.
    pub async fn next(&mut self) -> Option<Arc<str>> {
        loop {
            match self.poll() {
                Next::Line(line) => return Some(line),
                Next::Lost => return None,
                // `self.hub` keeps the sender alive.
                Next::UpToDate => {
                    let _ = self.changed.changed().await;
                }
            }
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.hub.0.subscribers.fetch_sub(1, Ordering::SeqCst);
    }
}
