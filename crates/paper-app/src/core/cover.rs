//! What takes no input in a frame because a panel of the shell or a
//! dialog lies over it, and how the input is kept from what lies behind.

use std::collections::HashSet;

use egui::Ui;

use super::Core;
use crate::ui::registry;

impl Core {
    /// Whether a panel of the shell or its question is open: the menu, the
    /// About panel, the log panel or `Shell::asking`.
    pub(super) fn shell_panel_open(&self) -> bool {
        self.shell.menu_open || self.shell.about_open || self.log.open || self.shell.asking.is_some()
    }

    /// What takes no input in this frame (see [`Covered`]). The panels of
    /// the shell take all of it while one is open (the menu, the About
    /// panel, the question before the gallery replaces a plane), and until
    /// a press that was down while one was open has ended. A dialog of a
    /// screen, such as the fold screen's question before it discards later
    /// steps, takes the input of the shell's chrome around the screen.
    ///
    /// Why not leave it to egui: its dialogs are modal layers, but egui
    /// finds the control under the pointer at the start of a frame, from
    /// the controls of the frame before, and a layer that is new spends its
    /// first frame unseen, measuring itself. So a dialog opened in one frame
    /// blocks nothing until the third: a press in the frame after it opened
    /// reached the top bar behind it, and its release clicked there.
    pub(super) fn covered(&mut self, ctx: &egui::Context) -> Covered {
        let screen = self.shell_panel_open() || self.shell.panel_press;
        self.shell.panel_press = screen && ctx.input(|input| input.pointer.any_down());
        // The registry still holds the last frame's controls.
        Covered { screen, chrome: screen || self.controls.dialog_shown() }
    }
}
/// What takes no input in a frame, because a panel or a dialog lies over
/// it. See [`Core::covered`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Covered {
    /// The screen, and everything else behind the shell's panels.
    pub(super) screen: bool,
    /// The shell's chrome around the screen: the top bar and the warning
    /// line. Also behind a dialog the screen drew in the frame before; one
    /// it draws in this frame counts through [`chrome_free`].
    pub(super) chrome: bool,
}

/// Whether the shell's chrome around the screen (top bar, the sheet's grip
/// and tabs, the camera's gestures on the view) takes the player's input
/// in this frame: not while a panel of the shell or a dialog of the screen
/// covers it. A dialog the screen draws in this frame counts from that
/// frame on, so the shell asks after the screen ran and applies what the
/// chrome was told only then. Egui itself blocks nothing behind a new
/// dialog in its first two frames.
pub(super) fn chrome_free(ui: &Ui, covered: Covered) -> bool {
    !covered.chrome && !registry::dialog_recorded(ui.ctx())
}

/// The input that nothing behind the shell's panels sees while they take it
/// ([`Core::covered`]): every event of the frame, the keys that are down,
/// and the pointer.
///
/// A control clicks only on a release among the pointer's events, so
/// without them no control of the top bar or the screen clicks. A screen
/// also reads the keyboard and the pointer from `ui.input` without a
/// control, as the gallery does for its arrow keys and the throw screen for
/// Space; this takes those away too for the time the top bar and the screen
/// run, and gives them back to the panels, which are drawn after them. No
/// screen has to know that a panel exists.
pub(super) struct Withheld {
    events: Vec<egui::Event>,
    keys_down: HashSet<egui::Key>,
    pointer: egui::PointerState,
}

impl Withheld {
    pub(super) fn take(ctx: &egui::Context) -> Self {
        ctx.input_mut(|input| Withheld {
            events: std::mem::take(&mut input.events),
            keys_down: std::mem::take(&mut input.keys_down),
            pointer: std::mem::take(&mut input.pointer),
        })
    }

    /// Gives back what [`Withheld::take`] took, if it took anything.
    pub(super) fn give_back(withheld: Option<Self>, ctx: &egui::Context) {
        if let Some(Withheld { events, keys_down, pointer }) = withheld {
            ctx.input_mut(|input| {
                input.events = events;
                input.keys_down = keys_down;
                input.pointer = pointer;
            });
        }
    }
}
