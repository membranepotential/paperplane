//! Which old sessions go (D65): a pure function of the session folders
//! found. The folder sink reads the folder and removes what this says.

/// The most sessions kept, the one that starts included.
pub const KEEP_SESSIONS: usize = 30;
/// The most bytes all sessions together keep. The newest session is kept
/// whatever its size.
pub const KEEP_BYTES: u64 = 512 * 1024 * 1024;

/// The limits of [`to_remove`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub sessions: usize,
    pub bytes: u64,
}

impl Limits {
    pub const DEFAULT: Limits = Limits { sessions: KEEP_SESSIONS, bytes: KEEP_BYTES };
}

/// A folder found next to the session folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub bytes: u64,
}

/// Whether `name` is the name of a session's folder: its start in local
/// time, as `2026-12-10T15-03-22`, and maybe `-2`, `-3` for a second
/// session in the same second. Nothing else is ever removed.
pub fn is_session(name: &str) -> bool {
    let Some((stamp, rest)) = name.split_at_checked(19) else { return false };
    let shape = stamp.bytes().enumerate().all(|(index, byte)| match index {
        4 | 7 | 13 | 16 => byte == b'-',
        10 => byte == b'T',
        _ => byte.is_ascii_digit(),
    });
    let suffix = rest.is_empty()
        || rest.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    shape && suffix
}

/// The sessions to remove: the oldest beyond `limits.sessions`, and the
/// oldest while all of them are larger than `limits.bytes`. Never
/// `current`, and nothing that is not a session.
pub fn to_remove(found: &[Found], current: &str, limits: Limits) -> Vec<String> {
    let mut sessions: Vec<&Found> = found.iter().filter(|found| is_session(&found.name)).collect();
    // Newest first; the one that starts before all others.
    sessions.sort_by(|a, b| (b.name == current).cmp(&(a.name == current)).then_with(|| b.name.cmp(&a.name)));
    let mut count = 0;
    let mut bytes = 0u64;
    sessions
        .into_iter()
        .filter(|session| {
            count += 1;
            bytes = bytes.saturating_add(session.bytes);
            let keep = session.name == current || (count <= limits.sessions && bytes <= limits.bytes);
            !keep
        })
        .map(|session| session.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, megabytes: u64) -> Found {
        Found { name: name.to_owned(), bytes: megabytes << 20 }
    }

    #[test]
    fn only_session_names_count() {
        assert!(is_session("2026-12-10T15-03-22"));
        assert!(is_session("2026-12-10T15-03-22-2"));
        for name in [
            "latest",
            "2026-12-10T15:03:22",
            "2026-12-10T15-03-22-",
            "2026-12-10T15-03-22x",
            "2026-12-10",
            "",
            "äääääääääää",
        ] {
            assert!(!is_session(name), "{name:?}");
        }
    }

    #[test]
    fn the_oldest_go_by_count_and_by_size_but_never_the_current_one() {
        let limits = Limits { sessions: 3, bytes: 100 << 20 };
        let all = [
            found("2026-12-01T10-00-00", 10),
            found("2026-12-02T10-00-00", 10),
            found("2026-12-03T10-00-00", 10),
            found("2026-12-04T10-00-00", 10),
            found("notes", 999),
        ];
        assert_eq!(to_remove(&all, "2026-12-04T10-00-00", limits), ["2026-12-01T10-00-00"]);

        let large =
            [found("2026-12-01T10-00-00", 30), found("2026-12-02T10-00-00", 60), found("2026-12-03T10-00-00", 50)];
        assert_eq!(
            to_remove(&large, "2026-12-03T10-00-00", limits),
            ["2026-12-02T10-00-00", "2026-12-01T10-00-00"],
            "the newest older one goes once the sum passes the limit, and every older one after it"
        );
        let huge = [found("2026-12-01T10-00-00", 1), found("2026-12-05T10-00-00", 500)];
        assert_eq!(to_remove(&huge, "2026-12-05T10-00-00", limits), ["2026-12-01T10-00-00"], "the current one stays");
    }
}
