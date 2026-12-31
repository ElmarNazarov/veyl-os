//! HID++ 2.0, the protocol of Logitech mice, as far as the gesture button needs it.
//!
//! Checked against the Linux kernel (hid-logitech-hidpp.c, hid-logitech-dj.c), Solaar
//! (hidpp20.py, notifications.py) and logiops (ReprogControls). Nothing here is kept by
//! the mouse: the diversion ends when the mouse is turned off.

use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};

const SHORT: u8 = 0x10;
const LONG: u8 = 0x11;
/// Marks our requests. The kernel uses 1, events have 0.
const SOFTWARE: u8 = 0x0d;
/// The device itself: a receiver, or a mouse without one.
const SELF: u8 = 0xff;

const ROOT: u8 = 0;
const CONTROLS: u16 = 0x1b04;
const WIRELESS: u16 = 0x1d4b;
const GESTURE_BUTTON: u16 = 0x00c3;

// Abilities of a control, bytes 4 and 8 of getCidInfo.
const CAN_DIVERT: u8 = 0x20;
const CAN_RAW_XY: u8 = 0x01;
// setCidReporting: temporary diversion 0x01 and raw XY 0x10, each with its "change" bit.
const DIVERT: u8 = 0x33;
const RELEASE: u8 = 0x22;

const PATIENCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Button(bool),
    Motion(i32, i32),
    /// The mouse went to sleep or out of reach.
    Lost,
}

#[derive(Debug, Clone, Copy)]
struct Report {
    short: bool,
    device: u8,
    feature: u8,
    /// Function or event in the upper half, software in the lower one.
    function: u8,
    params: [u8; 16],
}

impl Report {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let short = match (bytes.first()?, bytes.len()) {
            (&SHORT, 7..) => true,
            (&LONG, 20..) => false,
            _ => return None,
        };
        let mut params = [0; 16];
        let given = &bytes[4..if short { 7 } else { 20 }];
        params[..given.len()].copy_from_slice(given);
        Some(Self {
            short,
            device: bytes[1],
            feature: bytes[2],
            function: bytes[3],
            params,
        })
    }

    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.params[at], self.params[at + 1]])
    }
}

#[derive(Debug)]
enum Failure {
    /// The device cannot be used any more.
    Io(io::Error),
    /// No answer.
    Silent,
    /// An error of HID++ 1.0: from a receiver, also for a mouse that it cannot reach.
    Receiver(u8),
    /// An error of HID++ 2.0, from the mouse.
    Mouse,
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A mouse with a gesture button that reports to us.
struct Mouse {
    device: u8,
    controls: u8,
    version: u8,
    wireless: Option<u8>,
    held: bool,
    /// The next movement report is not one, see `event`.
    skip: bool,
}

/// One hidraw device: a mouse, or a receiver with up to six.
pub struct Node {
    file: File,
    mice: Vec<Mouse>,
    /// Came while waiting for an answer.
    waiting: VecDeque<Report>,
}

impl Node {
    /// `file` must be non-blocking. `None` if this is neither a receiver nor a mouse with
    /// a gesture button.
    pub fn open(file: File) -> io::Result<Option<Self>> {
        let mut node = Self {
            file,
            mice: Vec::new(),
            waiting: VecDeque::new(),
        };
        match node.connect(SELF) {
            Ok(()) => return Ok((!node.mice.is_empty()).then_some(node)),
            Err(Failure::Receiver(_)) => {}
            Err(Failure::Io(e)) => return Err(e),
            Err(Failure::Silent | Failure::Mouse) => return Ok(None),
        }
        node.ask_for_connections()?;
        for device in 1..=6 {
            node.reconnect(device)?;
        }
        Ok(Some(node))
    }

    pub fn has_mouse(&self) -> bool {
        !self.mice.is_empty()
    }

    /// The next event that is already there.
    pub fn next(&mut self) -> io::Result<Option<Event>> {
        loop {
            let report = match self.waiting.pop_front() {
                Some(report) => report,
                None => match self.read()? {
                    Some(report) => report,
                    None => return Ok(None),
                },
            };
            if let Some(event) = self.event(report)? {
                return Ok(Some(event));
            }
        }
    }

    /// Gives the button back to the mouse.
    pub fn release(&mut self) {
        for mouse in std::mem::take(&mut self.mice) {
            let _ = self.divert(mouse.device, mouse.controls, RELEASE);
        }
    }

    fn event(&mut self, report: Report) -> io::Result<Option<Event>> {
        const UNPAIRED: u8 = 0x40;
        const CONNECTION: u8 = 0x41;
        const NO_LINK: u8 = 0x40;
        if report.short {
            let linked = report.feature == CONNECTION && report.params[0] & NO_LINK == 0;
            if linked {
                self.reconnect(report.device)?;
            } else if matches!(report.feature, UNPAIRED | CONNECTION) {
                self.mice.retain(|mouse| mouse.device != report.device);
            } else {
                return Ok(None);
            }
            return Ok(Some(Event::Lost));
        }
        let Some(mouse) = self.mice.iter_mut().find(|m| same(m.device, report.device)) else {
            return Ok(None);
        };
        if mouse.wireless == Some(report.feature) && report.function == 0 {
            // It was off or asleep and has forgotten the diversion.
            let device = mouse.device;
            self.reconnect(device)?;
            return Ok(Some(Event::Lost));
        }
        if report.feature != mouse.controls {
            return Ok(None);
        }
        Ok(match report.function {
            0x00 => {
                let held = (0..8)
                    .step_by(2)
                    .any(|at| report.word(at) == GESTURE_BUTTON);
                // Solaar found that the MX Master 3S begins with a strange movement.
                mouse.skip = held && !mouse.held && mouse.version >= 5;
                mouse.held = held;
                Some(Event::Button(held))
            }
            0x10 if std::mem::take(&mut mouse.skip) => None,
            0x10 => Some(Event::Motion(
                i32::from(report.word(0) as i16),
                i32::from(report.word(2) as i16),
            )),
            _ => None,
        })
    }

    /// A device that is absent, asleep or something else is no failure.
    fn reconnect(&mut self, device: u8) -> io::Result<()> {
        match self.connect(device) {
            Err(Failure::Io(e)) => Err(e),
            _ => Ok(()),
        }
    }

    fn connect(&mut self, device: u8) -> Result<(), Failure> {
        const UNREACHABLE: u8 = 0x04;
        const BUSY: u8 = 0x07;
        const NO_RESOURCE: u8 = 0x09;
        self.mice.retain(|mouse| mouse.device != device);
        // Just after waking, a mouse may miss the first requests.
        for _ in 0..4 {
            match self.set_up(device) {
                Err(Failure::Silent) => {}
                Err(Failure::Receiver(UNREACHABLE | BUSY | NO_RESOURCE)) => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Ok(mouse) => {
                    self.mice.extend(mouse);
                    return Ok(());
                }
                Err(failure) => return Err(failure),
            }
        }
        Err(Failure::Silent)
    }

    fn set_up(&mut self, device: u8) -> Result<Option<Mouse>, Failure> {
        let Some((controls, version)) = self.feature(device, CONTROLS)? else {
            return Ok(None);
        };
        let count = self.request(device, controls, 0, &[])?.params[0];
        for index in 0..count {
            let info = self.request(device, controls, 1, &[index])?;
            if info.word(0) != GESTURE_BUTTON {
                continue;
            }
            if info.params[4] & CAN_DIVERT == 0 || info.params[8] & CAN_RAW_XY == 0 {
                return Ok(None);
            }
            let wireless = self.feature(device, WIRELESS)?.map(|(index, _)| index);
            self.divert(device, controls, DIVERT)?;
            return Ok(Some(Mouse {
                device,
                controls,
                version,
                wireless,
                held: false,
                skip: false,
            }));
        }
        Ok(None)
    }

    fn divert(&mut self, device: u8, controls: u8, flags: u8) -> Result<(), Failure> {
        let [high, low] = GESTURE_BUTTON.to_be_bytes();
        // The two zeros keep what the button does otherwise.
        self.request(device, controls, 3, &[high, low, flags, 0, 0])?;
        Ok(())
    }

    /// Index and version of a feature, which differ between mice.
    fn feature(&mut self, device: u8, id: u16) -> Result<Option<(u8, u8)>, Failure> {
        let answer = self.request(device, ROOT, 0, &id.to_be_bytes())?.params;
        Ok((answer[0] != 0).then_some((answer[0], answer[2])))
    }

    /// Lets the receiver tell when a mouse wakes up. The kernel sends the same to the
    /// receivers that it knows; they forget it without power.
    fn ask_for_connections(&mut self) -> io::Result<()> {
        self.write(&[SHORT, SELF, 0x80, 0x00, 0x00, 0x09, 0x00])
    }

    fn request(
        &mut self,
        device: u8,
        feature: u8,
        function: u8,
        params: &[u8],
    ) -> Result<Report, Failure> {
        let function = function << 4 | SOFTWARE;
        let mut bytes = [0; 20];
        bytes[..4].copy_from_slice(&[LONG, device, feature, function]);
        bytes[4..4 + params.len()].copy_from_slice(params);
        self.write(&bytes)?;
        let end = Instant::now() + PATIENCE;
        loop {
            while let Some(report) = self.read()? {
                let about = [report.function, report.params[0]] == [feature, function];
                if !same(device, report.device) {
                } else if (report.feature, report.function) == (feature, function) {
                    return Ok(report);
                } else if report.feature == 0x8f && about {
                    return Err(Failure::Receiver(report.params[1]));
                } else if report.feature == 0xff && about {
                    return Err(Failure::Mouse);
                }
                self.waiting.push_back(report);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Failure::Silent);
            }
            let timeout = PollTimeout::try_from(left).unwrap_or(PollTimeout::ZERO);
            match poll(
                &mut [PollFd::new(self.file.as_fd(), PollFlags::POLLIN)],
                timeout,
            ) {
                Ok(_) | Err(Errno::EINTR) => {}
                Err(e) => return Err(io::Error::from(e).into()),
            }
        }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)
    }

    /// The next HID++ report that is already there.
    fn read(&mut self) -> io::Result<Option<Report>> {
        let mut bytes = [0; 64];
        loop {
            match self.file.read(&mut bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    if let Some(report) = Report::parse(&bytes[..n]) {
                        return Ok(Some(report));
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

impl AsFd for Node {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}

/// Some mice answer over Bluetooth with 0 instead of 0xff.
fn same(asked: u8, answered: u8) -> bool {
    asked == answered || (asked == SELF && answered == 0)
}

/// Whether a HID report descriptor has the long HID++ report.
pub fn speaks_hidpp(descriptor: &[u8]) -> bool {
    const USAGE_PAGE: u8 = 0x04;
    const REPORT_ID: u8 = 0x84;
    let (mut rest, mut page) = (descriptor, 0);
    while let [prefix, after @ ..] = rest {
        let size = [0, 1, 2, 4][usize::from(prefix & 3)];
        let Some((data, next)) = after.split_at_checked(size) else {
            return false;
        };
        let value = data.iter().rev().fold(0, |v, b| v << 8 | u32::from(*b));
        match prefix & 0xfc {
            USAGE_PAGE => page = value,
            REPORT_ID if value == u32::from(LONG) && page >= 0xff00 => return true,
            _ => {}
        }
        rest = next;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixDatagram;
    use std::sync::{Arc, Mutex};

    /// A receiver with an MX Master 3S as number 2 and nothing else. Remembers the
    /// diversion of the button.
    fn receiver() -> (Node, UnixDatagram, Arc<Mutex<u8>>) {
        let (ours, theirs) = UnixDatagram::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let flags = Arc::new(Mutex::new(0));
        let (mouse, set) = (theirs.try_clone().unwrap(), flags.clone());
        std::thread::spawn(move || {
            let mut bytes = [0; 20];
            while mouse.recv(&mut bytes).is_ok_and(|n| n > 0) {
                let [report, device, feature, function, a, b, c, ..] = bytes;
                if report == SHORT {
                    continue;
                }
                if device != 2 {
                    let error = if device == SELF { 1 } else { 8 };
                    let answer = [SHORT, device, 0x8f, feature, function, error, 0];
                    mouse.send(&answer).unwrap();
                    continue;
                }
                let params: &[u8] = match (feature, function >> 4) {
                    (0, 0) if [a, b] == [0x1b, 0x04] => &[9, 0, 5],
                    (0, 0) if [a, b] == [0x1d, 0x4b] => &[4, 0, 0],
                    (9, 0) => &[2],
                    (9, 1) if a == 0 => &[0, 0x50, 0, 0x38, 0x01],
                    (9, 1) => &[0, 0xc3, 0, 0x9c, 0x31, 0, 2, 3, 1],
                    (9, 3) => {
                        *set.lock().unwrap() = c;
                        &[0, 0xc3]
                    }
                    _ => panic!("unexpected request {bytes:02x?}"),
                };
                let mut answer = [0; 20];
                answer[..4].copy_from_slice(&[LONG, 2, feature, function]);
                answer[4..4 + params.len()].copy_from_slice(params);
                mouse.send(&answer).unwrap();
            }
        });
        let node = Node::open(File::from(OwnedFd::from(ours)))
            .unwrap()
            .unwrap();
        (node, theirs, flags)
    }

    fn long(start: &[u8]) -> [u8; 20] {
        let mut bytes = [0; 20];
        bytes[..start.len()].copy_from_slice(start);
        bytes
    }

    #[test]
    fn a_mouse_behind_a_receiver_reports_its_button() {
        let (mut node, mouse, flags) = receiver();
        assert!(node.has_mouse());
        assert_eq!(*flags.lock().unwrap(), DIVERT);

        for report in [
            long(&[LONG, 2, 9, 0x00, 0, 0xc3]),
            long(&[LONG, 2, 9, 0x10, 0x7f, 0xff, 0, 0]),
            long(&[LONG, 2, 9, 0x10, 0xff, 0xfe, 0x01, 0x02]),
            long(&[LONG, 2, 9, 0x00]),
        ] {
            mouse.send(&report).unwrap();
        }
        assert_eq!(node.next().unwrap(), Some(Event::Button(true)));
        assert_eq!(node.next().unwrap(), Some(Event::Motion(-2, 258)));
        assert_eq!(node.next().unwrap(), Some(Event::Button(false)));
        assert_eq!(node.next().unwrap(), None);

        // It sleeps, wakes up and is set up again.
        mouse
            .send(&[SHORT, 2, 0x41, 0x10, 0x62, 0x34, 0xb0])
            .unwrap();
        assert_eq!(node.next().unwrap(), Some(Event::Lost));
        assert!(!node.has_mouse());
        *flags.lock().unwrap() = 0;
        mouse
            .send(&[SHORT, 2, 0x41, 0x10, 0x22, 0x34, 0xb0])
            .unwrap();
        assert_eq!(node.next().unwrap(), Some(Event::Lost));
        assert_eq!(*flags.lock().unwrap(), DIVERT);

        node.release();
        assert_eq!(*flags.lock().unwrap(), RELEASE);
    }

    #[test]
    fn only_the_vendor_report_counts() {
        let long = [
            0x06, 0x00, 0xff, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x11, 0x75, 0x08,
        ];
        let mouse = [0x05, 0x01, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x11];
        assert!(speaks_hidpp(&long));
        assert!(!speaks_hidpp(&mouse));
        assert!(!speaks_hidpp(&long[..8]));
    }
}
