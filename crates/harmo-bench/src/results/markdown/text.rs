//! The text of RESULTS.md, in one place so that it can be revised as a whole. Every number comes from
//! `Figures`; every sentence whose wording depends on the numbers is checked by `Figures::check` first.

use crate::practical::CATEGORIES;
use crate::results::figures::{Figures, whole};

/// Renders RESULTS.md from figures that have passed their checks.
// The comparison with AugmentedNet is left out until readings are ordered again: it rests on the reading ranked first.
pub fn document(f: &Figures) -> String {
    let [end, every, two_bars] = &f.rows;
    let row = |name: &str, r: &[f64; CATEGORIES.len()]| {
        let cells: Vec<String> = r.iter().map(|&share| format!(" {}% |", whole(share))).collect();
        format!("| {name} |{}", cells.concat())
    };
    let [both_key, both_chord, both_full] = f.both_offered;
    format!(
        "# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length.

## How good the readings are

We sort each reading into five groups, by what the textbooks say of the way it differs from the expert's:

- **Right:** the label an expert wrote.
- **Same reading, written differently:** the expert's reading in another notation, for example a cadential six-four written as the tonic six-four, I64, where the expert wrote V64.
- **A defensible alternative:** another answer to a question the textbooks leave open, where the notes allow it, such as placing a key change a chord earlier, or V7 where the expert wrote V for a chord whose seventh sounds only briefly.
- **Against a tendency:** a reading the textbooks call less usual rather than wrong, such as a whole passage in the parallel minor where a single borrowed chord is more usual.
- **Unexplained:** a difference that no source accounts for, or one against what the sources fix. Not all of these are mistakes; many are readings a musician would also accept.

The first three groups are acceptable.

| | Right | Written differently | Defensible | Tendency | Unexplained |
|---|---:|---:|---:|---:|---:|
{}
{}
{}

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening.

These are the {} pieces we develop on. On {} pieces held back for testing, the best of the readings offered at the end is {}% right and {}% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for {}% of the music, and none has an acceptable key for {}%.
- **Some of the readings it offers are poor.** Of all the readings it offers at the end, {}% are unexplained, which matters if a student is shown them as plausible.
- **It loses good readings as the piece goes on.** Two bars after a moment, one of its readings is acceptable for {}% of the music; at the end of the piece, for {}%. The good readings it drops on the way show where its reasoning goes wrong.
- **Where two experts disagree, it often offers only one of their readings.** On the {} pieces with two analyses, where the experts differ, it offers both their keys for {}% of the music, both their chords for {}%, and both whole labels for {}%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for {}% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for {}%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For {}% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for {}% of these moments, against {}% elsewhere.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.
",
        row(
            &format!("The best of the readings it offers at the end of the piece, {} on average", one_decimal(f.end_offered)),
            end
        ),
        row("Every reading it offers at the end of the piece", every),
        row(
            &format!("The best of the readings it offers two bars after each moment, {} on average", one_decimal(f.two_bars_offered)),
            two_bars
        ),
        f.tune_pieces,
        f.test_pieces,
        whole(f.test_right),
        whole(f.test_unexplained),
        f.no_chord_text(),
        f.no_key_text(),
        whole(every[4]),
        one_decimal(f.two_bars_acceptable),
        one_decimal(f.end_acceptable),
        f.agreement_pieces,
        whole(both_key),
        whole(both_chord),
        whole(both_full),
        one_decimal(f.shared[0]),
        one_decimal(f.shared[1]),
        one_decimal(f.thin),
        whole(f.thin_acceptable),
        whole(f.elsewhere_acceptable),
    )
}

/// Formats a percentage to one decimal place.
fn one_decimal(percent: f64) -> String {
    format!("{percent:.1}")
}
