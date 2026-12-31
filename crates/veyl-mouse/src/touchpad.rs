//! A touchpad that exists only in the kernel. niri follows its swipes like those of real
//! fingers: smoothly and with inertia.

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode as Abs, AttributeSet, BusType, EventType, InputEvent, InputId,
    KeyCode, PropType, UinputAbsSetup,
};
use std::io;

/// Steps per millimetre. More makes a swipe need a longer way of the hand: niri changes
/// the desktop after 26 mm on the touchpad, which are 39 mm for a mouse with 1000 dpi.
/// Fewer make libinput drop fast movements, because it takes more than 20 mm between two
/// events for an error of the touchpad.
const RESOLUTION: i32 = 60;

/// Sideways niri wants a way four times as long, 103 mm for the width of the screen. This
/// makes it shorter for the hand; the full four would be too fast for libinput.
const SIDEWAYS: i32 = 2;

/// The fingers start in the middle and can go this far, 25 cm.
const REACH: i32 = 250 * RESOLUTION;

/// Between the two fingers.
const GAP: i32 = 15 * RESOLUTION;

pub struct Touchpad {
    device: VirtualDevice,
    /// Where the fingers are, if they are down.
    at: Option<(i32, i32)>,
    touch: i32,
}

impl Touchpad {
    pub fn new() -> io::Result<Self> {
        let keys = [
            KeyCode::BTN_LEFT,
            KeyCode::BTN_RIGHT,
            KeyCode::BTN_TOUCH,
            KeyCode::BTN_TOOL_FINGER,
            KeyCode::BTN_TOOL_DOUBLETAP,
            KeyCode::BTN_TOOL_TRIPLETAP,
        ];
        let place = AbsInfo::new(0, -REACH, REACH, 0, 0, RESOLUTION);
        // Two places for three fingers, as many real touchpads have. libinput then takes
        // three fingers for a swipe at once and does not first wait to see a pinch.
        let slots = AbsInfo::new(0, 0, 1, 0, 0, 0);
        let touches = AbsInfo::new(0, 0, 0xffff, 0, 0, 0);
        let mut builder = VirtualDevice::builder()?
            .name("Veyl mouse gestures")
            .input_id(InputId::new(BusType::BUS_VIRTUAL, 0, 0, 1))
            .with_properties(&AttributeSet::from_iter([PropType::POINTER]))?
            .with_keys(&AttributeSet::from_iter(keys))?;
        for (axis, info) in [
            (Abs::ABS_X, place),
            (Abs::ABS_Y, place),
            (Abs::ABS_MT_SLOT, slots),
            (Abs::ABS_MT_TRACKING_ID, touches),
            (Abs::ABS_MT_POSITION_X, place),
            (Abs::ABS_MT_POSITION_Y, place),
        ] {
            builder = builder.with_absolute_axis(&UinputAbsSetup::new(axis, info))?;
        }
        Ok(Self {
            device: builder.build()?,
            at: None,
            touch: 0,
        })
    }

    pub fn swipe(&mut self, x: i32, y: i32) -> io::Result<()> {
        let (old_x, old_y) = match self.at {
            Some(at) => at,
            None => {
                let mut down = Vec::new();
                for slot in 0..2 {
                    self.touch = (self.touch + 1) & 0xffff;
                    down.push(abs(Abs::ABS_MT_SLOT, slot));
                    down.push(abs(Abs::ABS_MT_TRACKING_ID, self.touch));
                }
                down.extend([
                    key(KeyCode::BTN_TOUCH, 1),
                    key(KeyCode::BTN_TOOL_TRIPLETAP, 1),
                ]);
                self.place(down, 0, 0)?;
                (0, 0)
            }
        };
        let x = (old_x + x * SIDEWAYS).clamp(GAP - REACH, REACH - GAP);
        let y = (old_y + y).clamp(GAP - REACH, REACH - GAP);
        self.place(Vec::new(), x, y)
    }

    fn place(&mut self, mut events: Vec<InputEvent>, x: i32, y: i32) -> io::Result<()> {
        for (slot, x) in [(0, x - GAP / 2), (1, x + GAP / 2)] {
            events.extend([
                abs(Abs::ABS_MT_SLOT, slot),
                abs(Abs::ABS_MT_POSITION_X, x),
                abs(Abs::ABS_MT_POSITION_Y, y),
            ]);
        }
        events.extend([abs(Abs::ABS_X, x - GAP / 2), abs(Abs::ABS_Y, y)]);
        self.device.emit(&events)?;
        self.at = Some((x, y));
        Ok(())
    }

    pub fn lift(&mut self) -> io::Result<()> {
        if self.at.take().is_none() {
            return Ok(());
        }
        self.device.emit(&[
            abs(Abs::ABS_MT_SLOT, 0),
            abs(Abs::ABS_MT_TRACKING_ID, -1),
            abs(Abs::ABS_MT_SLOT, 1),
            abs(Abs::ABS_MT_TRACKING_ID, -1),
            key(KeyCode::BTN_TOUCH, 0),
            key(KeyCode::BTN_TOOL_TRIPLETAP, 0),
        ])
    }
}

fn abs(axis: Abs, value: i32) -> InputEvent {
    InputEvent::new(EventType::ABSOLUTE.0, axis.0, value)
}

fn key(key: KeyCode, value: i32) -> InputEvent {
    InputEvent::new(EventType::KEY.0, key.0, value)
}
