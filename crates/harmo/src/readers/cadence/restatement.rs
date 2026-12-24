//! Whether the music that begins at a moment restates music heard earlier, as the consequent of a period
//! restates the beginning of its antecedent (`cadence.restated_beginning`).

use super::detector::Moment;
use super::reader::endings_heard_by;
use crate::score::slicing::Slice;

/// How long a stretch is compared, in quarter notes: as far as the listener hears ahead of a moment.
const COMPARED: f64 = 2.0;

/// The distances, in bars, at which a restatement is looked for: the lengths of ideas and phrases.
const BARS_BACK: [usize; 4] = [2, 4, 8, 16];

/// The fewest note onsets that can be recognized as a restatement.
pub(super) const FEWEST_ONSETS: usize = 3;

/// The fewest different pitches that can be recognized as a restatement.
const FEWEST_PITCHES: usize = 3;

/// The smallest share of the note onsets of the two stretches, taken together, that both must have.
const SHARED: f64 = 0.6;

/// How near a cadence's arrival earlier music counts as that ending, in quarter notes.
const NEAR_ENDING: f64 = 1.0;

/// How soon after a cadence's arrival, or after the start of the piece, music counts as the beginning of a
/// phrase, in quarter notes.
const AFTER_ENDING: f64 = 4.0;

/// The fineness of the time grid on which onsets are compared, in steps per quarter note.
const STEPS: f64 = 24.0;

/// A note onset: when it begins after the start of its stretch, in steps, and its pitch.
pub(super) type Onset = (i64, i32);

/// Returns whether a restatement begins at slice `at`: the music from there restates the music that began
/// a phrase length earlier (2, 4, 8 or 16 bars before, at the same point in the bar) or the opening of the
/// piece, with the same pitches at the same times in most of the notes of both. The earlier music must
/// itself be a beginning: it is not where a cadence of the reading arrived, and the music just before the
/// slice does not restate what came before it, as it does when a whole passage is repeated with its
/// cadence. Only the music heard by the time the moment is judged is compared.
pub(super) fn begins_restatement(moment: &Moment, at: usize) -> bool {
    let slices = moment.slices;
    let start = slices[at].start;
    let length = COMPARED.min(moment.heard_until - start);
    let heard = onsets(slices, start, length);
    if !is_recognizable(&heard) || ends_under_fermata(slices, at, length) {
        return false;
    }
    let before = onsets(slices, start - COMPARED, COMPARED);
    let endings = endings_heard_by(moment.endings, slices, start + length);
    let is_ending = |time: f64| endings.iter().any(|ending| (ending - time).abs() <= NEAR_ENDING);
    let follows_ending = |time: f64| {
        time <= slices[0].start + AFTER_ENDING
            || endings.iter().any(|ending| time > *ending && time - ending <= AFTER_ENDING)
    };
    let begins_at = |earlier: f64| {
        !is_ending(earlier)
            && follows_ending(earlier)
            && shared(&heard, &onsets(slices, earlier, length)) >= SHARED
            && shared(&before, &onsets(slices, earlier - COMPARED, COMPARED)) < SHARED
    };
    earlier_starts(slices, at).any(begins_at)
}

/// Returns whether a stretch has enough notes, of enough different pitches, to be recognized when it
/// returns: a repeated note or a single interval returns everywhere.
fn is_recognizable(heard: &[Onset]) -> bool {
    let mut pitches: Vec<i32> = heard.iter().map(|&(_, pitch)| pitch).collect();
    pitches.sort_unstable();
    pitches.dedup();
    heard.len() >= FEWEST_ONSETS && pitches.len() >= FEWEST_PITCHES
}

/// Returns whether a fermata ends within the `length` quarter notes heard from slice `at`: the music there
/// is marked as the end of a phrase.
pub(super) fn ends_under_fermata(slices: &[Slice], at: usize, length: f64) -> bool {
    let end = slices[at].start + length + 1e-6;
    slices[at..].iter().take_while(|s| s.start <= end).any(|s| s.phrase > slices[at].phrase)
}

/// Returns the times at which the music restated at slice `at` may have begun.
fn earlier_starts(slices: &[Slice], at: usize) -> impl Iterator<Item = f64> + '_ {
    let measure = slices[at].measure;
    let into_bar = slices[at].start - measure_start(slices, measure).unwrap_or(slices[at].start);
    let opening = [0, 1].into_iter().filter(move |&first| first + BARS_BACK[3] < measure);
    let back = BARS_BACK.into_iter().filter_map(move |bars| measure.checked_sub(bars));
    back.chain(opening).filter_map(move |earlier| Some(measure_start(slices, earlier)? + into_bar))
}

/// Returns when the first slice of a measure begins.
fn measure_start(slices: &[Slice], measure: usize) -> Option<f64> {
    let first = slices.get(slices.partition_point(|s| s.measure < measure))?;
    (first.measure == measure).then_some(first.start)
}

/// Returns the notes that begin within `length` quarter notes of `start`, in order.
pub(super) fn onsets(slices: &[Slice], start: f64, length: f64) -> Vec<Onset> {
    let first = slices.partition_point(|s| s.start < start - 1e-6);
    let stretch = slices[first..].iter().take_while(|s| s.start < start + length - 1e-6);
    let mut found: Vec<Onset> = stretch
        .flat_map(|s| {
            let step = ((s.start - start) * STEPS).round() as i64;
            s.notes.iter().filter(|note| note.attacked).map(move |note| (step, note.midi))
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Returns the share of the onsets of two stretches, taken together, that both have.
fn shared(a: &[Onset], b: &[Onset]) -> f64 {
    let both = a.iter().filter(|onset| b.binary_search(onset).is_ok()).count();
    let either = a.len() + b.len() - both;
    if either == 0 { 0.0 } else { both as f64 / either as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readers::cadence::CadenceKind;
    use crate::readers::cadence::reader::Arrival;
    use crate::score::slicing::SliceNote;

    /// Returns one-bar slices, a quarter note each, whose bars sound the given pitches on each beat.
    fn bars(pitches: &[[i32; 4]]) -> Vec<Slice> {
        let beat = |measure: usize, beat: usize, midi: i32| Slice {
            start: (measure * 4 + beat) as f64,
            duration: 1.0,
            notes: [midi - 12, midi]
                .map(|midi| SliceNote {
                    tpc: 0,
                    midi,
                    attacked: true,
                    onset_level: 4,
                    part: 0,
                    voice: 1,
                    melody: false,
                })
                .to_vec(),
            measure,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        let bar = |(measure, bar): (usize, [i32; 4])| (0..4).map(move |i| beat(measure, i, bar[i]));
        pitches.iter().copied().enumerate().flat_map(bar).collect()
    }

    /// Returns whether a restatement begins at slice `at`, after perfect authentic cadences arriving on the
    /// given slices, each heard `lag` quarter notes after it arrives.
    fn begins_after(slices: &[Slice], at: usize, heard_until: f64, (endings, lag): (&[usize], f64)) -> bool {
        let arrival =
            |&slice: &usize| Arrival { slice, kind: CadenceKind::Pac, heard_at: slices[slice].start + lag };
        let endings: Vec<Arrival> = endings.iter().map(arrival).collect();
        begins_restatement(&Moment { segments: &[], index: 0, slices, heard_until, endings: &endings }, at)
    }

    fn begins(slices: &[Slice], at: usize, heard_until: f64, endings: &[usize]) -> bool {
        begins_after(slices, at, heard_until, (endings, 2.0))
    }

    const IDEA: [i32; 4] = [60, 64, 67, 72];
    const OTHER: [i32; 4] = [62, 65, 69, 74];

    #[test]
    fn the_bar_that_returns_four_bars_later_is_a_restatement() {
        let slices = bars(&[IDEA, OTHER, OTHER, OTHER, IDEA]);
        assert!(begins(&slices, 16, f64::INFINITY, &[]));
    }

    #[test]
    fn a_bar_of_other_music_is_no_restatement() {
        let slices = bars(&[IDEA, OTHER, IDEA, IDEA, [61, 63, 66, 70]]);
        assert!(!begins(&slices, 16, f64::INFINITY, &[]));
    }

    #[test]
    fn a_passage_repeated_whole_begins_no_restatement_in_its_middle() {
        let slices = bars(&[OTHER, IDEA, OTHER, IDEA]);
        assert!(!begins(&slices, 12, f64::INFINITY, &[]));
    }

    const FIRST: [i32; 4] = [61, 63, 66, 70];
    const SECOND: [i32; 4] = [59, 62, 65, 67];

    #[test]
    fn the_return_of_music_that_followed_an_ending_is_a_restatement() {
        let slices = bars(&[OTHER, OTHER, FIRST, IDEA, SECOND, IDEA]);
        assert!(begins(&slices, 20, f64::INFINITY, &[10]));
    }

    #[test]
    fn an_ending_not_yet_heard_marks_no_beginning() {
        let slices = bars(&[OTHER, OTHER, FIRST, IDEA, SECOND, IDEA]);
        assert!(!begins_after(&slices, 20, f64::INFINITY, (&[10], 20.0)));
    }

    #[test]
    fn music_not_yet_heard_is_not_compared() {
        let slices = bars(&[IDEA, OTHER, OTHER, OTHER, IDEA]);
        assert!(!begins(&slices, 16, 17.0, &[]));
    }
}
