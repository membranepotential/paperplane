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

#[cfg(test)]
mod tests {
    use super::*;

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
