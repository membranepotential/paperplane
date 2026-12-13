//! What the player does on the 3D view and with the keys in one frame,
//! read from egui once at the start of the frame ([`Controls::read`]). The
//! rest of the screen sees only this record, never egui's input.

use egui::{Event, Key, PointerButton, Pos2, Rect, TouchPhase, Ui, Vec2};

use super::ThrowTab;
use crate::screen::{Projection, ScreenFrame};

/// What the player does on the 3D view and with the keys in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Controls {
    /// The free part of the view.
    pub(super) view: Rect,
    /// How the world appears in the window: where the plane and its arrow
    /// are on screen (D117, D118).
    pub(super) projection: Projection,
    /// The main button or a finger went down on the view in this frame,
    /// here. Also when it came up again within the frame, as a tap does on
    /// a device that draws slowly.
    pub(super) pressed: Option<Pos2>,
    /// Where the pointer is or last was, also beside the view.
    pub(super) pointer: Option<Pos2>,
    /// The main button or a finger is down, and went down on the view.
    pub(super) held: bool,
    /// A button of the pointer or a finger is down, anywhere.
    pub(super) down: bool,
    /// The main button or a finger came up in this frame.
    pub(super) released: bool,
    /// Escape, the right mouse button, a touch the system took away, or a
    /// second finger.
    pub(super) cancelled: bool,
    /// The pointer left the window.
    pub(super) gone: bool,
    /// The window does not have the focus.
    pub(super) unfocused: bool,
    /// A press on the view that came up again without moving: a click, or
    /// a tap of a finger.
    pub(super) clicked: bool,
    /// How the player turns, zooms or moves the view in this frame.
    pub(super) steer: Steer,
    pub(super) space: KeyHold,
    /// Presses of the arrow keys: to the right, and up.
    pub(super) nudge: (i32, i32),
    /// Shift is held: a drag sideways scrubs the flight (D119).
    pub(super) shift: bool,
}

/// How the player turns, zooms and moves the view in one frame (D91,
/// request 86). Every part is nothing when the player does not do it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Steer {
    /// A drag on the view with the main button or one finger, in points.
    /// It counts once egui calls it a drag: a click with a shaky hand on the
    /// plane skips the flight and leaves the camera with it. It turns the
    /// view unless it holds the plane or the arrow (D117), or scrubs the
    /// flight (D119): [`Steer::turn`].
    pub(super) primary: Vec2,
    /// A drag on the view with the right button, in points. It turns the
    /// view in every phase, also while the plane is aimed.
    pub(super) secondary: Vec2,
    /// The wheel over the view, in points; up moves closer.
    pub(super) scroll: f32,
    /// A zoom gesture: two fingers, a pinch on a touchpad, or the wheel
    /// with the control key. Below 1 the fingers came together.
    pub(super) zoom: f32,
    /// Two fingers on the view moved by this many points.
    pub(super) pan: Vec2,
}

impl Default for Steer {
    fn default() -> Self {
        Steer { primary: Vec2::ZERO, secondary: Vec2::ZERO, scroll: 0.0, zoom: 1.0, pan: Vec2::ZERO }
    }
}

impl Steer {
    /// The drag that turns the view: the right button's, and the main
    /// button's if `primary_turns`, which it does not while it holds the
    /// plane or the arrow, or scrubs.
    pub(super) fn turn(&self, primary_turns: bool) -> Vec2 {
        self.secondary + if primary_turns { self.primary } else { Vec2::ZERO }
    }

    /// Whether this frame changes the view, with the main button turning it
    /// or not.
    pub(super) fn changes(&self, primary_turns: bool) -> bool {
        self.turn(primary_turns) != Vec2::ZERO || self.scroll != 0.0 || self.zoom != 1.0 || self.pan != Vec2::ZERO
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct KeyHold {
    /// The key went down in this frame. A key that is held repeats; a
    /// repeat is not a press.
    pub(super) pressed: bool,
    pub(super) down: bool,
    pub(super) released: bool,
}

impl Controls {
    /// These controls without what a press on the view starts: the press
    /// and the click. For the moment in which the screen takes no press
    /// (`Session::takes_presses`).
    pub(super) fn without_presses(self) -> Controls {
        Controls { pressed: None, clicked: false, ..self }
    }

    pub(super) fn read(ui: &Ui, frame: &ScreenFrame<'_, ThrowTab>) -> Controls {
        let response = &frame.view.response;
        // Asked before `ui.input`: each of these reads egui's state itself.
        let on_view = response.is_pointer_button_down_on();
        let (hovered, clicked) = (response.hovered(), response.clicked());
        let dragged = response.dragged_by(PointerButton::Primary);
        let turned = response.dragged_by(PointerButton::Secondary);
        // A key belongs to the control that has the focus, such as a slider
        // the player reached with the tab key.
        let keys_free = response.has_focus() || ui.memory(|memory| memory.focused().is_none());
        let touches = ui.ctx().multi_touch().filter(|touch| touch.num_touches >= 2);
        ui.input(|input| {
            let pointer = &input.pointer;
            let any = |wanted: fn(&Event) -> bool| input.events.iter().any(wanted);
            let taken_away = any(|event| matches!(event, Event::Touch { phase: TouchPhase::Cancel, .. }));
            let space = any(|event| matches!(event, Event::Key { key: Key::Space, pressed: true, repeat: false, .. }));
            let presses = |key: Key| if keys_free { input.num_presses(key) as i32 } else { 0 };
            // Two fingers zoom and move the view; one finger or a button
            // turns it; the wheel zooms. In the frame of a press the
            // pointer may jump there from elsewhere, as a finger does: that
            // jump is no drag.
            let moved = if pointer.any_pressed() { Vec2::ZERO } else { pointer.delta() };
            let steer = match touches {
                Some(touch) if on_view || dragged => {
                    Steer { zoom: touch.zoom_delta, pan: touch.translation_delta, ..Steer::default() }
                }
                Some(_) => Steer::default(),
                None => Steer {
                    primary: if dragged { moved } else { Vec2::ZERO },
                    secondary: if turned { moved } else { Vec2::ZERO },
                    scroll: if hovered { input.smooth_scroll_delta.y } else { 0.0 },
                    zoom: if hovered { input.zoom_delta() } else { 1.0 },
                    pan: Vec2::ZERO,
                },
            };
            Controls {
                view: frame.view.rect,
                projection: frame.view.projection,
                pressed: pointer.interact_pos().filter(|_| pointer.primary_pressed() && (on_view || clicked)),
                pointer: pointer.interact_pos(),
                held: on_view && pointer.primary_down(),
                down: pointer.any_down(),
                released: pointer.primary_released(),
                cancelled: input.key_pressed(Key::Escape)
                    || pointer.button_pressed(PointerButton::Secondary)
                    || taken_away
                    || touches.is_some(),
                gone: any(|event| matches!(event, Event::PointerGone)),
                unfocused: !input.focused || any(|event| matches!(event, Event::WindowFocused(false))),
                clicked,
                steer,
                space: KeyHold {
                    pressed: keys_free && space,
                    down: input.key_down(Key::Space),
                    released: input.key_released(Key::Space),
                },
                nudge: (
                    presses(Key::ArrowRight) - presses(Key::ArrowLeft),
                    presses(Key::ArrowUp) - presses(Key::ArrowDown),
                ),
                shift: input.modifiers.shift,
            }
        })
    }
}
