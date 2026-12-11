//! A ring of lines with a limit in bytes: the browser's event log (D65).
//! The oldest lines go first; a line longer than the whole ring is cut, so
//! the ring never holds more than its limit.

use std::collections::VecDeque;

/// Lines, oldest first, at most `limit` bytes with their line ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ring {
    lines: VecDeque<String>,
    bytes: usize,
    limit: usize,
    /// How many lines went out at the front since the ring began.
    dropped: u64,
}

impl Ring {
    pub fn new(limit: usize) -> Ring {
        Ring { lines: VecDeque::new(), bytes: 0, limit, dropped: 0 }
    }

    /// A ring that starts with the lines of `text`, as [`Ring::text`]
    /// wrote them before a reload.
    pub fn from_text(text: &str, limit: usize) -> Ring {
        let mut ring = Ring::new(limit);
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
        self.bytes += line.len() + 1;
        self.lines.push_back(line);
        while self.bytes > self.limit {
            let Some(oldest) = self.lines.pop_front() else { break };
            self.bytes -= oldest.len() + 1;
            self.dropped += 1;
        }
    }

    /// Every line, each ended by a line feed.
    pub fn text(&self) -> String {
        let mut text = String::with_capacity(self.bytes);
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        text
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(String::as_str)
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

/// The most bytes of the event log the browser keeps (D65).
pub const BROWSER_BYTES: usize = 1024 * 1024;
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
    /// The log of a page load whose tab kept `stored` lines, after
    /// `dropped_before` lines it dropped, in a ring of `limit` bytes.
    pub fn resume(stored: Option<&str>, dropped_before: u64, limit: usize) -> PageLog {
        let ring = stored.map_or_else(|| Ring::new(limit), |text| Ring::from_text(text, limit));
        // A stored ring fits its limit, unless the limit shrank.
        let dropped_before = dropped_before + ring.dropped();
        let restored = ring.lines.len() as u64;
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
    /// keeps across a reload, with [`PageLog::text`].
    pub fn dropped(&self) -> u64 {
        self.dropped_before + self.ring.dropped()
    }

    /// The lines the ring holds, to keep across a reload.
    pub fn text(&self) -> String {
        self.ring.text()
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

    /// Finding 13 of the review R10: the ring dropped the `session` line
    /// first, and nothing said so.
    #[test]
    fn a_page_log_keeps_its_first_line_and_counts_what_it_dropped_across_a_reload() {
        let mut log = PageLog::resume(None, 0, 20);
        for line in ["first", "bbbb", "cccc", "dddd", "eeee"] {
            log.push(line.to_owned());
        }
        let (lines, dropped) = log.download();
        assert_eq!(lines, ["first", "bbbb", "cccc", "dddd", "eeee"], "the first line comes back in front");
        assert_eq!(dropped, 1);

        let mut again = PageLog::resume(Some(&log.text()), log.dropped(), 20);
        again.push("2nd".to_owned());
        let (lines, dropped) = again.download();
        assert_eq!(lines, ["cccc", "dddd", "eeee", "2nd"], "the first line of the first load is gone");
        assert_eq!(dropped, 2);
        for line in ["ffff", "gggg", "hhhh"] {
            again.push(line.to_owned());
        }
        assert_eq!(again.download().0.first(), Some(&"2nd"), "this load's first line is kept");
    }

    #[test]
    fn the_oldest_lines_go_and_the_ring_stays_within_its_limit() {
        let mut ring = Ring::new(20);
        for line in ["aaaa", "bbbb", "cccc", "dddd", "eeee"] {
            ring.push(line.to_owned());
            assert!(ring.bytes() <= 20);
        }
        assert_eq!(ring.lines().collect::<Vec<_>>(), ["bbbb", "cccc", "dddd", "eeee"]);
        assert_eq!(ring.dropped(), 1);
        let again = Ring::from_text(&ring.text(), 20);
        assert_eq!(again.lines().collect::<Vec<_>>(), ["bbbb", "cccc", "dddd", "eeee"]);
    }

    #[test]
    fn a_line_longer_than_the_ring_is_cut_at_a_character() {
        let mut ring = Ring::new(6);
        ring.push("ääää".to_owned());
        assert_eq!(ring.text(), "ää\n");
        assert!(ring.bytes() <= 6);
    }
}
