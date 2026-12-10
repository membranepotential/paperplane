//! The record of the plane in work (D52): what the program had open, so
//! that the next start opens it as it was.

use paper_fold::FoldProgram;
use serde::{Deserialize, Serialize};

use super::format::{PlaneName, ReadError, refusal};
use super::store::PlaneId;
use crate::fold_stage::Progress;
use crate::plane::Origin;
use crate::state::Step;

/// The version of the record this program writes, and the newest it reads.
pub const WORK_FORMAT: u32 = 1;

/// What a person reads who opens the record.
const HEADER: &str = "// The plane Paperplane had open. Paperplane writes this file by itself.\n";

/// The plane in work as the program keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub started: Started,
    pub program: FoldProgram,
    /// The step that was open, or `None` for the gallery.
    pub screen: Option<Step>,
    /// How far the Fold step showed the program.
    pub shown: Progress,
}

/// What the plane in work started as: what the top bar names it by and
/// what "changed" compares with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Started {
    Gallery(Origin),
    /// A saved plane, and its name as the program last saw it on the shelf:
    /// the name it keeps once the shelf no longer has it (D51).
    Saved {
        id: PlaneId,
        name: PlaneName,
    },
    /// A fold program file, by its name.
    File(String),
}

#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    started: StartedRecord,
    /// The name of the saved plane `started` names. The first records of
    /// version 1 have none; their plane is named by the shelf, or "Untitled
    /// plane" if the shelf no longer has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    screen: ScreenRecord,
    shown: ShownRecord,
    program: FoldProgram,
}

#[derive(Serialize, Deserialize)]
enum StartedRecord {
    /// A preset by its id, which stays when its name changes.
    Preset(String),
    BlankSheet,
    Saved(String),
    File(String),
}

#[derive(Serialize, Deserialize)]
enum ScreenRecord {
    Gallery,
    Fold,
    Shape,
    Throw,
}

#[derive(Serialize, Deserialize)]
enum ShownRecord {
    All,
    First(usize),
}

#[derive(Deserialize)]
struct Header {
    format: u32,
}

impl Work {
    pub fn to_text(&self) -> String {
        let (started, name) = match &self.started {
            Started::Gallery(Origin::Preset(preset)) => (StartedRecord::Preset(preset.id().to_owned()), None),
            Started::Gallery(Origin::BlankSheet) => (StartedRecord::BlankSheet, None),
            Started::Saved { id, name } => (StartedRecord::Saved(id.to_string()), Some(name.to_string())),
            Started::File(name) => (StartedRecord::File(name.clone()), None),
        };
        let screen = match self.screen {
            None => ScreenRecord::Gallery,
            Some(Step::Fold) => ScreenRecord::Fold,
            Some(Step::Shape) => ScreenRecord::Shape,
            Some(Step::Throw) => ScreenRecord::Throw,
        };
        let shown = match self.shown {
            Progress::Finished => ShownRecord::All,
            Progress::After(steps) => ShownRecord::First(steps),
        };
        let record = Record { format: WORK_FORMAT, started, name, screen, shown, program: self.program.clone() };
        let config = ron::ser::PrettyConfig::new().indentor("    ").struct_names(false);
        let body = ron::ser::to_string_pretty(&record, config).expect("the record is plain data");
        format!("{HEADER}{body}\n")
    }

    /// Reads a record. A preset whose id no longer exists counts as the
    /// blank sheet; its program is kept.
    pub fn read(text: &str) -> Result<Work, ReadError> {
        if text.len() > super::format::MAX_BYTES {
            return Err(ReadError::TooLarge);
        }
        match ron::from_str::<Header>(text) {
            Ok(Header { format }) if format > WORK_FORMAT => return Err(ReadError::Newer { format }),
            Ok(Header { format: WORK_FORMAT }) => {}
            _ => return Err(ReadError::NotAPlane),
        }
        let record: Record = ron::from_str(text).map_err(|error| refusal(&error))?;
        record.program.validate().map_err(ReadError::Damaged)?;
        let started = match record.started {
            StartedRecord::Preset(id) => Started::Gallery(Origin::from_id(&id).unwrap_or(Origin::BlankSheet)),
            StartedRecord::BlankSheet => Started::Gallery(Origin::BlankSheet),
            StartedRecord::Saved(id) => Started::Saved {
                id: PlaneId::from_hex(&id).ok_or(ReadError::NotAPlane)?,
                name: record.name.and_then(|name| PlaneName::new(&name).ok()).unwrap_or_else(PlaneName::untitled),
            },
            StartedRecord::File(name) => Started::File(name),
        };
        let screen = match record.screen {
            ScreenRecord::Gallery => None,
            ScreenRecord::Fold => Some(Step::Fold),
            ScreenRecord::Shape => Some(Step::Shape),
            ScreenRecord::Throw => Some(Step::Throw),
        };
        let shown = match record.shown {
            ShownRecord::All => Progress::Finished,
            ShownRecord::First(steps) => Progress::After(steps),
        };
        Ok(Work { started, program: record.program, screen, shown })
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;

    fn work(started: Started, screen: Option<Step>, shown: Progress) -> Work {
        Work { started, program: Preset::TheBasic.program(), screen, shown }
    }

    #[test]
    fn every_kind_of_record_reads_back_as_itself() {
        let mut ids = super::super::store::Ids::new(3);
        let records = [
            work(Started::Gallery(Origin::Preset(Preset::Suzanne)), Some(Step::Shape), Progress::Finished),
            work(Started::Gallery(Origin::BlankSheet), None, Progress::After(0)),
            work(
                Started::Saved { id: ids.draw(), name: PlaneName::new("Long glider").unwrap() },
                Some(Step::Throw),
                Progress::After(4),
            ),
            work(Started::File("my dart.ron".to_owned()), Some(Step::Fold), Progress::Finished),
        ];
        for record in records {
            assert_eq!(Work::read(&record.to_text()), Ok(record.clone()), "{}", record.to_text());
        }
    }

    /// The first records of version 1 named a saved plane by its id alone.
    /// They still read; the shelf names the plane, or "Untitled plane".
    #[test]
    fn a_record_without_the_name_of_its_saved_plane_reads() {
        let id = super::super::store::Ids::new(3).draw();
        let record =
            work(Started::Saved { id, name: PlaneName::new("Long glider").unwrap() }, None, Progress::Finished);
        let text: String = record
            .to_text()
            .lines()
            .filter(|line| !line.contains("Long glider"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert_eq!(Work::read(&text).map(|work| work.started), Ok(Started::Saved { id, name: PlaneName::untitled() }));
    }

    #[test]
    fn a_preset_that_is_gone_counts_as_the_blank_sheet_and_keeps_its_program() {
        let record = work(Started::Gallery(Origin::Preset(Preset::Suzanne)), Some(Step::Fold), Progress::Finished);
        let text = record.to_text().replace("\"suzanne\"", "\"a_preset_long_gone\"");
        let read = Work::read(&text).expect("the record reads");
        assert_eq!(read.started, Started::Gallery(Origin::BlankSheet));
        assert_eq!(read.program, record.program);
    }

    #[test]
    fn a_newer_or_broken_record_is_refused() {
        let text = work(Started::Gallery(Origin::BlankSheet), None, Progress::Finished).to_text();
        assert_eq!(Work::read(&text.replace("format: 1", "format: 2")), Err(ReadError::Newer { format: 2 }));
        assert_eq!(Work::read("(started: BlankSheet)"), Err(ReadError::NotAPlane));
        assert_eq!(
            Work::read(&text.replace("Crease(", "Squash(")),
            Err(ReadError::UnknownKind { kind: "Squash".to_owned() })
        );
        assert_eq!(Work::read(&text[..text.len() / 2]), Err(ReadError::NotAPlane));
    }
}
