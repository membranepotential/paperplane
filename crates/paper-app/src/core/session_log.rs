//! The session log in the shell's own panels (D65): the menu entry
//! "Session log" and its panel, the line of the About panel, and the notice
//! of the first session that keeps one. The core keeps no log itself: the
//! shell says where its journal goes, and the core tells the player.

use egui::Ui;

use super::Core;
use crate::journal::SessionLog;
use crate::journal::text;
use crate::ui::registry::TestId;
use crate::ui::widgets;

/// Seconds the notice of the first session shows, unless dismissed.
const NOTICE_SECONDS: f64 = 20.0;

/// What the shell's panels show of the session log.
#[derive(Debug, Clone, Default)]
pub(super) struct LogShown {
    pub log: SessionLog,
    /// The panel of the menu entry is open.
    pub open: bool,
    /// Seconds the notice of the first session still shows.
    pub notice_left: Option<f64>,
    /// The player asked in this frame for the folder or the download.
    pub hand_over: bool,
}

impl LogShown {
    /// Counts down the notice of the first session.
    pub fn before_frame(&mut self, passed: f64) {
        if let Some(left) = &mut self.notice_left {
            *left -= passed;
            if *left <= 0.0 {
                self.notice_left = None;
            }
        }
    }
}

impl Core {
    /// Tells the core where the session log is kept, for the menu entry
    /// "Session log" and the About panel. With `tell`, the log is new on
    /// this machine or in this tab, and the notice strip says so for a
    /// while.
    pub fn set_session_log(&mut self, log: SessionLog, tell: bool) {
        let notice_left = (tell && log != SessionLog::Off).then_some(NOTICE_SECONDS);
        self.log = LogShown { log, open: false, notice_left, hand_over: false };
        self.ctx.request_repaint();
    }

    pub fn session_log(&self) -> &SessionLog {
        &self.log.log
    }

    /// The menu entry "Session log", if a log is kept. Returns whether it
    /// was chosen.
    pub(super) fn session_log_item(&self, ui: &mut Ui) -> bool {
        self.log.log != SessionLog::Off
            && widgets::menu_item(ui, TestId::new("menu-session-log"), text::MENU_ENTRY, false, true).clicked()
    }

    /// The panel of the menu entry: where the log is, what it holds, how to
    /// switch it off, and a button that shows the folder or downloads it.
    pub(super) fn session_log_panel(&mut self, ui: &mut Ui) {
        if !self.log.open {
            return;
        }
        let log = self.log.log.clone();
        let mut hand_over = false;
        let closed = widgets::info_dialog(ui, "session-log", text::TITLE, crate::ui::text::CLOSE, |ui| {
            widgets::paragraph(ui, &text::where_kept(&log));
            widgets::paragraph(ui, text::WHAT);
            widgets::note(ui, &text::how_off(&log));
            if let Some(label) = text::hand_over(&log) {
                hand_over = widgets::secondary_button(ui, TestId::new("session-log-hand-over"), label, true).clicked();
            }
        });
        self.log.hand_over |= hand_over;
        if closed {
            self.log.open = false;
        }
        if closed || hand_over {
            ui.ctx().request_repaint();
        }
    }
}
