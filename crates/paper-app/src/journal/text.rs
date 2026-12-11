//! What the program tells the player about the session log (D65): the menu
//! entry, its panel, the line of the About panel, the notice of the first
//! session, and the notice that the log is incomplete. Plain words; the
//! player decides from them whether to keep the log.

use super::{NotKept, SessionLog};

pub const TITLE: &str = "Session log";
pub const SHOW_FOLDER: &str = "Show the folder";
pub const DOWNLOAD: &str = "Download the session log";
pub const MORE: &str = "More";

/// The menu entry: "Session log", and whether it is kept in full.
pub fn menu_entry(log: &SessionLog, incomplete: bool) -> &'static str {
    match log {
        SessionLog::NotKept { .. } => "Session log (off)",
        _ if incomplete => "Session log (incomplete)",
        _ => "Session log",
    }
}

/// Where the log is kept, in one sentence.
pub fn where_kept(log: &SessionLog) -> String {
    match log {
        SessionLog::Off => "No session log is kept.".to_owned(),
        SessionLog::NotKept { why: NotKept::SwitchedOff } => {
            "No session log is kept: it is switched off for this session.".to_owned()
        }
        SessionLog::NotKept { why: NotKept::CannotStart { problem } } => {
            format!("No session log is kept: it could not start. {problem}")
        }
        SessionLog::Folder { folder } => format!("This session is written to {folder} on this computer."),
        SessionLog::Browser => {
            "This session is kept in this browser tab, until the tab closes. Nothing is sent anywhere.".to_owned()
        }
    }
}

/// What the log holds.
pub const WHAT: &str = "Paperplane keeps a log of what you do and what the program does: the screens, \
    the folds, the throws and where they landed, the names you type, and errors. \
    It helps to find a fault you tell us about. Nothing is sent anywhere: you decide whether to give it to anyone.";

/// How to switch it off or on, and how long it stays.
pub fn how_off(log: &SessionLog) -> String {
    match log {
        SessionLog::Off | SessionLog::NotKept { why: NotKept::CannotStart { .. } } => String::new(),
        SessionLog::NotKept { why: NotKept::SwitchedOff } => {
            format!("To keep one, start Paperplane without --journal off, and without {}=off.", super::MODE_VARIABLE)
        }
        SessionLog::Folder { .. } => format!(
            "To keep no log, start Paperplane with --journal off, or set {}=off. \
            Old sessions go by themselves: the last {} stay, together at most {} MiB.",
            super::MODE_VARIABLE,
            super::retention::KEEP_SESSIONS,
            super::retention::KEEP_BYTES / (1024 * 1024),
        ),
        SessionLog::Browser => {
            "The log goes when the tab closes. Download it before, if you want to give it to someone.".to_owned()
        }
    }
}

/// What the player reads once the log could not write something: in the
/// notice strip, and in the panel.
pub fn incomplete(what: &str) -> String {
    format!("The session log could not write everything ({what}). It may be incomplete from now on.")
}

/// The line of the About panel.
pub fn about_line(log: &SessionLog) -> Option<String> {
    match log {
        SessionLog::Off => None,
        log => Some(format!("{} See the menu, \"{TITLE}\".", where_kept(log))),
    }
}

/// The notice of the first session that keeps a log on this computer.
pub fn first_notice(log: &SessionLog) -> &'static str {
    match log {
        SessionLog::Folder { .. } => "Paperplane keeps a log of this session on this computer. The menu says where.",
        _ => "Paperplane keeps a log of this session in this tab. The menu says more.",
    }
}

/// The button of the panel that hands the log over.
pub fn hand_over(log: &SessionLog) -> Option<&'static str> {
    match log {
        SessionLog::Off | SessionLog::NotKept { .. } => None,
        SessionLog::Folder { .. } => Some(SHOW_FOLDER),
        SessionLog::Browser => Some(DOWNLOAD),
    }
}
