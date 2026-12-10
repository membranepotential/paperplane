//! The two rules for numbers as text: how a number the player types is
//! read, and how a number is written for the player to read.
//!
//! The owner writes German, so a decimal comma counts as much as a decimal
//! point, and a player who types the unit the field shows ("50 mm", "6°",
//! "7,5 m/s") is understood too. Every number field of the kit reads its
//! text with [`typed_number`]. Every number the interface shows is written
//! with [`shown_number`], also the number in a field.

/// The number in `text`, or `None` for text that is no finite number.
///
/// The rule:
///
/// - Spaces around the text do not count.
/// - The number may have a sign (`-`, `+`, or the minus sign `−`) and one
///   decimal separator, a point or a comma: `7.5` and `7,5` are the same.
///   Two separators, such as `1.000,5`, are no number.
/// - A unit may follow, after spaces or without: letters, `°`, `/`, and the
///   superscripts `²` and `³`, as in `50 mm`, `6°`, `7,5 m/s`, `80 g/m²`.
///   The unit is not checked against the field's own.
/// - `nan`, `inf` and numbers beyond the range of `f64` (`1e400`) are no
///   number: a field keeps its value instead of taking one of its ends.
pub fn typed_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let unit_starts = text.find(|c: char| !is_number_char(c)).unwrap_or(text.len());
    let (number, unit) = text.split_at(unit_starts);
    if !unit.trim_start().chars().all(is_unit_char) {
        return None;
    }
    let separators = number.chars().filter(|&c| c == '.' || c == ',').count();
    if separators > 1 {
        return None;
    }
    let number: String = number
        .chars()
        .map(|c| {
            if c == ',' {
                '.'
            } else if c == '−' {
                '-'
            } else {
                c
            }
        })
        .collect();
    number.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// `value` as the player reads it, with `decimals` digits after the point,
/// such as "7.5" or "12". A value that rounds to zero is written without a
/// sign: "0.0", never "-0.0". Rust's `{:.1}` keeps the minus of a small
/// negative value, and a readout such as "-0°" reads as a fault.
pub fn shown_number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    match text.strip_prefix('-') {
        Some(magnitude) if magnitude.chars().all(|c| c == '0' || c == '.') => magnitude.to_owned(),
        _ => text,
    }
}

fn is_number_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | '−')
}

fn is_unit_char(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '°' | '/' | '²' | '³')
}

#[cfg(test)]
mod tests {
    use super::{shown_number, typed_number};

    #[test]
    fn a_number_is_shown_with_its_decimals_and_never_as_a_negative_zero() {
        let shown = [
            (7.46, 1, "7.5"),
            (-7.46, 1, "-7.5"),
            (12.4, 0, "12"),
            (-0.04, 1, "0.0"),
            (-0.4, 0, "0"),
            (-0.0, 2, "0.00"),
            (-0.06, 1, "-0.1"),
            (-10.0, 0, "-10"),
        ];
        for (value, decimals, text) in shown {
            assert_eq!(shown_number(value, decimals), text, "{value} with {decimals} decimals");
        }
    }

    #[test]
    fn numbers_are_read_with_a_point_or_a_comma_and_with_a_unit() {
        let read = [
            ("50", 50.0),
            (" 7.5 ", 7.5),
            ("7,5", 7.5),
            ("-3", -3.0),
            ("−3,25", -3.25),
            ("+2", 2.0),
            (",5", 0.5),
            ("50 mm", 50.0),
            ("50mm", 50.0),
            ("6°", 6.0),
            ("7,5 m/s", 7.5),
            ("80 g/m²", 80.0),
            ("12.5   s", 12.5),
        ];
        for (text, number) in read {
            assert_eq!(typed_number(text), Some(number), "{text:?}");
        }
    }

    #[test]
    fn text_that_is_no_finite_number_is_none() {
        let refused = [
            "", "  ", "mm", "nan", "inf", "-inf", "1e400", "1e3", "1.000,5", "1,2,3", "7.5.1", "1-2", "5 m 3", "-",
            "5%",
        ];
        for text in refused {
            assert_eq!(typed_number(text), None, "{text:?}");
        }
    }
}
