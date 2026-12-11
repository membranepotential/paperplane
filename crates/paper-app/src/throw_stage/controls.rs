//! What the player does on the 3D view and with the keys in one frame,
//! read from egui once at the start of the frame ([`Controls::read`]). The
//! rest of the screen sees only this record, never egui's input.

use egui::{Event, Key, PointerButton, Pos2, Rect, TouchPhase, Ui, Vec2};

use super::ThrowTab;
use crate::screen::ScreenFrame;

/// What the player does on the 3D view and with the keys in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Controls {
    /// The free part of the view.
    pub(super) view: Rect,
    /// Where the pointer moved to in this frame, over the view with no
    /// button down. A pointer that rests does not aim, so the arrow keys
    /// can.
    pub(super) hover: Option<Pos2>,
    /// The main button or a finger went down on the view in this frame,
    /// here. Also when it came up again within the frame, as a tap does on
    /// a device that draws slowly.
    pub(super) pressed: Option<Pos2>,
    /// Where the pointer is or last was, also beside the view.
    pub(super) pointer: Option<Pos2>,
    /// The main button or a finger is down, and went down on the view.
    pub(super) held: bool,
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
    /// The player turns, zooms or moves the view itself: a drag, the
    /// wheel, a zoom gesture or two fingers.
    pub(super) steers: bool,
    pub(super) space: KeyHold,
    /// Presses of the arrow keys: to the right, and up.
    pub(super) nudge: (i32, i32),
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
    pub(super) fn read(ui: &Ui, frame: &ScreenFrame<'_, ThrowTab>) -> Controls {
        let response = &frame.view.response;
        // Asked before `ui.input`: each of these reads egui's state itself.
        let on_view = response.is_pointer_button_down_on();
        let (hovered, hover, clicked) = (response.hovered(), response.hover_pos(), response.clicked());
        let dragged = response.dragged_by(PointerButton::Primary);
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
            // What the shell's orbit camera takes as a turn, a zoom or a
            // move (`navigate` in `core/scene.rs`). A drag counts only once egui calls
            // it a drag: a click with a shaky hand skips the flight and
            // leaves the camera with the plane.
            let steers = match touches {
                Some(_) => on_view || dragged,
                None => {
                    (dragged && pointer.delta() != Vec2::ZERO)
                        || (hovered && (input.smooth_scroll_delta.y != 0.0 || input.zoom_delta() != 1.0))
                }
            };
            Controls {
                view: frame.view.rect,
                hover: hover.filter(|_| !pointer.any_down() && pointer.delta() != Vec2::ZERO),
                pressed: pointer.interact_pos().filter(|_| pointer.primary_pressed() && (on_view || clicked)),
                pointer: pointer.interact_pos(),
                held: on_view && pointer.primary_down(),
                released: pointer.primary_released(),
                cancelled: input.key_pressed(Key::Escape)
                    || pointer.button_pressed(PointerButton::Secondary)
                    || taken_away
                    || touches.is_some(),
                gone: any(|event| matches!(event, Event::PointerGone)),
                unfocused: !input.focused || any(|event| matches!(event, Event::WindowFocused(false))),
                clicked,
                steers,
                space: KeyHold {
                    pressed: keys_free && space,
                    down: input.key_down(Key::Space),
                    released: input.key_released(Key::Space),
                },
                nudge: (
                    presses(Key::ArrowRight) - presses(Key::ArrowLeft),
                    presses(Key::ArrowUp) - presses(Key::ArrowDown),
                ),
            }
        })
    }
}
