//! Restores measure numbers that a score file writes out of sequence by mistake.
//!
//! Some files in the chorale corpus number a few bars, usually the two halves of a bar split by a repeat sign,
//! with large numbers from some other count ("185", "186" in place of 8 and 9),
//! while the numbering before and after those bars runs on as if they had been numbered in sequence.
//! A printed score shows the numbers in sequence, so these runs take them back.
//! Numbering that restarts, skips, or carries a suffix ("12a", "X1") stays as written.

use super::model::Measure;

/// Renumbers each run of measures whose numbers jump ahead and then fall back to where the count would have been.
pub fn restore_stray_numbers(measures: &mut [Measure]) {
    let mut index = 1;
    while index < measures.len() {
        index = match stray_run(measures, index) {
            Some((end, shift)) => {
                renumber(&mut measures[index..end], shift);
                end
            }
            None => index + 1,
        };
    }
}

/// Returns the end of the stray run starting at `start`, and how far to move its numbers, if one starts there.
/// A run is stray when its first number jumps more than one ahead of the measure before,
/// its numbers go up by at most one at a time, and the measure after it continues from the run moved back.
fn stray_run(measures: &[Measure], start: usize) -> Option<(usize, i64)> {
    let before = leading_number(&measures[start - 1].number)?;
    let first = plain_number(&measures[start].number)?;
    if first <= before + 1 {
        return None;
    }
    let mut last = first;
    let mut end = start + 1;
    while let Some(number) = measures.get(end).and_then(|m| plain_number(&m.number)) {
        if number != last && number != last + 1 {
            break;
        }
        last = number;
        end += 1;
    }
    let shift = before + 1 - first;
    let after = leading_number(&measures.get(end)?.number)?;
    (after == last + shift + 1).then_some((end, shift))
}

fn renumber(measures: &mut [Measure], shift: i64) {
    for measure in measures {
        let number = plain_number(&measure.number).unwrap_or_default();
        measure.number = (number + shift).to_string();
    }
}

/// The number of a measure numbered with digits alone.
fn plain_number(number: &str) -> Option<i64> {
    number.parse().ok().filter(|_| number.chars().all(|c| c.is_ascii_digit()))
}

/// The digits a measure number starts with, as in "12" of "12a".
fn leading_number(number: &str) -> Option<i64> {
    let digits: String = number.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}
