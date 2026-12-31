//! Holding the gesture button of a Logitech mouse and moving the mouse is a swipe with
//! three fingers for niri: up and down between desktops, left and right inside one.
//! Pressing it alone opens or closes the overview.

mod desktop;
mod gesture;
mod hidpp;
mod touchpad;

use gesture::{Gesture, Step};
use hidpp::{Event, Node};
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::signal::{SigSet, Signal};
use nix::sys::signalfd::SignalFd;
use nix::sys::time::TimeSpec;
use nix::sys::timerfd::{ClockId, Expiration, TimerFd, TimerFlags, TimerSetTimeFlags};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::ExitCode;
use touchpad::Touchpad;

fn main() -> ExitCode {
    // veyld starts this service again when the setting changes.
    if !desktop::gestures_wanted() {
        return ExitCode::SUCCESS;
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("veyl-mouse stops: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut signals = SigSet::empty();
    signals.add(Signal::SIGTERM);
    signals.add(Signal::SIGINT);
    signals.thread_block()?;
    let stop = SignalFd::new(&signals)?;
    // A new device, or one that udev has just given to this user.
    let devices = Inotify::init(InitFlags::IN_CLOEXEC | InitFlags::IN_NONBLOCK)?;
    devices.add_watch("/dev", AddWatchFlags::IN_CREATE | AddWatchFlags::IN_ATTRIB)?;
    let wake = Wake::new()?;

    let mut mice = Mice::default();
    mice.look();
    loop {
        mice.work()?;
        let mut waiting = vec![
            PollFd::new(stop.as_fd(), PollFlags::POLLIN),
            PollFd::new(devices.as_fd(), PollFlags::POLLIN),
            PollFd::new(wake.0.as_fd(), PollFlags::POLLIN),
        ];
        waiting.extend(
            mice.nodes
                .values()
                .map(|node| PollFd::new(node.as_fd(), PollFlags::POLLIN)),
        );
        match poll(&mut waiting, PollTimeout::NONE) {
            Ok(_) | Err(Errno::EINTR) => {}
            Err(e) => return Err(e.into()),
        }
        let ready = |at: usize| waiting[at].any().unwrap_or(false);
        let (stopped, changed, woken) = (ready(0), ready(1), ready(2));
        if stopped {
            mice.stop();
            return Ok(());
        }
        if woken {
            // A receiver or mouse may have lost its power meanwhile.
            wake.arm()?;
            mice.forget();
            mice.look();
        }
        if changed {
            let new = devices.read_events().unwrap_or_default();
            let hidraw = |name: &OsStr| name.as_encoded_bytes().starts_with(b"hidraw");
            if new.iter().any(|e| e.name.as_deref().is_some_and(hidraw)) {
                mice.look();
            }
        }
    }
}

/// Tells when the computer wakes up: the kernel then cancels timers that depend on the
/// clock, as it does when the clock is set.
struct Wake(TimerFd);

impl Wake {
    fn new() -> io::Result<Self> {
        let flags = TimerFlags::TFD_CLOEXEC | TimerFlags::TFD_NONBLOCK;
        let wake = Self(TimerFd::new(ClockId::CLOCK_REALTIME, flags)?);
        wake.arm()?;
        Ok(wake)
    }

    fn arm(&self) -> io::Result<()> {
        let never = Expiration::OneShot(TimeSpec::new(i64::from(u32::MAX) * 2, 0));
        let flags =
            TimerSetTimeFlags::TFD_TIMER_ABSTIME | TimerSetTimeFlags::TFD_TIMER_CANCEL_ON_SET;
        match self.0.set(never, flags) {
            // Setting a cancelled timer works and reports the cancellation.
            Ok(()) | Err(Errno::ECANCELED) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Default)]
struct Mice {
    /// By the name of the hidraw device.
    nodes: BTreeMap<String, Node>,
    gesture: Gesture,
    /// Only with a mouse that needs it.
    touchpad: Option<Touchpad>,
}

impl Mice {
    /// Opens the devices that are new. Those that this user may not open yet come again
    /// when udev has changed their rights.
    fn look(&mut self) {
        for entry in fs::read_dir("/sys/class/hidraw")
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if self.nodes.contains_key(&name) || !is_logitech(&entry.path().join("device")) {
                continue;
            }
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(nix::libc::O_NONBLOCK)
                .open(Path::new("/dev").join(&name));
            match file.and_then(Node::open) {
                Ok(Some(node)) => {
                    eprintln!("{name}: watching");
                    self.nodes.insert(name, node);
                }
                Ok(None) => eprintln!("{name}: no gesture button"),
                // Before udev has seen the device.
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {}
                Err(e) => eprintln!("{name}: {e}"),
            }
        }
    }

    /// Handles everything that the mice have said.
    fn work(&mut self) -> io::Result<()> {
        let mut steps = Vec::new();
        let gesture = &mut self.gesture;
        self.nodes.retain(|name, node| {
            loop {
                match node.next() {
                    Ok(None) => return true,
                    Ok(Some(Event::Button(held))) => steps.extend(gesture.button(held)),
                    Ok(Some(Event::Motion(x, y))) => steps.extend(gesture.motion(x, y)),
                    Ok(Some(Event::Lost)) => steps.extend(gesture.cancel()),
                    Err(e) => {
                        eprintln!("{name}: gone ({e})");
                        steps.extend(gesture.cancel());
                        return false;
                    }
                }
            }
        });
        if self.touchpad.is_none() && self.nodes.values().any(Node::has_mouse) {
            self.touchpad = Some(Touchpad::new()?);
        }
        if let Some(touchpad) = &mut self.touchpad {
            for step in steps {
                match step {
                    Step::Move(x, y) => touchpad.swipe(x, y)?,
                    Step::Lift => touchpad.lift()?,
                    Step::Press => desktop::toggle_overview(),
                }
            }
        }
        if self.nodes.is_empty() {
            self.touchpad = None;
        }
        Ok(())
    }

    fn forget(&mut self) {
        self.nodes.clear();
        if let (Some(_), Some(touchpad)) = (self.gesture.cancel(), &mut self.touchpad) {
            let _ = touchpad.lift();
        }
    }

    fn stop(&mut self) {
        self.nodes.values_mut().for_each(Node::release);
        self.forget();
    }
}

/// `device` is the HID device, whose folder is named like 0003:046D:C548.0007.
fn is_logitech(device: &Path) -> bool {
    let Ok(folder) = device.canonicalize() else {
        return false;
    };
    let is_hid = |path: &Path| {
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or("");
        name.split(':').count() == 3 && name.contains('.')
    };
    let logitech = folder
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.split(':').nth(1) == Some("046D"));
    // For the mice behind a Unifying receiver the kernel adds devices of their own. The
    // receiver itself already tells everything.
    let behind_receiver = folder.parent().is_some_and(is_hid);
    logitech
        && !behind_receiver
        && fs::read(folder.join("report_descriptor")).is_ok_and(|d| hidpp::speaks_hidpp(&d))
}
