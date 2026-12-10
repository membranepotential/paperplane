//! Numbers the player types.
//!
//! The shell's kit has the same rule as `crate::ui::number::typed_number`;
//! the fold screen keeps its own copy until the two branches meet, then
//! uses the kit's.

/// The characters a unit after a number is written in: "mm", "°", "m/s".
fn in_a_unit(character: char) -> bool {
    character.is_alphabetic() || character == '°' || character == '/'
}

/// The number in a text the player typed, such as "50", "50,5", "50 mm",
/// "6°" or "7,5 m/s". The text is trimmed. The number has digits with at
/// most one decimal comma or decimal point, and may start with a sign; a
/// unit may follow, after spaces or not. `None` for anything else, and for
/// a number too large to be finite.
pub fn typed_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let (number, unit) = text.split_at(text.find(in_a_unit).unwrap_or(text.len()));
    if !unit.chars().all(in_a_unit) {
        return None;
    }
    let number = number.trim_end();
    let (sign, digits) = match number.strip_prefix(['-', '−']) {
        Some(digits) => (-1.0, digits),
        None => (1.0, number.strip_prefix('+').unwrap_or(number)),
    };
    let separator = |character: &char| matches!(character, ',' | '.');
    let well_formed = digits.chars().filter(separator).count() <= 1
        && digits.chars().any(|character| character.is_ascii_digit())
        && digits.chars().all(|character| character.is_ascii_digit() || separator(&character));
    if !well_formed {
        return None;
    }
    let value: f64 = digits.replace(',', ".").parse().ok()?;
    Some(sign * value).filter(|value| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_may_have_a_decimal_comma_and_a_unit() {
        let read = [
            ("50", 50.0),
            (" 50 ", 50.0),
            ("50,5", 50.5),
            ("50.5", 50.5),
            ("50 mm", 50.0),
            ("50mm", 50.0),
            ("6°", 6.0),
            ("7,5 m/s", 7.5),
            (",5", 0.5),
            ("-3", -3.0),
            ("−3", -3.0),
        ];
        for (text, number) in read {
            assert_eq!(typed_number(text), Some(number), "{text:?}");
        }
    }

    #[test]
    fn anything_else_is_no_number() {
        let refused = [
            "",
            "mm",
            "abc",
            "1,000.5",
            "1.2.3",
            "5 0",
            "50 mm 3",
            "1e5",
            "inf",
            "NaN",
            "-",
            "50 m2",
            &"9".repeat(400),
        ];
        for text in refused {
            assert_eq!(typed_number(text), None, "{text:?}");
        }
    }
}
