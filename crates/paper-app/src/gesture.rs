//! Turns pointer input into camera moves. Mouse and touch go through the same
//! rules, so nothing needs a keyboard or a right click: one pointer dragging
//! orbits, two pointers pinching zoom.

use glam::DVec2;

/// Which pointer an event belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerId {
    Mouse,
    Touch(u64),
}

/// What the camera should do after a pointer moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraMove {
    /// Drag by this many physical pixels, `y` down.
    Orbit(DVec2),
    /// Multiply the camera distance by this factor.
    Zoom(f64),
}

/// The pointers that are pressed, in the order they went down.
#[derive(Debug, Default)]
pub struct Gestures {
    pressed: Vec<(PointerId, DVec2)>,
}

impl Gestures {
    pub fn press(&mut self, id: PointerId, at: DVec2) {
        self.release(id);
        self.pressed.push((id, at));
    }

    pub fn release(&mut self, id: PointerId) {
        self.pressed.retain(|(pressed, _)| *pressed != id);
    }

    /// Records a move and returns the camera move it causes, if any. Moves of
    /// pointers that are not pressed cause nothing.
    pub fn move_to(&mut self, id: PointerId, at: DVec2) -> Option<CameraMove> {
        let index = self.pressed.iter().position(|(pressed, _)| *pressed == id)?;
        let before = self.pressed[index].1;
        let pinch_before = self.pinch_span();
        self.pressed[index].1 = at;
        match (self.pressed.len(), pinch_before, self.pinch_span()) {
            (1, _, _) => Some(CameraMove::Orbit(at - before)),
            // Only the first two pointers pinch; a third finger is ignored.
            (_, Some(old), Some(new)) if index < 2 && new > 0.0 => Some(CameraMove::Zoom(old / new)),
            _ => None,
        }
    }

    /// Distance between the first two pressed pointers.
    fn pinch_span(&self) -> Option<f64> {
        match self.pressed.as_slice() {
            [(_, a), (_, b), ..] => Some(a.distance(*b)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pointer_drags_to_orbit() {
        let mut gestures = Gestures::default();
        assert_eq!(gestures.move_to(PointerId::Mouse, DVec2::new(5.0, 5.0)), None, "hovering does nothing");
        gestures.press(PointerId::Mouse, DVec2::new(10.0, 20.0));
        assert_eq!(
            gestures.move_to(PointerId::Mouse, DVec2::new(13.0, 16.0)),
            Some(CameraMove::Orbit(DVec2::new(3.0, -4.0)))
        );
        gestures.release(PointerId::Mouse);
        assert_eq!(gestures.move_to(PointerId::Mouse, DVec2::new(20.0, 20.0)), None);
    }

    #[test]
    fn spreading_two_fingers_zooms_in() {
        let mut gestures = Gestures::default();
        gestures.press(PointerId::Touch(1), DVec2::new(100.0, 100.0));
        gestures.press(PointerId::Touch(2), DVec2::new(200.0, 100.0));
        let zoom = gestures.move_to(PointerId::Touch(2), DVec2::new(300.0, 100.0));
        assert_eq!(zoom, Some(CameraMove::Zoom(0.5)), "twice the span halves the distance");
    }

    #[test]
    fn lifting_one_finger_of_a_pinch_returns_to_orbiting() {
        let mut gestures = Gestures::default();
        gestures.press(PointerId::Touch(1), DVec2::ZERO);
        gestures.press(PointerId::Touch(2), DVec2::X * 100.0);
        gestures.release(PointerId::Touch(1));
        assert_eq!(
            gestures.move_to(PointerId::Touch(2), DVec2::new(110.0, 0.0)),
            Some(CameraMove::Orbit(DVec2::X * 10.0))
        );
    }
}
