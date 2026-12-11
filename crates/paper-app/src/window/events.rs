//! What the window's events mean for egui: which ask for a frame, which
//! end every press, and the releases and cancels that end them.

use winit::event::{Touch, TouchPhase, WindowEvent};
use winit::window::Window;

/// Egui-winit's state for `window`, made at the first connection.
pub(super) fn new_egui_state(ctx: &egui::Context, window: &Window) -> egui_winit::State {
    let mut egui = egui_winit::State::new(
        ctx.clone(),
        egui::ViewportId::ROOT,
        window,
        Some(window.scale_factor() as f32),
        window.theme(),
        None,
    );
    // Egui-winit starts without the focus and waits for winit to say
    // otherwise. Winit said so while the GPU was still connecting, when
    // there was nobody to hear it: the browser focuses the canvas as it
    // creates it. Without this the program took itself for unfocused until
    // the player left the page and came back, and a throw by aim and hold
    // was called off one frame after the press.
    if window.has_focus() {
        let _ = egui.on_window_event(window, &WindowEvent::Focused(true));
    }
    egui
}

/// True for the window events egui-winit answers with "repaint" although
/// nothing the program draws can differ after them:
///
/// - `CursorEntered` says only that the pointer is over the window; where,
///   says the `CursorMoved` that follows, and that one asks for a frame.
/// - `TouchpadPressure` is how hard a finger presses a trackpad. Neither
///   egui-winit nor the program reads it, and a trackpad sends it in a
///   stream.
/// - `Occluded(true)` says the window is hidden: nobody sees a frame, and
///   the surface gives none. `Occluded(false)` asks for one.
/// - `CloseRequested` and `Destroyed` end the program.
///
/// Egui-winit itself asks for no frame after `Moved`, `AxisMotion`,
/// `ActivationTokenDone` and the pan, rotation and double-tap gestures.
pub(super) fn changes_nothing(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::CursorEntered { .. }
            | WindowEvent::TouchpadPressure { .. }
            | WindowEvent::Occluded(true)
            | WindowEvent::CloseRequested
            | WindowEvent::Destroyed
    )
}

/// Winit's name for a window event, for the record of who asked for a frame.
pub(super) fn event_name(event: &WindowEvent) -> &'static str {
    match event {
        WindowEvent::ActivationTokenDone { .. } => "ActivationTokenDone",
        WindowEvent::Resized(_) => "Resized",
        WindowEvent::Moved(_) => "Moved",
        WindowEvent::CloseRequested => "CloseRequested",
        WindowEvent::Destroyed => "Destroyed",
        WindowEvent::DroppedFile(_) => "DroppedFile",
        WindowEvent::HoveredFile(_) => "HoveredFile",
        WindowEvent::HoveredFileCancelled => "HoveredFileCancelled",
        WindowEvent::Focused(_) => "Focused",
        WindowEvent::KeyboardInput { .. } => "KeyboardInput",
        WindowEvent::ModifiersChanged(_) => "ModifiersChanged",
        WindowEvent::Ime(_) => "Ime",
        WindowEvent::CursorMoved { .. } => "CursorMoved",
        WindowEvent::CursorEntered { .. } => "CursorEntered",
        WindowEvent::CursorLeft { .. } => "CursorLeft",
        WindowEvent::MouseWheel { .. } => "MouseWheel",
        WindowEvent::MouseInput { .. } => "MouseInput",
        WindowEvent::PinchGesture { .. } => "PinchGesture",
        WindowEvent::PanGesture { .. } => "PanGesture",
        WindowEvent::DoubleTapGesture { .. } => "DoubleTapGesture",
        WindowEvent::RotationGesture { .. } => "RotationGesture",
        WindowEvent::TouchpadPressure { .. } => "TouchpadPressure",
        WindowEvent::AxisMotion { .. } => "AxisMotion",
        WindowEvent::Touch(_) => "Touch",
        WindowEvent::ScaleFactorChanged { .. } => "ScaleFactorChanged",
        WindowEvent::ThemeChanged(_) => "ThemeChanged",
        WindowEvent::Occluded(_) => "Occluded",
        WindowEvent::RedrawRequested => "RedrawRequested",
    }
}

/// No press outlives the window's focus. These window events end every
/// press, of each mouse button and each finger, because no release
/// follows them:
///
/// - The window loses the focus (in the browser: `blur`). The button goes
///   up in another window.
/// - The window is hidden (in the browser: the page is, `visibilitychange`).
/// - A touch is cancelled (`pointercancel`): the system took the touches,
///   for a gesture of its own.
/// - In the browser, the pointer leaves the canvas. The canvas keeps a
///   mouse press while the pointer is outside it (pointer capture), so a
///   pointer that leaves with a button down is a pen, or the page lost the
///   capture. Natively the window keeps the press, and a drag goes on
///   outside the window until the button goes up.
pub(super) fn ends_every_press(event: &WindowEvent) -> bool {
    match event {
        WindowEvent::Focused(false) | WindowEvent::Occluded(true) => true,
        WindowEvent::Touch(touch) => touch.phase == TouchPhase::Cancelled,
        WindowEvent::CursorLeft { .. } => cfg!(target_arch = "wasm32"),
        _ => false,
    }
}

/// Every mouse button egui knows.
const BUTTONS: [egui::PointerButton; 5] = [
    egui::PointerButton::Primary,
    egui::PointerButton::Secondary,
    egui::PointerButton::Middle,
    egui::PointerButton::Extra1,
    egui::PointerButton::Extra2,
];

/// The events that end every press whose release will never arrive (see
/// [`ends_every_press`]): each button egui holds down goes up, and the
/// pointer leaves. `at` is where a cancelled touch ended; its press goes
/// up there, also when egui has not seen it yet, since the touch came in
/// the same frame. Otherwise the buttons go up where egui last saw the
/// pointer.
pub(crate) fn release_events(ctx: &egui::Context, at: Option<egui::Pos2>) -> Vec<egui::Event> {
    let (held, last) = ctx.input(|input| {
        let pointer = &input.pointer;
        let held: Vec<_> = BUTTONS.into_iter().filter(|&button| pointer.button_down(button)).collect();
        // Once the pointer is gone, egui still knows where the press began.
        (held, pointer.latest_pos().or(pointer.press_origin()))
    });
    // A touch presses the pointer's primary button.
    let touch = at.map(|_| egui::PointerButton::Primary);
    let up = BUTTONS.into_iter().filter(|button| touch == Some(*button) || held.contains(button));
    let releases = at.or(last).into_iter().flat_map(|pos| {
        up.clone().map(move |button| egui::Event::PointerButton {
            pos,
            button,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        })
    });
    releases.chain([egui::Event::PointerGone]).collect()
}

/// The touches that are down, as winit last reported each. Egui keeps a
/// record of its own, which it does not show; the shell keeps this one to
/// cancel them when every press ends ([`ends_every_press`]).
#[derive(Debug, Default)]
pub(super) struct Touches(Vec<Touch>);

impl Touches {
    /// Follows a window event.
    pub(super) fn follow(&mut self, event: &WindowEvent) {
        let WindowEvent::Touch(touch) = event else { return };
        let known = self.0.iter().position(|down| (down.device_id, down.id) == (touch.device_id, touch.id));
        match (touch.phase, known) {
            (TouchPhase::Started, None) => self.0.push(*touch),
            (TouchPhase::Started | TouchPhase::Moved, Some(at)) => self.0[at] = *touch,
            (TouchPhase::Ended | TouchPhase::Cancelled, Some(at)) => {
                self.0.remove(at);
            }
            (TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled, None) => {}
        }
    }

    /// A cancel for each touch that is down, for egui-winit, which forgets
    /// the touch then. This record forgets them too.
    pub(super) fn cancel_all(&mut self) -> Vec<WindowEvent> {
        self.0.drain(..).map(|touch| WindowEvent::Touch(Touch { phase: TouchPhase::Cancelled, ..touch })).collect()
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
    use winit::dpi::{PhysicalPosition, PhysicalSize};
    use winit::event::{DeviceId, Touch, TouchPhase, WindowEvent};

    use super::{BUTTONS, Touches, changes_nothing, ends_every_press, event_name, release_events};

    /// A window event asks for a frame unless nothing drawn can differ
    /// after it. Input and everything about the surface always asks.
    #[test]
    fn only_window_events_that_change_nothing_ask_for_no_frame() {
        let device = DeviceId::dummy();
        let quiet = [
            WindowEvent::CursorEntered { device_id: device },
            WindowEvent::TouchpadPressure { device_id: device, pressure: 0.5, stage: 1 },
            WindowEvent::Occluded(true),
            WindowEvent::CloseRequested,
            WindowEvent::Destroyed,
        ];
        for event in &quiet {
            assert!(changes_nothing(event), "{}", event_name(event));
        }
        let asks = [
            WindowEvent::CursorMoved { device_id: device, position: PhysicalPosition::new(4.0, 5.0) },
            WindowEvent::CursorLeft { device_id: device },
            WindowEvent::Occluded(false),
            WindowEvent::Focused(true),
            WindowEvent::Focused(false),
            WindowEvent::Resized(PhysicalSize::new(640, 480)),
            WindowEvent::RedrawRequested,
        ];
        for event in &asks {
            assert!(!changes_nothing(event), "{}", event_name(event));
        }
        assert_eq!(event_name(&asks[0]), "CursorMoved");
    }

    fn pass(ctx: &egui::Context, events: Vec<Event>) {
        let mut output = ctx.run_pass(RawInput { events, ..Default::default() }, |_| {});
        // No renderer takes the font texture here.
        output.textures_delta.clear();
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn pressed_at(at: Pos2) -> egui::Context {
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(at), button(at, true)]);
        assert!(ctx.input(|input| input.pointer.primary_down()));
        ctx
    }

    /// For a cancelled touch egui-winit sends that the pointer is gone, and
    /// no release. Egui then keeps the button down, and the next pointer
    /// move drags whatever was pressed.
    #[test]
    fn a_pointer_that_only_leaves_stays_pressed_in_egui() {
        let ctx = pressed_at(Pos2::new(40.0, 50.0));
        pass(&ctx, vec![Event::PointerGone]);
        assert!(ctx.input(|input| input.pointer.primary_down()), "the reason the shell adds a release");
    }

    #[test]
    fn the_shells_events_end_the_press() {
        let (from, to) = (Pos2::new(40.0, 50.0), Pos2::new(90.0, 60.0));
        // A cancelled touch says where it ended.
        let ctx = pressed_at(from);
        let events = release_events(&ctx, Some(to));
        assert_eq!(events, [button(to, false), Event::PointerGone]);
        pass(&ctx, events.into_iter().chain([Event::PointerGone]).collect());
        assert!(!ctx.input(|input| input.pointer.any_down()));

        // A lost focus does not: the button goes up where egui saw the pointer.
        let ctx = pressed_at(from);
        let events = release_events(&ctx, None);
        assert_eq!(events, [button(from, false), Event::PointerGone]);
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));

        // Also after the pointer has left.
        let ctx = pressed_at(from);
        pass(&ctx, vec![Event::PointerGone]);
        pass(&ctx, release_events(&ctx, None));
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }

    #[test]
    fn nothing_is_released_that_was_not_pressed() {
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(Pos2::new(40.0, 50.0))]);
        assert_eq!(release_events(&ctx, None), [Event::PointerGone]);
    }

    /// Review R5: only the primary button went up, and egui kept the right
    /// or middle one down for good. A press held behind a panel then held
    /// back the input behind it.
    #[test]
    fn every_button_egui_holds_goes_up() {
        let at = Pos2::new(40.0, 50.0);
        let press = |button| Event::PointerButton { pos: at, button, pressed: true, modifiers: Modifiers::NONE };
        for button in BUTTONS {
            let ctx = egui::Context::default();
            pass(&ctx, vec![Event::PointerMoved(at), press(button)]);
            assert!(ctx.input(|input| input.pointer.button_down(button)), "{button:?}");
            pass(&ctx, release_events(&ctx, None));
            assert!(!ctx.input(|input| input.pointer.any_down()), "{button:?} goes up");
        }
        let ctx = egui::Context::default();
        pass(&ctx, vec![Event::PointerMoved(at), press(PointerButton::Secondary), press(PointerButton::Middle)]);
        let events = release_events(&ctx, None);
        assert_eq!(events.len(), 3, "two releases and the pointer leaves: {events:?}");
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }

    fn touch(id: u64, phase: TouchPhase, x: f64) -> WindowEvent {
        let location = PhysicalPosition::new(x, 10.0);
        WindowEvent::Touch(Touch { device_id: DeviceId::dummy(), phase, location, force: None, id })
    }

    /// The window events that end every press, as winit gives the ways a
    /// browser loses the pointer: `blur`, a hidden page, `pointercancel`,
    /// and a pointer that leaves the canvas.
    #[test]
    fn the_focus_a_hidden_window_or_a_cancelled_touch_ends_every_press() {
        let device = DeviceId::dummy();
        for event in [WindowEvent::Focused(false), WindowEvent::Occluded(true), touch(1, TouchPhase::Cancelled, 5.0)] {
            assert!(ends_every_press(&event), "{}", event_name(&event));
        }
        let pressing = [
            WindowEvent::Focused(true),
            WindowEvent::Occluded(false),
            touch(1, TouchPhase::Ended, 5.0),
            WindowEvent::CursorMoved { device_id: device, position: PhysicalPosition::new(4.0, 5.0) },
        ];
        for event in &pressing {
            assert!(!ends_every_press(event), "{}", event_name(event));
        }
        // Natively a drag goes on outside the window.
        let left = WindowEvent::CursorLeft { device_id: device };
        assert_eq!(ends_every_press(&left), cfg!(target_arch = "wasm32"));
    }

    /// Every touch that is down is cancelled, where winit last saw it;
    /// one that ended is not.
    #[test]
    fn the_touches_that_are_down_are_cancelled() {
        let mut touches = Touches::default();
        for event in [
            touch(1, TouchPhase::Started, 5.0),
            touch(2, TouchPhase::Started, 6.0),
            touch(3, TouchPhase::Started, 7.0),
            touch(1, TouchPhase::Moved, 8.0),
            touch(3, TouchPhase::Ended, 7.0),
            touch(4, TouchPhase::Moved, 9.0),
        ] {
            touches.follow(&event);
        }
        let cancelled: Vec<_> = touches
            .cancel_all()
            .into_iter()
            .map(|event| match event {
                WindowEvent::Touch(touch) => (touch.id, touch.phase, touch.location.x),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(cancelled, [(1, TouchPhase::Cancelled, 8.0), (2, TouchPhase::Cancelled, 6.0)]);
        assert!(touches.cancel_all().is_empty(), "cancelled once");
    }

    /// A cancelled touch releases its press even when egui has not seen
    /// the press yet, because both came in the same frame.
    #[test]
    fn a_cancelled_touch_ends_its_press_in_the_same_frame() {
        let ctx = egui::Context::default();
        let at = Pos2::new(40.0, 50.0);
        let mut events = vec![Event::PointerMoved(at), button(at, true)];
        events.extend(release_events(&ctx, Some(at)));
        pass(&ctx, events);
        assert!(!ctx.input(|input| input.pointer.any_down()));
    }
}
