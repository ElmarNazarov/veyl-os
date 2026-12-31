//! From the button and the movement of the mouse to the fingers on a touchpad.

/// Which way the fingers go when the mouse goes right, and when it goes down. The mouse
/// goes to what is there: the window or program on the right, the desktop below. niri uses
/// the natural direction for touchpads (image/files/usr/share/veyl/niri/config.kdl), in
/// which fingers push the picture away: to the left to see what is on the right. Without
/// `natural-scroll` there, both must be 1.
pub const FINGERS_WHEN_MOUSE_RIGHT: i32 = -1;
pub const FINGERS_WHEN_MOUSE_DOWN: i32 = -1;

/// A hand is never quite still while it presses. In steps of the sensor, 2.3 mm with 1000
/// dpi. On the touchpad this is 1.5 mm (`touchpad::RESOLUTION`); below 1.3 mm libinput
/// would take a short swipe for a tap with three fingers, which is a middle click.
const START: i32 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Move the fingers by this much, after putting them down if they are not.
    Move(i32, i32),
    /// Take the fingers off.
    Lift,
    /// The button was pressed without a movement.
    Press,
}

#[derive(Debug, Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Default)]
pub struct Gesture {
    held: bool,
    /// Movement before the axis is known.
    x: i32,
    y: i32,
    axis: Option<Axis>,
}

impl Gesture {
    pub fn button(&mut self, held: bool) -> Option<Step> {
        if held == self.held {
            return None;
        }
        let ended = std::mem::take(self);
        self.held = held;
        match (held, ended.axis) {
            (true, _) => None,
            (false, Some(_)) => Some(Step::Lift),
            (false, None) => Some(Step::Press),
        }
    }

    pub fn motion(&mut self, x: i32, y: i32) -> Option<Step> {
        if !self.held {
            return None;
        }
        self.x += x;
        self.y += y;
        if self.axis.is_none() {
            if self.x.abs().max(self.y.abs()) < START {
                return None;
            }
            self.axis = Some(if self.x.abs() > self.y.abs() {
                Axis::Horizontal
            } else {
                Axis::Vertical
            });
        }
        let (x, y) = (std::mem::take(&mut self.x), std::mem::take(&mut self.y));
        match self.axis? {
            Axis::Horizontal if x != 0 => Some(Step::Move(x * FINGERS_WHEN_MOUSE_RIGHT, 0)),
            Axis::Vertical if y != 0 => Some(Step::Move(0, y * FINGERS_WHEN_MOUSE_DOWN)),
            _ => None,
        }
    }

    /// The mouse is gone, and with it the end of the press.
    pub fn cancel(&mut self) -> Option<Step> {
        std::mem::take(self).axis.map(|_| Step::Lift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_keeps_its_first_axis() {
        let mut gesture = Gesture::default();
        assert_eq!(gesture.motion(500, 0), None);
        assert_eq!(gesture.button(true), None);
        assert_eq!(gesture.motion(50, 10), None);
        // Nothing of the movement is lost.
        assert_eq!(
            gesture.motion(50, 10),
            Some(Step::Move(100 * FINGERS_WHEN_MOUSE_RIGHT, 0))
        );
        assert_eq!(
            gesture.motion(5, 300),
            Some(Step::Move(5 * FINGERS_WHEN_MOUSE_RIGHT, 0))
        );
        assert_eq!(gesture.motion(0, 300), None);
        assert_eq!(gesture.button(false), Some(Step::Lift));

        gesture.button(true);
        assert_eq!(
            gesture.motion(20, -90),
            Some(Step::Move(0, -90 * FINGERS_WHEN_MOUSE_DOWN))
        );
        assert_eq!(gesture.cancel(), Some(Step::Lift));
        assert_eq!(gesture.button(false), None);
    }

    #[test]
    fn a_still_hand_only_presses() {
        let mut gesture = Gesture::default();
        gesture.button(true);
        assert_eq!(gesture.motion(3, -2), None);
        assert_eq!(gesture.button(false), Some(Step::Press));
        gesture.button(true);
        assert_eq!(gesture.cancel(), None);
    }
}
