//! The recorder stands between a shell and the core (D64): every call the
//! shell makes into the core goes through it, so it writes the call into
//! the input record, and the events the [`Observer`] sees around a frame.
//! The core itself stays without a journal (D4). With the journal off each
//! call is the core's call and one branch.

use super::event::{Event, GpuFault};
use super::feed::{Feed, Opening, PictureOutcome, PlaceRecord};
use super::tape::{PickedRecord, TapedFiles, TapedStore};
use super::{Journal, Noted, Observer};
use crate::core::{Core, FrameInput, FrameOutput, Storage};
use crate::graphics::Graphics;
use crate::pictures::{PictureJob, Rendered};
use crate::state::KeepWork;
use crate::storage::text::Place;
use crate::storage::{Files, Library, Picked, Store};

/// The journal of a session and what it has seen of the core.
#[derive(Debug, Default)]
pub struct Recorder {
    journal: Journal,
    observer: Observer,
}

impl Recorder {
    pub fn new(journal: Journal) -> Recorder {
        Recorder { journal, observer: Observer::default() }
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// The program started as `opening` says, with `core`: the first feed,
    /// and the plane and screen it shows.
    pub fn open(&mut self, opening: &Opening, core: &Core) {
        self.journal.feed(|| Feed::Opening(opening.clone()));
        self.observer.after(&self.journal, core);
    }

    /// `Core::frame`.
    pub fn frame(&mut self, core: &mut Core, input: FrameInput) -> FrameOutput {
        if !self.journal.is_on() {
            return core.frame(input);
        }
        self.journal.frame(&input);
        self.observer.before(&self.journal, core, &input);
        let output = core.frame(input);
        // What the screens noted comes first: the undo before the steps it
        // took away, the line before the fold made of it.
        for noted in &output.noted {
            self.write(core, noted.clone());
        }
        self.observer.after(&self.journal, core);
        output
    }

    /// Writes what a screen noted.
    fn write(&self, core: &Core, noted: Noted) {
        let event = match noted {
            Noted::FoldUndone => Event::FoldUndone,
            Noted::FoldRedone => Event::FoldRedone,
            Noted::LineOffered { at_step, steps, moves } => Event::LineOffered { at_step, steps, moves },
            Noted::MoveChosen { how } => Event::MoveChosen { how },
            Noted::FoldRefused(refused) => return self.journal.refused(core.app().plane.program(), refused),
            Noted::ShapeRefused { control, reason } => Event::ShapeRefused { control, reason },
            Noted::Shelf(action) => Event::Shelf { action },
            Noted::Answered { dialog, answer } => Event::Answered { dialog: dialog.to_owned(), answer },
        };
        self.journal.emit(event);
    }

    /// `Core::picture_ready`.
    pub fn picture_ready(&mut self, core: &mut Core, job: PictureJob, rendered: Rendered) {
        self.journal.feed(|| Feed::Picture { outcome: PictureOutcome::from(&rendered) });
        core.picture_ready(job, rendered);
    }

    /// `Core::set_graphics`.
    pub fn set_graphics(&mut self, core: &mut Core, graphics: Graphics) {
        self.journal.feed(|| Feed::graphics(&graphics));
        self.journal.emit(Event::graphics(&graphics));
        core.set_graphics(graphics);
    }

    /// `Core::lighten`.
    pub fn lighten(&mut self, core: &mut Core) {
        self.journal.feed(|| Feed::Lighten);
        core.lighten();
    }

    /// `Core::tell_out_of_memory`.
    pub fn tell_out_of_memory(&mut self, core: &mut Core) {
        self.journal.feed(|| Feed::OutOfMemory);
        core.tell_out_of_memory();
    }

    /// `Core::gpu_replaced`.
    pub fn gpu_replaced(&mut self, core: &mut Core) {
        self.journal.feed(|| Feed::GpuReplaced);
        self.journal.emit(Event::Gpu { fault: GpuFault::Reconnected });
        core.gpu_replaced();
    }

    /// `Core::keep_now`.
    pub fn keep_now(&mut self, core: &mut Core) {
        self.journal.feed(|| Feed::KeepNow);
        core.keep_now();
    }

    /// `Core::open_file`: a file dropped onto the window.
    pub fn open_file(&mut self, core: &mut Core, picked: Picked) {
        self.journal.feed(|| Feed::OpenFile { picked: PickedRecord::from(&picked) });
        core.open_file(picked);
    }

    /// `Core::attach_storage` with the platform's `store` and `files`,
    /// whose answers go on tape, and the `seed` of new plane ids.
    pub fn attach_storage(
        &mut self,
        core: &mut Core,
        store: Box<dyn Store>,
        files: Box<dyn Files>,
        place: Place,
        seed: u64,
        keep: KeepWork,
    ) {
        let files_place = files.place();
        self.journal.feed(|| Feed::AttachStorage {
            seed,
            restore: keep == KeepWork::Restore,
            store_place: PlaceRecord::from(&place),
            files_place: PlaceRecord::from(&files_place),
        });
        // Taped also without an input record: a failed store is an event.
        let (store, files): (Box<dyn Store>, Box<dyn Files>) = if self.journal.is_on() {
            (
                Box::new(TapedStore::new(store, self.journal.clone())),
                Box::new(TapedFiles::new(files, self.journal.clone())),
            )
        } else {
            (store, files)
        };
        core.attach_storage(Storage { library: Library::new(store, seed), files, place }, keep);
    }
}
