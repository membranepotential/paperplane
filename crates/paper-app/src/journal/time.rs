//! Dates and times of day for the journal, without a crate. The owner
//! names a moment by the time on his clock ("about 14:30"), so every event
//! carries the local time of day (D63), and a session's folder is named by
//! its local start.
//!
//! The rule from days to a date is Howard Hinnant's `civil_from_days`
//! (<https://howardhinnant.github.io/date_algorithms.html>). The local
//! offset from UTC comes, natively on Unix, from the system's time zone
//! file (`/etc/localtime`, or the zone `TZ` names), in the TZif form of RFC
//! 8536; in the browser from `Date`; elsewhere it is 0 and the times are
//! UTC. It is read once, at the start of the session.

/// A moment as a calendar date and a time of day, to the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Civil {
    /// The moment `seconds` after 1970-01-01 00:00:00, in the same time
    /// as the count: UTC for a count in UTC.
    pub fn from_seconds(seconds: i64) -> Civil {
        let days = seconds.div_euclid(86_400);
        let in_day = seconds.rem_euclid(86_400) as u32;
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let day_of_era = z.rem_euclid(146_097);
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
        let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 } as u32;
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Civil { year, month, day, hour: in_day / 3600, minute: in_day / 60 % 60, second: in_day % 60 }
    }

    /// `2026-12-10T15:03:22`.
    pub fn iso(&self) -> String {
        let Civil { year, month, day, hour, minute, second } = self;
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
    }

    /// `15:03:22`.
    pub fn time_of_day(&self) -> String {
        let Civil { hour, minute, second, .. } = self;
        format!("{hour:02}:{minute:02}:{second:02}")
    }

    /// The same as [`Civil::iso`] without colons, which some systems forbid
    /// in file names: `2026-12-10T15-03-22`. Sorting such names sorts by time.
    pub fn file_name(&self) -> String {
        let Civil { year, month, day, hour, minute, second } = self;
        format!("{year:04}-{month:02}-{day:02}T{hour:02}-{minute:02}-{second:02}")
    }
}

/// Seconds since 1970-01-01 00:00:00 UTC, by the system's clock.
pub fn unix_now() -> i64 {
    let since = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}

/// The local time of the machine: its offset from UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wall {
    offset_seconds: i32,
}

impl Wall {
    /// UTC itself.
    pub const UTC: Wall = Wall { offset_seconds: 0 };

    pub fn with_offset_seconds(offset_seconds: i32) -> Wall {
        Wall { offset_seconds }
    }

    /// The machine's local time now. UTC where the offset cannot be found.
    pub fn local() -> Wall {
        Wall { offset_seconds: local_offset(unix_now()).unwrap_or(0) }
    }

    pub fn offset_minutes(self) -> i32 {
        self.offset_seconds / 60
    }

    /// The local date and time of the moment `unix` (seconds in UTC).
    pub fn civil(self, unix: i64) -> Civil {
        Civil::from_seconds(unix.saturating_add(i64::from(self.offset_seconds)))
    }

    /// `2026-12-10T15:03:22+01:00`.
    pub fn local_iso(self, unix: i64) -> String {
        let minutes = self.offset_minutes();
        let sign = if minutes < 0 { '-' } else { '+' };
        let (hours, minutes) = (minutes.abs() / 60, minutes.abs() % 60);
        format!("{}{sign}{hours:02}:{minutes:02}", self.civil(unix).iso())
    }
}

/// The offset of local time from UTC at `unix`, in seconds.
#[cfg(target_arch = "wasm32")]
fn local_offset(unix: i64) -> Option<i32> {
    // `getTimezoneOffset` is UTC minus local time, in minutes.
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(unix as f64 * 1000.0));
    let minutes = date.get_timezone_offset();
    minutes.is_finite().then(|| -(minutes as i32) * 60)
}

#[cfg(all(unix, not(target_arch = "wasm32")))]
fn local_offset(unix: i64) -> Option<i32> {
    // `TZ` may name a zone (`Europe/Berlin`, `:Europe/Berlin`); a rule
    // written out in `TZ` itself is not read, and the zone file counts.
    let named = std::env::var("TZ").ok().map(|zone| zone.trim_start_matches(':').to_owned());
    let zone_file =
        named
            .filter(|zone| !zone.is_empty() && !zone.contains(',') && !zone.contains(".."))
            .map(|zone| {
                if zone.starts_with('/') { zone.into() } else { std::path::Path::new("/usr/share/zoneinfo").join(zone) }
            })
            .filter(|path| path.is_file())
            .unwrap_or_else(|| "/etc/localtime".into());
    tzif_offset(&std::fs::read(zone_file).ok()?, unix)
}

#[cfg(not(any(unix, target_arch = "wasm32")))]
fn local_offset(_unix: i64) -> Option<i32> {
    // Windows asks the system through a call this crate cannot make
    // without `unsafe`; the journal writes UTC there.
    None
}

/// The offset from UTC at `unix` in the time zone file `bytes` (TZif,
/// RFC 8536): the type of the last change at or before `unix`. After the
/// last change in the file the type of that change holds; a file that
/// leaves later changes of summer time to its closing rule (a "slim" file)
/// is then an hour off half the year. The usual "fat" files list changes
/// up to 2037.
pub fn tzif_offset(bytes: &[u8], unix: i64) -> Option<i32> {
    let header = |at: usize| -> Option<[usize; 6]> {
        let counts = bytes.get(at..at + 44)?;
        if &counts[..4] != b"TZif" {
            return None;
        }
        let mut six = [0usize; 6];
        for (index, count) in six.iter_mut().enumerate() {
            let start = 20 + 4 * index;
            *count = u32::from_be_bytes(counts[start..start + 4].try_into().ok()?) as usize;
        }
        Some(six)
    };
    let [is_ut, is_std, leaps, times, types, chars] = header(0)?;
    let version = *bytes.get(4)?;
    // Version 2 and later repeat the data with 64-bit times after the first block.
    let (at, wide) = if version >= b'2' {
        let first = 44 + times * 5 + types * 6 + chars + leaps * 8 + is_std + is_ut;
        (first, true)
    } else {
        (0, false)
    };
    let [_, _, _, times, types, _] = header(at)?;
    let size = if wide { 8 } else { 4 };
    let data = at + 44;
    let index_at = data + times * size;
    let types_at = index_at + times;
    let read_time = |n: usize| -> Option<i64> {
        let raw = bytes.get(data + n * size..data + (n + 1) * size)?;
        Some(if wide {
            i64::from_be_bytes(raw.try_into().ok()?)
        } else {
            i64::from(i32::from_be_bytes(raw.try_into().ok()?))
        })
    };
    let offset_of = |kind: usize| -> Option<i32> {
        if kind >= types {
            return None;
        }
        let raw = bytes.get(types_at + kind * 6..types_at + kind * 6 + 4)?;
        Some(i32::from_be_bytes(raw.try_into().ok()?))
    };
    let mut last = None;
    for n in 0..times {
        if read_time(n)? > unix {
            break;
        }
        last = Some(n);
    }
    match last {
        Some(n) => offset_of(usize::from(*bytes.get(index_at + n)?)),
        // Before the first change, or no changes: the first type.
        None => offset_of(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates_come_out_right() {
        assert_eq!(Civil::from_seconds(0).iso(), "1970-01-01T00:00:00");
        // `date -u -d @1796911402`
        assert_eq!(Civil::from_seconds(1_796_911_402).iso(), "2026-12-10T14:03:22");
        assert_eq!(Civil::from_seconds(951_782_400).iso(), "2000-02-29T00:00:00", "a leap day");
        assert_eq!(Civil::from_seconds(4_107_542_399).iso(), "2100-02-28T23:59:59", "2100 is no leap year");
        let berlin = Wall::with_offset_seconds(3600);
        assert_eq!(berlin.civil(1_796_911_402).file_name(), "2026-12-10T15-03-22");
        assert_eq!(berlin.local_iso(1_796_911_402), "2026-12-10T15:03:22+01:00");
        assert_eq!(Wall::with_offset_seconds(-9000).local_iso(0), "1969-12-31T21:30:00-02:30");
        assert_eq!(berlin.civil(1_796_911_402).time_of_day(), "15:03:22");
    }

    /// A TZif file of version 2 with two changes: winter (+1 h) and summer (+2 h).
    fn tzif(changes: &[(i64, u8)]) -> Vec<u8> {
        let block = |wide: bool| {
            let mut out = b"TZif2".to_vec();
            out.extend([0u8; 15]);
            for count in [0u32, 0, 0, changes.len() as u32, 2, 4] {
                out.extend(count.to_be_bytes());
            }
            for (time, _) in changes {
                if wide {
                    out.extend(time.to_be_bytes());
                } else {
                    out.extend((*time as i32).to_be_bytes());
                }
            }
            out.extend(changes.iter().map(|(_, kind)| *kind));
            for (offset, dst, name) in [(3600i32, 0u8, 0u8), (7200, 1, 0)] {
                out.extend(offset.to_be_bytes());
                out.extend([dst, name]);
            }
            out.extend(b"CET\0");
            out
        };
        let mut file = block(false);
        file.extend(block(true));
        file.extend(b"\nCET-1CEST,M3.5.0,M10.5.0/3\n");
        file
    }

    #[test]
    fn the_offset_follows_the_last_change_of_the_zone_file() {
        let file = tzif(&[(1_000, 1), (2_000, 0)]);
        assert_eq!(tzif_offset(&file, 500), Some(3600), "before the first change");
        assert_eq!(tzif_offset(&file, 1_500), Some(7200));
        assert_eq!(tzif_offset(&file, 2_000), Some(3600));
        assert_eq!(tzif_offset(b"not a zone", 0), None);
    }
}
