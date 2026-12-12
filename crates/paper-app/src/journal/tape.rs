//! The store and the plane files on tape (D64). What they hold comes from
//! outside the program: the disk, another tab, the player's files. So each
//! answer they give the core goes into the input record ([`TapedStore`],
//! [`TapedFiles`]), and a replay hands the core the same answers in the same
//! order ([`PlayedStore`], [`PlayedFiles`]) without a disk.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use super::Journal;
use super::event::{Event, StoreErrorName};
use super::feed::Feed;
use crate::storage::files::{Answered, Dialog, Files, FolderUse, Given, Listed, Offered, Picked};
use crate::storage::text::Place;
use crate::storage::{Key, OpenError, Outgoing, PlaneId, ReadError, Store, StoreError};

/// One answer of the store.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum StoreAnswer {
    Read {
        key: KeyRecord,
        answer: Result<Option<String>, StoreErrorName>,
    },
    /// A read of `key` that gave the same text as the last `read` of it
    /// on tape. The gallery reads every saved plane each time it opens;
    /// each text goes on tape once (format 2).
    ReadAgain {
        key: KeyRecord,
    },
    Write {
        key: KeyRecord,
        answer: Result<(), StoreErrorName>,
    },
    Remove {
        key: KeyRecord,
        answer: Result<(), StoreErrorName>,
    },
    Planes {
        answer: Result<Vec<String>, StoreErrorName>,
    },
}

/// [`Key`] as the journal writes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyRecord {
    Work,
    SetAside,
    Plane(String),
}

impl From<Key> for KeyRecord {
    fn from(key: Key) -> KeyRecord {
        match key {
            Key::Work => KeyRecord::Work,
            Key::SetAside => KeyRecord::SetAside,
            Key::Plane(id) => KeyRecord::Plane(id.to_string()),
        }
    }
}

/// One answer of the plane files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FilesAnswer {
    Give {
        file: String,
        answer: Result<GivenRecord, StoreErrorName>,
    },
    Offer {
        answer: Result<OfferedRecord, StoreErrorName>,
    },
    Read {
        file: String,
        answer: Result<String, ReadFailure>,
    },
    /// Files picked in the browser since the last frame. Written before
    /// D127; a replay still reads it.
    Picked {
        picked: Vec<PickedRecord>,
    },
    /// What the file dialogs and the browser's picker answered since the
    /// last frame (D127). Only written when there is something.
    Answered {
        answered: Vec<AnsweredRecord>,
    },
    ShowFolder {
        answer: Result<(), StoreErrorName>,
    },
}

/// [`Given`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GivenRecord {
    Downloaded,
    /// Into the folder of plane files, the usual way ([`FolderUse::Usual`]):
    /// every native "Save to a file" of format 7 and before.
    Written {
        file: String,
    },
    /// Into the folder of plane files, where no file dialog could be shown
    /// (format 8, D127).
    WrittenWithoutDialog {
        file: String,
    },
    /// The save dialog opened (format 8, D127).
    Asked,
}

/// [`Answered`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum AnsweredRecord {
    Picked { picked: PickedRecord },
    Written { file: String, folder: String },
    NotWritten { folder: String, why: StoreErrorName },
    Cancelled { dialog: DialogRecord },
}

/// [`Dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogRecord {
    Save,
    Open,
}

impl From<&Answered> for AnsweredRecord {
    fn from(answered: &Answered) -> AnsweredRecord {
        match answered {
            Answered::Picked(picked) => AnsweredRecord::Picked { picked: picked.into() },
            Answered::Written { file, folder } => {
                AnsweredRecord::Written { file: file.clone(), folder: folder.clone() }
            }
            Answered::NotWritten { folder, why } => {
                AnsweredRecord::NotWritten { folder: folder.clone(), why: why.into() }
            }
            Answered::Cancelled(Dialog::Save) => AnsweredRecord::Cancelled { dialog: DialogRecord::Save },
            Answered::Cancelled(Dialog::Open) => AnsweredRecord::Cancelled { dialog: DialogRecord::Open },
        }
    }
}

impl From<AnsweredRecord> for Answered {
    fn from(record: AnsweredRecord) -> Answered {
        match record {
            AnsweredRecord::Picked { picked } => Answered::Picked(picked.into()),
            AnsweredRecord::Written { file, folder } => Answered::Written { file, folder },
            AnsweredRecord::NotWritten { folder, why } => Answered::NotWritten { folder, why: why.into() },
            AnsweredRecord::Cancelled { dialog: DialogRecord::Save } => Answered::Cancelled(Dialog::Save),
            AnsweredRecord::Cancelled { dialog: DialogRecord::Open } => Answered::Cancelled(Dialog::Open),
        }
    }
}

/// [`Offered`], with the files by name only: the path stays on the machine
/// that wrote the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferedRecord {
    Picker,
    /// The folder's list, the usual way ([`FolderUse::Usual`]).
    Listed {
        files: Vec<String>,
    },
    /// The folder's list, where no file dialog could be shown (format 8).
    ListedWithoutDialog {
        files: Vec<String>,
    },
}

/// A file picked or dropped: its name, and its text or why it was not read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickedRecord {
    pub file_name: String,
    pub text: Result<String, ReadFailure>,
}

/// Why the text of a file was not read. Reading a file fails only as too
/// large, as not text, or with an error of the system; the other reasons of
/// [`ReadError`] come from reading the text as a plane, which the core does
/// again in a replay. Should one appear here anyway, it plays back as a
/// failure of the system with its sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum ReadFailure {
    TooLarge,
    NotAPlane,
    Store { error: StoreErrorName },
    Other { message: String },
}

impl From<&OpenError> for ReadFailure {
    fn from(error: &OpenError) -> ReadFailure {
        match error {
            OpenError::Read(ReadError::TooLarge) => ReadFailure::TooLarge,
            OpenError::Read(ReadError::NotAPlane) => ReadFailure::NotAPlane,
            OpenError::Store(error) => ReadFailure::Store { error: error.into() },
            OpenError::Read(other) => ReadFailure::Other { message: other.to_string() },
        }
    }
}

impl From<ReadFailure> for OpenError {
    fn from(failure: ReadFailure) -> OpenError {
        match failure {
            ReadFailure::TooLarge => OpenError::Read(ReadError::TooLarge),
            ReadFailure::NotAPlane => OpenError::Read(ReadError::NotAPlane),
            ReadFailure::Store { error } => OpenError::Store(error.into()),
            ReadFailure::Other { message } => OpenError::Store(StoreError::Failed(message)),
        }
    }
}

impl From<&Picked> for PickedRecord {
    fn from(picked: &Picked) -> PickedRecord {
        PickedRecord { file_name: picked.file_name.clone(), text: picked.text.as_ref().map_err(Into::into).cloned() }
    }
}

impl From<PickedRecord> for Picked {
    fn from(record: PickedRecord) -> Picked {
        Picked { file_name: record.file_name, text: record.text.map_err(Into::into) }
    }
}

/// The files of a recorded list, by name: the path stays on the machine
/// that wrote the journal.
fn listed(files: Vec<String>) -> Vec<Listed> {
    files.into_iter().map(|name| Listed::new(PathBuf::from(name))).collect()
}

fn error_of<T>(answer: &Result<T, StoreError>) -> Result<(), StoreErrorName> {
    answer.as_ref().map(|_| ()).map_err(Into::into)
}

/// The text the last read of each key put on tape, which a read that
/// gives the same text refers to.
type LastRead = Mutex<HashMap<KeyRecord, String>>;

/// A store whose every answer goes into the input record.
#[derive(Debug)]
pub struct TapedStore {
    inner: Box<dyn Store>,
    journal: Journal,
    last_read: LastRead,
}

impl TapedStore {
    pub fn new(inner: Box<dyn Store>, journal: Journal) -> TapedStore {
        TapedStore { inner, journal, last_read: LastRead::default() }
    }

    fn tape(&self, answer: StoreAnswer) {
        self.journal.feed(|| Feed::Store { answer });
    }

    /// A failure of the store is an event, with or without input record.
    fn note<T>(&self, answer: &Result<T, StoreError>) {
        if let Err(error) = answer {
            self.journal.emit(Event::StoreFailed { error: error.into() });
        }
    }
}

impl Store for TapedStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        let answer = self.inner.read(key);
        self.note(&answer);
        if self.journal.records_input() {
            let key = KeyRecord::from(key);
            let mut last_read = self.last_read.lock().unwrap_or_else(PoisonError::into_inner);
            let taped = match &answer {
                Ok(Some(text)) if last_read.get(&key) == Some(text) => StoreAnswer::ReadAgain { key },
                Ok(Some(text)) => {
                    last_read.insert(key.clone(), text.clone());
                    StoreAnswer::Read { key, answer: Ok(Some(text.clone())) }
                }
                other => StoreAnswer::Read { key, answer: other.clone().map_err(|error| (&error).into()) },
            };
            drop(last_read);
            self.tape(taped);
        }
        answer
    }

    fn write(&mut self, key: Key, text: &str) -> Result<(), StoreError> {
        let answer = self.inner.write(key, text);
        self.note(&answer);
        if self.journal.records_input() {
            self.tape(StoreAnswer::Write { key: key.into(), answer: error_of(&answer) });
        }
        answer
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        let answer = self.inner.remove(key);
        self.note(&answer);
        if self.journal.records_input() {
            self.tape(StoreAnswer::Remove { key: key.into(), answer: error_of(&answer) });
        }
        answer
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        let answer = self.inner.planes();
        self.note(&answer);
        if self.journal.records_input() {
            let ids = answer.as_ref().map(|ids| ids.iter().map(PlaneId::to_string).collect()).map_err(Into::into);
            self.tape(StoreAnswer::Planes { answer: ids });
        }
        answer
    }
}

/// Plane files whose every answer goes into the input record.
#[derive(Debug)]
pub struct TapedFiles {
    inner: Box<dyn Files>,
    journal: Journal,
}

impl TapedFiles {
    pub fn new(inner: Box<dyn Files>, journal: Journal) -> TapedFiles {
        TapedFiles { inner, journal }
    }

    fn tape(&self, answer: FilesAnswer) {
        self.journal.feed(|| Feed::Files { answer });
    }
}

impl Files for TapedFiles {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        let answer = self.inner.give(file);
        let record = answer.as_ref().map(|given| match given {
            Given::Downloaded => GivenRecord::Downloaded,
            Given::Written { file, folder_use: FolderUse::Usual } => GivenRecord::Written { file: file.clone() },
            Given::Written { file, folder_use: FolderUse::NoDialog } => {
                GivenRecord::WrittenWithoutDialog { file: file.clone() }
            }
            Given::Asked => GivenRecord::Asked,
        });
        self.tape(FilesAnswer::Give { file: file.file_name.clone(), answer: record.map_err(Into::into) });
        answer
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        let answer = self.inner.offer();
        let record = answer.as_ref().map(|offered| match offered {
            Offered::Picker => OfferedRecord::Picker,
            Offered::Listed { files, folder_use } => {
                let files = files.iter().map(|file| file.file_name.clone()).collect();
                match folder_use {
                    FolderUse::Usual => OfferedRecord::Listed { files },
                    FolderUse::NoDialog => OfferedRecord::ListedWithoutDialog { files },
                }
            }
        });
        self.tape(FilesAnswer::Offer { answer: record.map_err(Into::into) });
        answer
    }

    fn read(&self, file: &Listed) -> Result<String, OpenError> {
        let answer = self.inner.read(file);
        let record = answer.as_ref().cloned().map_err(|error| error.into());
        self.tape(FilesAnswer::Read { file: file.file_name.clone(), answer: record });
        answer
    }

    fn take_answered(&mut self) -> Vec<Answered> {
        let answered = self.inner.take_answered();
        if !answered.is_empty() {
            self.tape(FilesAnswer::Answered { answered: answered.iter().map(AnsweredRecord::from).collect() });
        }
        answered
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        let answer = self.inner.show_folder();
        self.tape(FilesAnswer::ShowFolder { answer: error_of(&answer) });
        answer
    }

    fn place(&self) -> Place {
        self.inner.place()
    }
}

/// The answers a replay hands out during one call into the core, and what
/// the core asked that the record had no answer for.
#[derive(Debug, Default)]
pub struct Answers {
    store: VecDeque<StoreAnswer>,
    files: VecDeque<FilesAnswer>,
    misses: Vec<Miss>,
}

/// The core asked something the input record has no answer for at that
/// point: the replay has left the recorded session.
#[derive(Debug, Clone, PartialEq)]
pub struct Miss {
    /// What the core asked, such as "read Work".
    pub asked: String,
    /// The answer the record had next, if any.
    pub next: Option<String>,
}

/// The answers of a replay, shared by the played store and files and the
/// replay that fills them.
pub type SharedAnswers = Arc<Mutex<Answers>>;

impl Answers {
    pub fn push(&mut self, feed: &Feed) {
        match feed {
            Feed::Store { answer } => self.store.push_back(answer.clone()),
            Feed::Files { answer } => self.files.push_back(answer.clone()),
            _ => {}
        }
    }

    /// The answers the last call left unused, and every question without an
    /// answer, since the last call to this.
    pub fn take_misses(&mut self) -> Vec<Miss> {
        let unused =
            self.store.drain(..).map(|answer| Miss { asked: "nothing".into(), next: Some(format!("{answer:?}")) });
        let unused_files =
            self.files.drain(..).map(|answer| Miss { asked: "nothing".into(), next: Some(format!("{answer:?}")) });
        let mut misses = std::mem::take(&mut self.misses);
        misses.extend(unused.chain(unused_files));
        misses
    }
}

fn lock(answers: &SharedAnswers) -> std::sync::MutexGuard<'_, Answers> {
    answers.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The store of a replay: it answers what the recorded store answered.
#[derive(Debug)]
pub struct PlayedStore {
    answers: SharedAnswers,
    last_read: LastRead,
}

impl PlayedStore {
    pub fn new(answers: SharedAnswers) -> PlayedStore {
        PlayedStore { answers, last_read: LastRead::default() }
    }

    /// The next answer if `fits` takes it, or a miss.
    fn next<T>(
        &self,
        asked: impl Fn() -> String,
        fits: impl FnOnce(StoreAnswer) -> Result<T, StoreAnswer>,
    ) -> Option<T> {
        let mut answers = lock(&self.answers);
        let next = answers.store.pop_front();
        let missed = match next.map(fits) {
            Some(Ok(answer)) => return Some(answer),
            Some(Err(other)) => {
                let next = Some(format!("{other:?}"));
                answers.store.push_front(other);
                next
            }
            None => None,
        };
        answers.misses.push(Miss { asked: asked(), next: missed });
        None
    }
}

/// The error a played store or played files give for a question without a
/// recorded answer.
fn missing() -> StoreError {
    StoreError::Failed("the replay has no recorded answer".into())
}

impl Store for PlayedStore {
    fn read(&self, key: Key) -> Result<Option<String>, StoreError> {
        let record = KeyRecord::from(key);
        let asked = || format!("read {record:?}");
        let mut last_read = self.last_read.lock().unwrap_or_else(PoisonError::into_inner);
        self.next(asked, |answer| match answer {
            StoreAnswer::Read { key, answer } if key == record => {
                if let Ok(Some(text)) = &answer {
                    last_read.insert(key, text.clone());
                }
                Ok(answer.map_err(Into::into))
            }
            StoreAnswer::ReadAgain { key } if key == record && last_read.contains_key(&key) => {
                Ok(Ok(last_read.get(&key).cloned()))
            }
            other => Err(other),
        })
        .unwrap_or_else(|| Err(missing()))
    }

    fn write(&mut self, key: Key, _text: &str) -> Result<(), StoreError> {
        let record = KeyRecord::from(key);
        let asked = || format!("write {record:?}");
        self.next(asked, |answer| match answer {
            StoreAnswer::Write { key, answer } if key == record => Ok(answer.map_err(Into::into)),
            other => Err(other),
        })
        .unwrap_or_else(|| Err(missing()))
    }

    fn remove(&mut self, key: Key) -> Result<(), StoreError> {
        let record = KeyRecord::from(key);
        let asked = || format!("remove {record:?}");
        self.next(asked, |answer| match answer {
            StoreAnswer::Remove { key, answer } if key == record => Ok(answer.map_err(Into::into)),
            other => Err(other),
        })
        .unwrap_or_else(|| Err(missing()))
    }

    fn planes(&self) -> Result<Vec<PlaneId>, StoreError> {
        self.next(
            || "planes".into(),
            |answer| match answer {
                StoreAnswer::Planes { answer } => Ok(answer
                    .map(|ids| ids.iter().filter_map(|id| PlaneId::from_hex(id)).collect())
                    .map_err(Into::into)),
                other => Err(other),
            },
        )
        .unwrap_or_else(|| Err(missing()))
    }
}

/// The plane files of a replay: they answer what the recorded files
/// answered.
#[derive(Debug)]
pub struct PlayedFiles {
    answers: SharedAnswers,
    place: Place,
}

impl PlayedFiles {
    pub fn new(answers: SharedAnswers, place: Place) -> PlayedFiles {
        PlayedFiles { answers, place }
    }

    fn next<T>(
        &self,
        asked: impl Fn() -> String,
        fits: impl FnOnce(FilesAnswer) -> Result<T, FilesAnswer>,
    ) -> Option<T> {
        let mut answers = lock(&self.answers);
        let next = answers.files.pop_front();
        let missed = match next.map(fits) {
            Some(Ok(answer)) => return Some(answer),
            Some(Err(other)) => {
                let next = Some(format!("{other:?}"));
                answers.files.push_front(other);
                next
            }
            None => None,
        };
        answers.misses.push(Miss { asked: asked(), next: missed });
        None
    }
}

impl Files for PlayedFiles {
    fn give(&mut self, file: &Outgoing) -> Result<Given, StoreError> {
        let asked = || format!("give {:?}", file.file_name);
        self.next(asked, |answer| match answer {
            FilesAnswer::Give { answer, .. } => Ok(answer
                .map(|given| match given {
                    GivenRecord::Downloaded => Given::Downloaded,
                    GivenRecord::Written { file } => Given::Written { file, folder_use: FolderUse::Usual },
                    GivenRecord::WrittenWithoutDialog { file } => {
                        Given::Written { file, folder_use: FolderUse::NoDialog }
                    }
                    GivenRecord::Asked => Given::Asked,
                })
                .map_err(Into::into)),
            other => Err(other),
        })
        .unwrap_or_else(|| Err(missing()))
    }

    fn offer(&mut self) -> Result<Offered, StoreError> {
        self.next(
            || "offer".into(),
            |answer| match answer {
                FilesAnswer::Offer { answer } => Ok(answer
                    .map(|offered| match offered {
                        OfferedRecord::Picker => Offered::Picker,
                        OfferedRecord::Listed { files } => {
                            Offered::Listed { files: listed(files), folder_use: FolderUse::Usual }
                        }
                        OfferedRecord::ListedWithoutDialog { files } => {
                            Offered::Listed { files: listed(files), folder_use: FolderUse::NoDialog }
                        }
                    })
                    .map_err(Into::into)),
                other => Err(other),
            },
        )
        .unwrap_or_else(|| Err(missing()))
    }

    fn read(&self, file: &Listed) -> Result<String, OpenError> {
        let asked = || format!("read {:?}", file.file_name);
        self.next(asked, |answer| match answer {
            FilesAnswer::Read { answer, .. } => Ok(answer.map_err(Into::into)),
            other => Err(other),
        })
        .unwrap_or_else(|| Err(OpenError::Store(missing())))
    }

    /// A dialog or the picker answers only where the record says so;
    /// otherwise nothing, without a miss, as on most frames. No dialog
    /// opens: the answer is the one recorded.
    fn take_answered(&mut self) -> Vec<Answered> {
        let mut answers = lock(&self.answers);
        if !matches!(answers.files.front(), Some(FilesAnswer::Picked { .. } | FilesAnswer::Answered { .. })) {
            return Vec::new();
        }
        match answers.files.pop_front() {
            Some(FilesAnswer::Picked { picked }) => {
                picked.into_iter().map(|picked| Answered::Picked(picked.into())).collect()
            }
            Some(FilesAnswer::Answered { answered }) => answered.into_iter().map(Answered::from).collect(),
            _ => Vec::new(),
        }
    }

    fn show_folder(&self) -> Result<(), StoreError> {
        self.next(
            || "show the folder".into(),
            |answer| match answer {
                FilesAnswer::ShowFolder { answer } => Ok(answer.map_err(Into::into)),
                other => Err(other),
            },
        )
        .unwrap_or_else(|| Err(missing()))
    }

    fn place(&self) -> Place {
        self.place.clone()
    }
}
