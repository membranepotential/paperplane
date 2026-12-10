//! The records of the `log` facade as `log` events of the journal (D63):
//! from our crates (`paper_*`) at `Info` and above, from the crates we use
//! at `Warn` and above, such as wgpu's warnings. Natively an error also
//! goes to stderr, as the program's own reports did before.
//!
//! One logger serves the process (the `log` crate allows one); it writes
//! into the journal [`install`] last gave it.

use std::sync::RwLock;

use log::{LevelFilter, Log, Metadata, Record};

use super::Journal;
use super::event::Event;

/// The lowest level kept from our own crates.
pub const OWN_LEVEL: log::Level = log::Level::Info;
/// The lowest level kept from other crates.
pub const OTHERS_LEVEL: log::Level = log::Level::Warn;

struct Bridge {
    journal: RwLock<Option<Journal>>,
}

static BRIDGE: Bridge = Bridge { journal: RwLock::new(None) };

/// Whether a record of `target` at `level` is kept.
pub fn keeps(target: &str, level: log::Level) -> bool {
    let own = target.starts_with("paper_") || target.starts_with("paperplane");
    level <= if own { OWN_LEVEL } else { OTHERS_LEVEL }
}

impl Log for Bridge {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        keeps(metadata.target(), metadata.level())
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if record.level() == log::Level::Error {
            eprintln!("paperplane: {}", record.args());
        }
        let journal = self.journal.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(journal) = journal.as_ref() {
            journal.emit(Event::Log {
                level: record.level().into(),
                target: record.target().to_owned(),
                message: record.args().to_string(),
            });
        }
    }

    fn flush(&self) {}
}

/// Sends the records of the `log` facade into `journal` from now on. The
/// first call makes the logger the process's; a logger another part set
/// before stays, and this returns false.
pub fn install(journal: Journal) -> bool {
    *BRIDGE.journal.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(journal);
    static OURS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OURS.get_or_init(|| {
        let ours = log::set_logger(&BRIDGE).is_ok();
        if ours {
            log::set_max_level(LevelFilter::Info);
        }
        ours
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_information_and_everyones_warnings_are_kept() {
        assert!(keeps("paper_app::window", log::Level::Info));
        assert!(!keeps("paper_app::window", log::Level::Debug));
        assert!(keeps("wgpu_hal::vulkan", log::Level::Warn));
        assert!(!keeps("wgpu_core::device", log::Level::Info));
    }
}
