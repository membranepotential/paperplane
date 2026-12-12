//! The shell's questions about the plane in work (D87): the name dialog
//! of the first "Save", of "Save as a copy" and of "Rename"; the question
//! before another plane replaces one with unsaved changes; the question
//! before the program quits with unsaved changes; and natively the list of
//! plane files "Open a file" offers.
//!
//! The shell asks one of them at a time: they share one slot,
//! `Shell::asking`, so that two cannot be open together, and what an answer
//! does is always about the question it answers.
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
use crate::storage::{FolderUse, Listed, NameProblem, PlaneId, StoreError};
use crate::ui::text;
use crate::ui::widgets::{self, Answer, NameQuestion, Named, Replies, Reply};

/// A question of the shell's own, while it asks. One at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Asking {
    /// A name, as the player types it, and what it is for.
    Name { naming: Naming, typed: String },
    /// Whether the plane the player chose replaces the plane in work, which
    /// has unsaved changes. Asked on the gallery (D86).
    Replace(OpenPlane),
    /// Whether to quit, though the plane in work has unsaved changes.
    Quit(Quitting),
    /// The plane files "Open a file" lists from the folder of plane files.
    File { files: Vec<Listed>, folder_use: FolderUse },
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

/// Where the question before quitting stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Quitting {
    /// The plane in work has unsaved changes. "Quit" keeps them first where
    /// Paperplane keeps the plane in work (D52), and quits only once they
    /// are written.
    Unsaved,
    /// Paperplane could not keep them, for this reason. Only a second
    /// answer, "Quit anyway", quits.
    NotKept(StoreError),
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
    /// Whether a question or a panel is open: the shell's own question, its
    /// menu, About or log panel, or a dialog of a screen (as the fold
    /// screen's question before it discards later steps). What would ask a
    /// question of its own does nothing until they are closed: in the first
    /// two frames of its question, egui would still let a press reach the
    /// panel behind it (finding 6 of the review R19).
    pub(super) fn panel_or_question_open(&self) -> bool {
        self.shell_panel_open() || self.controls.dialog_shown()
    }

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
            self.shell.asking = Some(Asking::Quit(Quitting::Unsaved));
        } else {
            self.shell.quits = true;
        }
        self.ctx.request_repaint();
    }

    /// The window's close button (D87). It quits as "Quit" in the menu
    /// does once its question is answered: it keeps the plane in work
    /// first, quits once that succeeded, and asks `quit-unkept` if it
    /// failed. Unsaved changes that are kept ask nothing: the window
    /// closes, and the plane in work opens again on the next start.
    ///
    /// A second close while `quit-unkept` is open is its "Cancel": a click
    /// on the close button is never taken as "Quit anyway".
    pub fn close_window(&mut self) {
        self.shell.asking = match self.shell.asking.take() {
            Some(Asking::Quit(Quitting::NotKept(_))) => {
                note::answered(&self.ctx, "quit-unkept", Answer::Cancel);
                None
            }
            _ => self.keep_and_quit(),
        };
        self.ctx.request_repaint();
    }

    /// Keeps the plane in work, then quits; if it cannot be kept, the
    /// question whether to quit without it. The quit question's "Quit" and
    /// the window's close button both end here.
    fn keep_and_quit(&mut self) -> Option<Asking> {
        // The dialog that follows says why, also of a failure the notice
        // told before.
        let _told = self.app.keep_now();
        match self.app.unkept() {
            None => {
                self.shell.quits = true;
                None
            }
            Some(error) => Some(Asking::Quit(Quitting::NotKept(error))),
        }
    }

    /// The shell's own question, while it asks. Drawn before anything
    /// reads the keys: Enter and Escape answer it.
    pub(super) fn ask(&mut self, ui: &mut Ui) {
        match &self.shell.asking {
            None => {}
            Some(Asking::Name { .. }) => self.ask_for_a_name(ui),
            Some(Asking::Replace(open)) => self.ask_to_replace(ui, *open),
            Some(Asking::Quit(quitting)) => self.ask_to_quit(ui, quitting.clone()),
            Some(Asking::File { .. }) => self.choose_file(ui),
        }
    }

    fn ask_for_a_name(&mut self, ui: &mut Ui) {
        let Some(Asking::Name { naming, typed }) = &mut self.shell.asking else { return };
        let naming = *naming;
        let library = self.app.library();
        // The name in the field as it is after this frame's typing: a name
        // that a key in the frame of Enter makes empty or taken is never
        // taken (finding 6 of the review R17).
        let check = |typed: &str| library.check_name(typed, naming.renaming()).map_err(words::name_problem);
        let (dialog, title, confirm) = naming.words();
        let problems = NameProblem::ALL.map(words::name_problem);
        let question = NameQuestion {
            title,
            check: &check,
            problems: &problems,
            max_chars: MAX_NAME_CHARS,
            confirm,
            cancel: words::CANCEL,
        };
        let Some(named) = widgets::name_dialog(ui, dialog, typed, question) else { return };
        note::answered(ui.ctx(), dialog, named.answer());
        self.shell.asking = None;
        if let Named::Confirm(name) = named {
            self.named(naming, name);
        }
        ui.ctx().request_repaint();
    }

    /// The question before quitting. "Quit" keeps the plane in work first,
    /// as closing the window does (`close_window`), and quits only once
    /// that succeeded, so that the question's sentence holds; if keeping
    /// fails, it says why and quits only on a second answer.
    fn ask_to_quit(&mut self, ui: &mut Ui, quitting: Quitting) {
        let name = self.app.name();
        let (dialog, question, confirm) = match &quitting {
            Quitting::Unsaved => ("quit", text::quit_question(&name, self.app.keeps_work()), text::QUIT_CONFIRM),
            Quitting::NotKept(error) => {
                ("quit-unkept", words::quit_unkept(&name, error, &self.keeping.place), text::QUIT_ANYWAY)
            }
        };
        let Some(answer) = widgets::confirm_dialog(ui, dialog, &question, confirm, words::CANCEL) else { return };
        note::answered(ui.ctx(), dialog, answer);
        self.shell.asking = match (answer, quitting) {
            (Answer::Cancel, _) => None,
            (Answer::Confirm, Quitting::Unsaved) => self.keep_and_quit(),
            (Answer::Confirm, Quitting::NotKept(_)) => {
                self.shell.quits = true;
                None
            }
        };
        ui.ctx().request_repaint();
    }

    /// The question before the gallery replaces a plane with unsaved
    /// changes by `open`: "Open" replaces it, "Save mine first" saves it
    /// and then opens the other, "Keep mine" changes nothing.
    fn ask_to_replace(&mut self, ui: &mut Ui, open: OpenPlane) {
        let chosen = match open.item {
            Item::Gallery(origin) => text::origin_name(origin).to_owned(),
            Item::Shelf(id) => self.shelf_name(id).to_string(),
        };
        let question = text::replace_plane(&self.app.name(), &chosen, self.app.unsaved_changes());
        let replies =
            Replies { confirm: text::OPEN, cancel: text::KEEP_MINE, other: Some(("save", text::SAVE_MINE_FIRST)) };
        let Some(reply) = widgets::question_dialog(ui, "replace-plane", &question, replies) else { return };
        note::answered(ui.ctx(), "replace-plane", reply);
        self.shell.asking = None;
        match reply {
            Reply::Confirm => self.replace(open),
            Reply::Other => self.save_then_open(open),
            Reply::Cancel => {}
        }
        ui.ctx().request_repaint();
    }

    /// The plane the player chose to open, as its page shows it: at once
    /// where nothing is lost, after the question where the plane in work
    /// has unsaved changes. The question is the gallery's: it opens the
    /// gallery if a step is open, as for a file dropped onto the window.
    pub(super) fn replace_or_ask(&mut self, open: OpenPlane) {
        if !self.app.unsaved() {
            self.replace(open);
            return;
        }
        if self.app.step().is_some() {
            self.app.open_gallery();
        }
        self.shell.asking = Some(Asking::Replace(open));
        self.ctx.request_repaint();
    }
}
