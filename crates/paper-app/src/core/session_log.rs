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
    /// The log could not write something: what the player reads of it.
    pub incomplete: Option<String>,
    /// The panel of the menu entry is open.
    pub open: bool,
    /// Seconds the notice still shows: of the first session, or that the
    /// log is incomplete.
    pub notice_left: Option<f64>,
    /// The player asked in this frame for the folder or the download.
    pub hand_over: bool,
}

impl LogShown {
    /// The sentence of the notice: the log is incomplete, or new here.
    pub fn notice_text(&self) -> &str {
        self.incomplete.as_deref().unwrap_or_else(|| text::first_notice(&self.log))
    }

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
        let kept = matches!(log, SessionLog::Folder { .. } | SessionLog::Browser);
        let notice_left = (tell && kept).then_some(NOTICE_SECONDS);
        self.log = LogShown { log, incomplete: None, open: false, notice_left, hand_over: false };
        self.ctx.request_repaint();
    }

    pub fn session_log(&self) -> &SessionLog {
        &self.log.log
    }

    /// The session log could not write something, `what`: the notice strip
    /// says so for a while, and the menu entry and its panel from now on.
    pub fn session_log_incomplete(&mut self, what: &str) {
        self.log.incomplete = Some(text::incomplete(what));
        self.log.notice_left = Some(NOTICE_SECONDS);
        self.ctx.request_repaint();
    }

    /// The menu entry "Session log", unless there is nothing to tell of
    /// one. Returns whether it was chosen.
    pub(super) fn session_log_item(&self, ui: &mut Ui) -> bool {
        let label = text::menu_entry(&self.log.log, self.log.incomplete.is_some());
        self.log.log != SessionLog::Off
            && widgets::menu_item(ui, TestId::new("menu-session-log"), label, false, true).clicked()
    }

    /// The panel of the menu entry: where the log is, what it holds, how to
    /// switch it off, and a button that shows the folder or downloads it.
    pub(super) fn session_log_panel(&mut self, ui: &mut Ui) {
        if !self.log.open {
            return;
        }
        let log = self.log.log.clone();
        let incomplete = self.log.incomplete.clone();
        let mut hand_over = false;
        let closed = widgets::info_dialog(ui, "session-log", text::TITLE, crate::ui::text::CLOSE, |ui| {
            widgets::paragraph(ui, &text::where_kept(&log));
            if let Some(incomplete) = &incomplete {
                widgets::paragraph(ui, incomplete);
            }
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

#[cfg(test)]
mod tests {
    use crate::core::Core;
    use crate::headless::Headless;
    use crate::journal::SessionLog;
    use crate::journal::text;
    use crate::state::App;

    fn window(log: SessionLog, tell: bool) -> Headless {
        let mut core = Core::new(App::start());
        core.set_session_log(log, tell);
        Headless::with_core(core, 1280.0, 800.0)
    }

    #[test]
    fn the_first_session_log_is_told_once_and_the_menu_and_about_say_where_it_is() {
        let log = SessionLog::Folder { folder: "/home/me/.local/state/paperplane/sessions/2026-12-10T15-03-22".into() };
        let mut app = window(log.clone(), true);
        assert!(app.shows_text(text::first_notice(&log)), "the first session says so");
        app.click("session-log-notice-action").expect("the notice offers more");
        assert!(app.shows_text(&text::where_kept(&log)), "the panel says where");
        assert!(app.texts().iter().any(|shown| shown.text.contains("--journal off")), "and how to switch it off");
        assert!(app.control("session-log-hand-over").is_some(), "and offers the folder");
        app.click("session-log-close").expect("the panel closes");
        app.advance(0.2);
        assert!(!app.shows_text(text::first_notice(&log)), "told once");

        let mut app = window(log.clone(), false);
        assert!(!app.shows_text(text::first_notice(&log)), "a later session is not told");
        app.click("app-menu").expect("the menu opens");
        app.click("menu-session-log").expect("the menu has the entry");
        assert!(app.shows_text(&text::where_kept(&log)));

        let mut app = window(log.clone(), false);
        app.click("app-menu").expect("the menu opens");
        app.click("menu-about").expect("the menu has About");
        let line = text::about_line(&log).expect("a line about the log");
        assert!(app.shows_text(&line), "the About panel says where");
    }

    #[test]
    fn the_notice_fades_and_without_a_log_nothing_is_said() {
        let mut app = window(SessionLog::Browser, true);
        assert!(app.shows_text(text::first_notice(&SessionLog::Browser)));
        app.advance(25.0);
        assert!(!app.shows_text(text::first_notice(&SessionLog::Browser)), "the notice goes by itself");

        let mut app = window(SessionLog::Off, true);
        app.click("app-menu").expect("the menu opens");
        assert!(app.control("menu-session-log").is_none(), "no entry without a log");
    }

    /// Finding 5 of the review R10: a log that is off or failing says so in
    /// the menu entry and its panel.
    #[test]
    fn the_menu_entry_says_when_the_log_is_off_or_incomplete() {
        use crate::journal::NotKept;
        let problem = "Paperplane cannot write to /state/paperplane/sessions: permission denied.".to_owned();
        let off = SessionLog::NotKept { why: NotKept::CannotStart { problem: problem.clone() } };
        let mut app = window(off.clone(), true);
        assert!(!app.shows_text(text::first_notice(&off)), "no notice of a log that is not kept");
        app.click("app-menu").expect("the menu opens");
        assert!(app.shows_text("Session log (off)"), "the entry says it is off");
        app.click("menu-session-log").expect("the entry opens the panel");
        assert!(app.texts().iter().any(|shown| shown.text.contains(&problem)), "the panel says why");
        assert!(app.control("session-log-hand-over").is_none(), "nothing to hand over");

        let log = SessionLog::Folder { folder: "/state/paperplane/sessions/2026-12-10T15-03-22".into() };
        let mut app = window(log, false);
        app.core_mut().session_log_incomplete("cannot write events.jsonl: no space left on device");
        app.advance(0.1);
        assert!(app.shows_text(&text::incomplete("cannot write events.jsonl: no space left on device")));
        app.click("app-menu").expect("the menu opens");
        assert!(app.shows_text("Session log (incomplete)"), "the entry says it is incomplete");
    }
}
