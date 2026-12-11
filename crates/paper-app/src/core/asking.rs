//! The shell's questions about the plane in work (D87): the name dialog
//! of the first "Save", of "Save as a copy" and of "Rename"; the question
//! before another plane replaces one with unsaved changes; and the question
//! before the program quits with unsaved changes.
//!
//! What each answer does is decided here and carried out by the shell's
//! other parts: `saving` stores, `screens` opens.

use egui::Ui;

use super::Core;
use crate::gallery::Item;
use crate::journal::note;
use crate::screen::OpenPlane;
use crate::storage::format::MAX_NAME_CHARS;
use crate::storage::text as words;
use crate::storage::{NameProblem, PlaneId};
use crate::ui::text;
use crate::ui::widgets::{self, Answer, NameQuestion, Replies, Reply};

/// A question of the shell's own, while it asks. One at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Asking {
    /// A name, as the player types it, and what it is for.
    Name { naming: Naming, typed: String },
    /// Whether to quit, though the plane in work has unsaved changes.
    Quit,
}

/// What the name the shell asks for is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Naming {
    /// The first "Save" of the plane in work into My planes; `then` the
    /// plane the player chose to open after "Save mine first".
    Save { then: Option<OpenPlane> },
    /// "Save as a copy".
    Copy,
    /// "Rename" of a saved plane, from its page or from the menu.
    Rename(PlaneId),
}

impl Naming {
    /// The dialog's test name, title and button.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Naming::Save { .. } => ("save-plane", words::SAVE_TITLE, words::SAVE),
            Naming::Copy => ("copy-plane", words::COPY_TITLE, words::SAVE),
            Naming::Rename(_) => ("rename-plane", words::RENAME_TITLE, words::RENAME),
        }
    }

    /// The saved plane that may keep its own name.
    fn renaming(self) -> Option<PlaneId> {
        match self {
            Naming::Rename(id) => Some(id),
            Naming::Save { .. } | Naming::Copy => None,
        }
    }
}

impl Core {
    /// Opens the name dialog for `naming`, with a name filled in: a new
    /// plane's free name, or the saved plane's name.
    pub(super) fn ask_for_name(&mut self, naming: Naming) {
        let typed = match naming {
            Naming::Save { .. } | Naming::Copy => self.app.new_plane_name(),
            Naming::Rename(id) => self.shelf_name(id),
        };
        self.shell.asking = Some(Asking::Name { naming, typed: typed.to_string() });
        self.ctx.request_repaint();
    }

    /// "Quit Paperplane" in the menu: quits at once, or asks first while
    /// the plane in work has unsaved changes.
    pub(super) fn quit_or_ask(&mut self) {
        if self.app.unsaved() {
            self.shell.asking = Some(Asking::Quit);
        } else {
            self.shell.quits = true;
        }
        self.ctx.request_repaint();
    }

    /// The shell's own question, while it asks. Drawn before anything
    /// reads the keys: Enter and Escape answer it.
    pub(super) fn ask(&mut self, ui: &mut Ui) {
        match &mut self.shell.asking {
            None => {}
            Some(Asking::Quit) => self.ask_to_quit(ui),
            Some(Asking::Name { naming, typed }) => {
                let naming = *naming;
                let checked = self.app.library().check_name(typed, naming.renaming());
                let (dialog, title, confirm) = naming.words();
                let problems = NameProblem::ALL.map(words::name_problem);
                let question = NameQuestion {
                    title,
                    problem: checked.err().map(words::name_problem),
                    problems: &problems,
                    max_chars: MAX_NAME_CHARS,
                    confirm,
                    cancel: words::CANCEL,
                };
                let Some(answer) = widgets::name_dialog(ui, dialog, typed, question) else { return };
                note::answered(ui.ctx(), dialog, answer);
                // What the field holds now: a key typed in the frame of
                // the answer counts too.
                let checked = self.app.library().check_name(typed, naming.renaming());
                match (answer, checked) {
                    (Answer::Cancel, _) => self.shell.asking = None,
                    (Answer::Confirm, Ok(name)) => {
                        self.shell.asking = None;
                        self.named(naming, name);
                    }
                    // The dialog stays and says what is wrong.
                    (Answer::Confirm, Err(_)) => {}
                }
                ui.ctx().request_repaint();
            }
        }
    }

    fn ask_to_quit(&mut self, ui: &mut Ui) {
        let question = text::quit_question(&self.app.name(), self.app.keeps_work());
        let Some(answer) = widgets::confirm_dialog(ui, "quit", &question, text::QUIT_CONFIRM, words::CANCEL) else {
            return;
        };
        note::answered(ui.ctx(), "quit", answer);
        self.shell.asking = None;
        self.shell.quits = answer == Answer::Confirm;
        ui.ctx().request_repaint();
    }

    /// The question before the gallery replaces a plane with unsaved
    /// changes: "Open" replaces it, "Save mine first" saves it and then
    /// opens the other, "Keep mine" changes nothing.
    pub(super) fn ask_to_replace(&mut self, ui: &mut Ui) {
        let Some(open) = self.app.replacing() else { return };
        let chosen = match open.item {
            Item::Gallery(origin) => text::origin_name(origin).to_owned(),
            Item::Shelf(id) => self.shelf_name(id).to_string(),
        };
        let question = text::replace_plane(&self.app.name(), &chosen, self.app.unsaved_changes());
        let replies =
            Replies { confirm: text::OPEN, cancel: text::KEEP_MINE, other: Some(("save", text::SAVE_MINE_FIRST)) };
        let Some(reply) = widgets::question_dialog(ui, "replace-plane", &question, replies) else { return };
        note::answered(ui.ctx(), "replace-plane", reply);
        if let Some(open) = self.app.take_replacing() {
            match reply {
                Reply::Confirm => self.replace(open),
                Reply::Other => self.save_then_open(open),
                Reply::Cancel => {}
            }
        }
        ui.ctx().request_repaint();
    }

    /// The plane the player chose to open, as its page shows it: at once
    /// where nothing is lost, after the question where the plane in work
    /// has unsaved changes.
    pub(super) fn replace_or_ask(&mut self, open: OpenPlane) {
        if self.app.unsaved() { self.app.ask_to_replace(open) } else { self.replace(open) }
    }
}
