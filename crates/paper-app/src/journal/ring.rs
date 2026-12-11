//! A ring of lines with a limit in bytes: the browser's event log (D65).
//! It holds its lines in pieces of about [`PIECE_BYTES`], and the oldest
//! piece goes first; a line longer than the whole ring is cut, so the ring
//! never holds more than its limit. The browser keeps the ring piece by
//! piece and writes again only the pieces that changed (D81): an urgent
//! event costs the write of its piece, not of the ring.

use std::collections::VecDeque;
use std::ops::Range;

/// Lines, oldest first, at most `limit` bytes with their line ends, in
/// pieces of at most `piece` bytes each, or of one longer line. New lines
/// go into the last piece, or into a new one when they do not fit; when
/// the ring is over its limit, its first pieces go whole. So it holds
/// between `limit - piece` and `limit` bytes once it is full.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ring {
    pieces: VecDeque<Piece>,
    limit: usize,
    piece: usize,
    /// How many lines went out at the front since the ring began.
    dropped: u64,
}

/// Whole lines, each ended by a line feed, under a number that the piece
/// keeps while it lives: its key in the browser's storage.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    number: u64,
    text: String,
}

impl Ring {
    /// An empty ring of `limit` bytes in pieces of `piece` bytes, or of
    /// `limit` if that is less.
    pub fn new(limit: usize, piece: usize) -> Ring {
        Ring { pieces: VecDeque::new(), limit, piece: piece.min(limit), dropped: 0 }
    }

    /// A ring that starts with `pieces`, by their numbers, as [`Ring::save`]
    /// handed them out before a reload. Pieces beyond the limit go.
    pub fn from_pieces(pieces: impl IntoIterator<Item = (u64, String)>, limit: usize, piece: usize) -> Ring {
        let mut pieces: Vec<Piece> = pieces.into_iter().map(|(number, text)| Piece { number, text }).collect();
        pieces.sort_by_key(|piece| piece.number);
        let mut ring = Ring { pieces: pieces.into(), ..Ring::new(limit, piece) };
        ring.drop_over_limit();
        ring
    }

    /// A ring that starts with the lines of `text`, numbered from 0.
    pub fn from_text(text: &str, limit: usize, piece: usize) -> Ring {
        let mut ring = Ring::new(limit, piece);
        for line in text.lines() {
            ring.push(line.to_owned());
        }
        ring
    }

    pub fn push(&mut self, mut line: String) {
        if line.len() + 1 > self.limit {
            // Cut at a character boundary, so the text stays UTF-8; such a
            // line no longer reads as JSON, which a reader reports.
            let mut end = self.limit.saturating_sub(1);
            while !line.is_char_boundary(end) {
                end -= 1;
            }
            line.truncate(end);
        }
        let fits = |piece: &Piece| piece.text.is_empty() || piece.text.len() + line.len() < self.piece;
        if !self.pieces.back().is_some_and(fits) {
            let number = self.pieces.back().map_or(0, |last| last.number + 1);
            self.pieces.push_back(Piece { number, text: String::new() });
        }
        if let Some(last) = self.pieces.back_mut() {
            last.text.push_str(&line);
            last.text.push('\n');
        }
        self.drop_over_limit();
    }

    /// Drops the first pieces while the ring is over its limit. The last
    /// piece stays: it is never larger than the limit.
    fn drop_over_limit(&mut self) {
        while self.bytes() > self.limit && self.pieces.len() > 1 {
            if let Some(first) = self.pieces.pop_front() {
                self.dropped += first.text.lines().count() as u64;
            }
        }
    }

    /// Every line, each ended by a line feed.
    pub fn text(&self) -> String {
        self.pieces.iter().map(|piece| piece.text.as_str()).collect()
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.pieces.iter().flat_map(|piece| piece.text.lines())
    }

    pub fn bytes(&self) -> usize {
        self.pieces.iter().map(|piece| piece.text.len()).sum()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// What a store of the ring's pieces must do to hold the ring again,
    /// after it held what `stored` says: write the pieces that are new or
    /// grew, and remove those that went. `stored` then says what it holds.
    pub fn save(&self, stored: &mut Stored) -> Save<'_> {
        let (first, last) = match (self.pieces.front(), self.pieces.back()) {
            (Some(first), Some(last)) => (first.number, last.number),
            _ => (stored.since, stored.since),
        };
        let write = self.pieces.iter().filter(|piece| piece.number >= stored.whole_below);
        let save = Save {
            write: write.map(|piece| (piece.number, piece.text.as_str())).collect(),
            remove: stored.since..first.max(stored.since),
        };
        // The last piece may grow; the ones before it are whole.
        *stored = Stored { since: first, whole_below: last };
        save
    }
}

/// What a store of a [`Ring`]'s pieces holds, as far as the ring's writer
/// knows: [`Ring::save`] keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stored {
    /// The store holds no piece numbered below this.
    since: u64,
    /// The store holds the pieces numbered below this as the ring does.
    whole_below: u64,
}

impl Stored {
    /// What a store holds that a ring was just read from, with `numbers`
    /// the numbers of its pieces.
    pub fn read(numbers: impl IntoIterator<Item = u64>) -> Stored {
        let (mut since, mut last) = (None::<u64>, 0);
        for number in numbers {
            since = Some(since.map_or(number, |since| since.min(number)));
            last = last.max(number);
        }
        Stored { since: since.unwrap_or(0), whole_below: last }
    }
}

/// What [`Ring::save`] asks of the store: the pieces to write, by number,
/// and the numbers of the pieces to remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save<'a> {
    pub write: Vec<(u64, &'a str)>,
    pub remove: Range<u64>,
}

/// The most bytes of the event log the browser keeps (D65).
pub const BROWSER_BYTES: usize = 1024 * 1024;
/// The bytes of a piece of the browser's ring (D81): what an urgent event
/// costs to write at most, unless its own line is longer.
pub const PIECE_BYTES: usize = 16 * 1024;
/// The most kept states the browser keeps; the oldest go first, and the
/// reader of a download says which the event log names in vain.
pub const KEPT_FILES: usize = 100;

/// The browser's event log of a tab: a [`Ring`] of the lines of this page
/// load after those of the loads before it, which a reload keeps. The ring
/// drops the oldest lines, and with them, in a long session, the `session`
/// line that says who wrote the rest. So the first line of this page load
/// is kept apart, and a download puts it back in front; the lines dropped
/// are counted, across reloads, and the download says how many.
#[derive(Debug, Clone)]
pub struct PageLog {
    ring: Ring,
    /// Lines dropped before this page load.
    dropped_before: u64,
    /// Lines the ring holds from before this page load.
    restored: u64,
    /// The first line of this page load: its `session` event.
    first: Option<String>,
}

impl PageLog {
    /// The log of a page load whose tab kept `ring`, after `dropped_before`
    /// lines it dropped.
    pub fn resume(ring: Ring, dropped_before: u64) -> PageLog {
        // A stored ring fits its limit, unless the limit shrank.
        let dropped_before = dropped_before + ring.dropped();
        let restored = ring.lines().count() as u64;
        let ring = Ring { dropped: 0, ..ring };
        PageLog { ring, dropped_before, restored, first: None }
    }

    pub fn push(&mut self, line: String) {
        if self.first.is_none() {
            self.first = Some(line.clone());
        }
        self.ring.push(line);
    }

    /// Whether the ring has dropped the first line of this page load.
    fn first_dropped(&self) -> bool {
        self.first.is_some() && self.ring.dropped() > self.restored
    }

    /// Every line dropped since the tab's first page load: what the tab
    /// keeps across a reload, with the ring's pieces.
    pub fn dropped(&self) -> u64 {
        self.dropped_before + self.ring.dropped()
    }

    /// See [`Ring::save`].
    pub fn save(&self, stored: &mut Stored) -> Save<'_> {
        self.ring.save(stored)
    }

    /// The lines of a download: the first line of this page load in front
    /// if the ring dropped it, then the ring; and how many lines are
    /// missing at the head.
    pub fn download(&self) -> (Vec<&str>, u64) {
        let pinned = self.first.as_deref().filter(|_| self.first_dropped());
        let lines = pinned.into_iter().chain(self.ring.lines()).collect();
        (lines, self.dropped())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces a store holds after `saves`, applied in order.
    fn apply(store: &mut std::collections::BTreeMap<u64, String>, save: &Save<'_>) {
        for number in save.remove.clone() {
            store.remove(&number);
        }
        for (number, text) in &save.write {
            store.insert(*number, (*text).to_owned());
        }
    }

    /// Finding 13 of the review R10: the ring dropped the `session` line
    /// first, and nothing said so.
    #[test]
    fn a_page_log_keeps_its_first_line_and_counts_what_it_dropped_across_a_reload() {
        let mut log = PageLog::resume(Ring::new(20, 10), 0);
        for line in ["first", "bbbb", "cccc", "dddd", "eeee"] {
            log.push(line.to_owned());
        }
        let (lines, dropped) = log.download();
        assert_eq!(lines, ["first", "bbbb", "cccc", "dddd", "eeee"], "the first line comes back in front");
        assert_eq!(dropped, 1);

        let mut store = std::collections::BTreeMap::new();
        apply(&mut store, &log.save(&mut Stored::default()));
        let mut again = PageLog::resume(Ring::from_pieces(store, 20, 10), log.dropped());
        again.push("2nd".to_owned());
        let (lines, dropped) = again.download();
        assert_eq!(lines, ["dddd", "eeee", "2nd"], "the first piece went, with the first line of the first load");
        assert_eq!(dropped, 3);
        for line in ["ffff", "gggg", "hhhh"] {
            again.push(line.to_owned());
        }
        assert_eq!(again.download().0.first(), Some(&"2nd"), "this load's first line is kept");
    }

    #[test]
    fn the_oldest_piece_goes_and_the_ring_stays_within_its_limit() {
        let mut ring = Ring::new(20, 10);
        for line in ["aaaa", "bbbb", "cccc", "dddd", "eeee"] {
            ring.push(line.to_owned());
            assert!(ring.bytes() <= 20);
        }
        assert_eq!(ring.lines().collect::<Vec<_>>(), ["cccc", "dddd", "eeee"], "the first piece went whole");
        assert_eq!(ring.dropped(), 2);
        let again = Ring::from_text(&ring.text(), 20, 10);
        assert_eq!(again.lines().collect::<Vec<_>>(), ["cccc", "dddd", "eeee"]);
    }

    #[test]
    fn a_line_longer_than_the_ring_is_cut_at_a_character() {
        let mut ring = Ring::new(6, 4);
        ring.push("ääää".to_owned());
        assert_eq!(ring.text(), "ää\n");
        assert!(ring.bytes() <= 6);
    }

    /// D81: a save writes again only the pieces that changed since the one
    /// before, so a line costs the write of its piece, not of the ring; and
    /// the store holds the ring after every save, across a reload too.
    #[test]
    fn a_save_writes_only_the_pieces_that_changed_and_the_store_holds_the_ring() {
        let mut ring = Ring::new(100, 20);
        let mut stored = Stored::default();
        let mut store = std::collections::BTreeMap::new();
        let line = |n: usize| format!("line {n:03}");
        for n in 0..30 {
            ring.push(line(n));
            let save = ring.save(&mut stored);
            assert!(save.write.len() <= 2, "the last piece, and one closed since the save before: {save:?}");
            assert!(save.write.iter().all(|(_, text)| text.len() <= 20));
            apply(&mut store, &save);
            assert_eq!(store.values().map(String::as_str).collect::<String>(), ring.text(), "after line {n}");
        }
        assert!(ring.dropped() > 0, "the ring ran over and dropped its first pieces");

        let mut again = Ring::from_pieces(store.clone(), 100, 20);
        let mut stored = Stored::read(store.keys().copied());
        assert_eq!(again.text(), ring.text());
        again.push(line(30));
        let save = again.save(&mut stored);
        assert!(save.write.len() <= 2, "after a reload too, only the last pieces: {save:?}");
        apply(&mut store, &save);
        assert_eq!(store.values().map(String::as_str).collect::<String>(), again.text());
    }
}
