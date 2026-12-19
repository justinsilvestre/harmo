//! The text of RESULTS.md, in one place so that it can be revised as a whole. Every number comes from
//! `Figures`; every sentence whose wording depends on the numbers is checked by `Figures::check` first.

use crate::practical::CATEGORIES;
use crate::results::figures::{Figures, whole};

/// Renders RESULTS.md from figures that have passed their checks.
pub fn document(f: &Figures) -> String {
    let [early, settled, every] = &f.rows;
    let row = |name: &str, r: &[f64; CATEGORIES.len()]| {
        let cells: Vec<String> = r.iter().map(|&share| format!(" {}% |", whole(share))).collect();
        format!("| {name} |{}", cells.concat())
    };
    let comparison: Vec<String> = f
        .comparison
        .iter()
        .map(|(name, engine, published)| {
            let published = published.map_or("–".to_string(), |p| format!("{}%", whole(p)));
            format!("| {name} | {}% | {published} |", whole(*engine))
        })
        .collect();
    let [both_key, both_chord, both_full] = f.both_offered;
    format!(
        "# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them, up to four at a time.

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

The first two rows take, at each moment, the best of the readings offered for it. The last row counts every reading offered, each on its own, so its shares are of all the readings offered rather than of the music.

These are the {} pieces we develop on. On {} pieces held back for testing, the best of the readings still offered two bars later is {}% right and {}% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** Two bars after a moment, none of its readings has an acceptable chord for {}% of the music, and none has an acceptable key for {}%.
- **Some of the readings it offers are poor.** Of every reading it still offers two bars later, {}% are unexplained, which matters if a student is shown them as plausible.
- **It drops most of its readings within two bars.** Two quarter notes after a moment, it offers about {} readings of it; two bars later, {} on average.
- **Where two experts disagree, it often offers only one of their readings.** On the {} pieces with two analyses, where the experts differ, it offers both their keys for {}% of the music, both their chords for {}%, and both whole labels for {}%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it still offers two bars later is right or written differently for {}% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for {}%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For {}% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for {}% of these moments, against {}% elsewhere.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's, on the {} test pieces. To compare, we take one of our engine's readings at each moment: the reading ranked first once the whole piece is heard, which is the first of the readings it still holds at the end. Nothing in the engine prefers it to the others it offers, so this comparison stands for one of them and leaves out the rest. On this measure the engine is right for {}% of the music, and higher than AugmentedNet on {} of the {} collections it reports.

| Collection | harmo | AugmentedNet |
|---|---:|---:|
{}

A dash means AugmentedNet reports no figure for that collection.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.
",
        row(
            &format!("The best of the readings it offers as it hears each moment, about {}", f.early_offered_word()),
            early
        ),
        row(
            &format!("The best of the readings it still offers two bars later, {} on average", f.settled_offered_text()),
            settled
        ),
        row("Every reading it still offers two bars later", every),
        f.tune_pieces,
        f.test_pieces,
        whole(f.test_right),
        whole(f.test_unexplained),
        f.no_chord_text(),
        f.no_key_text(),
        whole(every[4]),
        f.early_offered_word(),
        f.settled_offered_text(),
        f.agreement_pieces,
        whole(both_key),
        whole(both_chord),
        whole(both_full),
        one_decimal(f.shared[0]),
        one_decimal(f.shared[1]),
        one_decimal(f.thin),
        whole(f.thin_acceptable),
        whole(f.elsewhere_acceptable),
        f.test_pieces,
        whole(f.test_exact),
        f.higher_than_published,
        f.published,
        comparison.join("\n"),
    )
}

/// Formats a percentage to one decimal place.
fn one_decimal(percent: f64) -> String {
    format!("{percent:.1}")
}
