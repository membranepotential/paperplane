//! What the keys and the pointer ask of the Fold step in one frame. The
//! Shape step reads them the same way.

use egui::{Key, Modifiers, Ui};

use crate::fold_stage::gesture::PointerInput;
use crate::fold_stage::pattern_view::PatternView;
use crate::fold_stage::propose::Kind;
use crate::fold_stage::{FoldTool, Way, tools};
use crate::screen::ViewInput;

/// What the keys ask for in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keys {
    pub walk: Option<Way>,
    /// The arrow key pressed, which also makes `walk`: the open list of
    /// moves goes through its columns with it.
    pub arrow: Option<Key>,
    pub cancel: bool,
    pub commit: bool,
    /// A tool's key, 1 to 5 (row 96, D112).
    pub tool: Option<FoldTool>,
    /// A kind's key: V, M or C.
    pub kind: Option<Kind>,
    /// T: the list of moves of the line that waits.
    pub moves: bool,
    /// B: "Bend a corner", in the Shape step.
    pub bend: bool,
}

/// True if `key` went down with `modifiers` in this frame. A key that is
/// held down repeats, and a repeat is no press: it would walk through all
/// steps or undo everything. The key is taken from the frame's input, so
/// that no widget acts on it as well.
pub fn pressed_anew(input: &mut egui::InputState, modifiers: Modifiers, key: Key) -> bool {
    let anew = input.events.iter().any(|event| {
        matches!(event, egui::Event::Key { key: this, pressed: true, repeat: false, modifiers: held, .. }
            if *this == key && held.matches_logically(modifiers))
    });
    input.consume_key(modifiers, key);
    anew
}

impl Keys {
    /// The keys of the Fold and the Shape step in this frame, with the
    /// crease pattern shown as `pattern`. While it lies large over the view,
    /// Escape closes it, and no other key of the step acts on what it
    /// hides, such as Enter on a line that waits (row 100). Undo, redo and
    /// Ctrl+S are not the step's: they act, and the pattern shows what undo
    /// and redo change (D88).
    pub fn read(ui: &Ui, pattern: PatternView) -> Keys {
        let keys = Keys::of_the_step(ui);
        match pattern {
            PatternView::InPanel => keys,
            PatternView::Large { .. } => Keys { cancel: keys.cancel, ..Keys::default() },
        }
    }

    fn of_the_step(ui: &Ui) -> Keys {
        // A control the player clicked or tabbed to keeps the keys: the
        // arrows move a slider or the cursor in a field, Enter ends the
        // field. Escape takes the focus away first (egui does), so the next
        // Escape cancels the line.
        if ui.memory(|memory| memory.focused().is_some()) {
            return Keys::default();
        }
        ui.input_mut(|input| {
            let mut pressed = |key: Key| pressed_anew(input, Modifiers::NONE, key);
            let keys = [Key::ArrowLeft, Key::ArrowUp, Key::ArrowRight, Key::ArrowDown];
            let arrows = keys.map(&mut pressed);
            let arrow = keys.into_iter().zip(arrows).find_map(|(key, pressed)| pressed.then_some(key));
            let back = arrows[0] | arrows[1];
            let forward = arrows[2] | arrows[3];
            let walk = match (back, forward) {
                (true, false) => Some(Way::Back),
                (false, true) => Some(Way::Forward),
                _ => None,
            };
            let tool = FoldTool::ALL.into_iter().find(|&tool| pressed(tools::tool_key(tool)));
            let kind = Kind::ALL.into_iter().find(|&kind| pressed(tools::kind_key(kind)));
            let moves = pressed(tools::MOVES_KEY);
            let bend = pressed(tools::BEND_KEY);
            Keys { walk, arrow, cancel: pressed(Key::Escape), commit: pressed(Key::Enter), tool, kind, moves, bend }
        })
    }
}

/// What the pointer did on the 3D view in this frame.
pub fn read_pointer(ui: &Ui, view: &ViewInput) -> PointerInput {
    // Asked before `ui.input`: each of these reads egui's state itself.
    let on_view = view.response.is_pointer_button_down_on();
    let clicked = view.response.clicked();
    let fingers = ui.ctx().multi_touch().map_or(0, |touch| touch.num_touches);
    ui.input(|input| {
        let pointer = &input.pointer;
        // Two fingers move and zoom the view; they fold nothing.
        let one_pointer = fingers < 2;
        // A pointer that leaves the window while it is down, a touch the
        // system takes away and a window that loses the keyboard end the
        // drag without a line: the player did not let go on purpose.
        let lost = input.events.iter().any(|event| match event {
            egui::Event::PointerGone => pointer.primary_down(),
            egui::Event::WindowFocused(focused) => !focused,
            egui::Event::Touch { phase, .. } => *phase == egui::TouchPhase::Cancel,
            _ => false,
        });
        PointerInput {
            pressed: pointer
                .interact_pos()
                .filter(|_| one_pointer && pointer.primary_pressed() && (on_view || clicked)),
            held: pointer.interact_pos().filter(|_| one_pointer && on_view && pointer.primary_down()),
            released: pointer.primary_released(),
            cancelled: lost || !one_pointer,
            clicked: pointer.interact_pos().filter(|_| one_pointer && clicked),
        }
    })
}
