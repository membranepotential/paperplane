//! When the plane in work is written (D52): a short time after every
//! change, at most once every [`INTERVAL`], and at once before the program
//! closes or the page hides. A write that failed is tried again every
//! [`INTERVAL`] until one succeeds.

use super::store::StoreError;
use super::work::Work;

/// The least time between two writes of the plane in work, in seconds. A
/// crash loses at most this much work.
pub const INTERVAL: f64 = 2.0;

/// What a frame does about the plane in work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    /// It is written as it is.
    Nothing,
    /// It changed, and the last write was less than [`INTERVAL`] ago: a
    /// frame is due after these seconds, to write it then.
    Wait(f64),
    /// It changed: write it now.
    Write,
}

/// The rule: `changed` says that the plane in work differs from the record
/// written last, `since` how many seconds ago the last write was.
pub fn decide(changed: bool, since: f64) -> Decision {
    if !changed {
        Decision::Nothing
    } else if since >= INTERVAL {
        Decision::Write
    } else {
        Decision::Wait(INTERVAL - since)
    }
}

/// What the program remembers of its writes: the record written last, the
/// time since, and the failure the player was told of last.
#[derive(Debug, Clone)]
pub struct Keeper {
    written: Option<Work>,
    since: f64,
    told: Option<StoreError>,
}

impl Default for Keeper {
    /// Nothing written yet, and long ago: the first change is written at once.
    fn default() -> Self {
        Keeper { written: None, since: INTERVAL, told: None }
    }
}

impl Keeper {
    /// The record the program started from is the one in the store.
    pub fn started_from(work: Work) -> Keeper {
        Keeper { written: Some(work), ..Keeper::default() }
    }

    /// After a frame `passed` seconds after the last one, with the plane in
    /// work as `work` describes it.
    pub fn after_frame(&mut self, passed: f64, work: &Work) -> Decision {
        let passed = if passed.is_finite() { passed.max(0.0) } else { 0.0 };
        self.since += passed;
        decide(self.changed(work), self.since)
    }

    /// Whether `work` differs from the record written last: what closing the
    /// program or hiding the page writes at once.
    pub fn changed(&self, work: &Work) -> bool {
        self.written.as_ref() != Some(work)
    }

    /// Why `work` is not kept: the failure of the last write, while `work`
    /// differs from the record written last.
    pub fn failure(&self, work: &Work) -> Option<&StoreError> {
        self.told.as_ref().filter(|_| self.changed(work))
    }

    /// In how many seconds a frame is due to write `work`, if it is not
    /// written yet: also after a write that failed, so that the next try
    /// does not wait for the player's next input.
    pub fn wake_after(&self, work: &Work) -> Option<f64> {
        match decide(self.changed(work), self.since) {
            Decision::Nothing => None,
            Decision::Wait(seconds) => Some(seconds),
            Decision::Write => Some(0.0),
        }
    }

    /// Takes the outcome of writing `work`. Returns the failure if the
    /// player has not been told of it yet: one notice per kind of failure,
    /// not one per try.
    pub fn wrote(&mut self, work: &Work, outcome: Result<(), StoreError>) -> Option<StoreError> {
        self.since = 0.0;
        match outcome {
            Ok(()) => {
                self.written = Some(work.clone());
                self.told = None;
                None
            }
            Err(error) if self.told.as_ref() == Some(&error) => None,
            Err(error) => {
                self.told = Some(error.clone());
                Some(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use paper_fold::Preset;

    use super::*;
    use crate::fold_stage::Progress;
    use crate::plane::Origin;
    use crate::state::Step;
    use crate::storage::work::Started;

    #[test]
    fn the_rule_writes_a_change_at_most_once_an_interval() {
        assert_eq!(decide(false, 0.0), Decision::Nothing);
        assert_eq!(decide(false, 100.0), Decision::Nothing);
        assert_eq!(decide(true, INTERVAL), Decision::Write);
        assert_eq!(decide(true, 0.5), Decision::Wait(INTERVAL - 0.5));
    }

    fn work(steps: usize) -> Work {
        let mut program = Preset::ClassicDart.program();
        program.steps.truncate(steps);
        let started = Started::Gallery(Origin::Preset(Preset::ClassicDart));
        Work { started, program, screen: Some(Step::Fold), shown: Progress::Finished }
    }

    /// A dragged slider changes the plane in every frame: it is written at
    /// the first change, then once every interval, and once more after it
    /// stops; then nothing until the next change.
    #[test]
    fn a_plane_that_changes_in_every_frame_is_written_once_an_interval() {
        let mut keeper = Keeper::started_from(work(8));
        let mut writes = 0;
        for frame in 0..240 {
            // 4 s at 60 frames a second, a new plane in each.
            let now = work(frame % 8);
            if keeper.after_frame(1.0 / 60.0, &now) == Decision::Write {
                writes += 1;
                assert_eq!(keeper.wrote(&now, Ok(())), None);
            }
        }
        assert!((2..=3).contains(&writes), "{writes} writes in 4 s");
        let last = work(7);
        let wait = keeper.after_frame(0.0, &last);
        assert!(matches!(wait, Decision::Wait(_) | Decision::Write), "the last change is due: {wait:?}");
        let mut waited = 0.0;
        while keeper.after_frame(0.1, &last) != Decision::Write {
            waited += 0.1;
        }
        assert!(waited <= INTERVAL);
        keeper.wrote(&last, Ok(()));
        assert_eq!(keeper.after_frame(10.0, &last), Decision::Nothing);
    }

    #[test]
    fn a_failure_is_told_once_until_a_write_works_again() {
        let mut keeper = Keeper::default();
        assert_eq!(keeper.after_frame(0.0, &work(1)), Decision::Write, "the first change is written at once");
        assert_eq!(keeper.wrote(&work(1), Err(StoreError::Full)), Some(StoreError::Full));
        assert!(keeper.changed(&work(1)), "a failed write is not written");
        assert_eq!(keeper.wake_after(&work(1)), Some(INTERVAL), "and is tried again after the interval");
        assert_eq!(keeper.wrote(&work(1), Err(StoreError::Full)), None, "told once");
        assert_eq!(keeper.wake_after(&work(1)), Some(INTERVAL), "and tried again, also when told before");
        assert_eq!(keeper.wrote(&work(1), Err(StoreError::Forbidden)), Some(StoreError::Forbidden));
        assert_eq!(keeper.wrote(&work(1), Ok(())), None);
        assert_eq!(keeper.wake_after(&work(1)), None, "written");
        assert_eq!(keeper.wrote(&work(2), Err(StoreError::Full)), Some(StoreError::Full), "told again after a success");
    }
}
