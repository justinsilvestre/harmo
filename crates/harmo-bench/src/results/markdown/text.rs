//! The text of RESULTS.md, in one place so that it can be revised as a whole. Every number comes from
//! `Figures`; every sentence whose wording depends on the numbers is checked by `Figures::check` first.

use crate::practical::CATEGORIES;
use crate::results::figures::{Figures, PUBLISHED_LABELS_DATE, PUBLISHED_LABELS_FIGURE, whole};

/// Renders RESULTS.md from figures that have passed their checks.
pub fn document(f: &Figures) -> String {
    let [end, every, two_bars] = &f.rows;
    let row = |name: &str, r: &[f64; CATEGORIES.len()]| {
        let cells: Vec<String> = r.iter().map(|&share| format!(" {}% |", whole(share))).collect();
        format!("| {name} |{}", cells.concat())
    };
    let [both_key, both_chord, both_full] = f.both_offered;
    let comparison: Vec<String> = f
        .collections
        .iter()
        .map(|c| {
            let [whole_label, key] = c.harmo;
            let [anet_whole, anet_key] = c.augmentednet.map_or(["–".to_string(), "–".to_string()], |a| {
                a.map(|p| format!("{}%", one_decimal(p)))
            });
            format!(
                "| {} | {}% | {anet_whole} | {}% | {anet_key} |",
                c.name,
                one_decimal(whole_label),
                one_decimal(key)
            )
        })
        .collect();
    let [six_whole, six_key] = f.six.harmo;
    let [anet_six_whole, anet_six_key] = f.six.augmentednet.unwrap_or([f64::NAN; 2]);
    format!(
        "# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length.

## How good the readings are

We sort each reading into five groups, by what the textbooks say of the way it differs from the expert's:

- **Right:** the label an expert wrote.
- **Same reading, written differently:** the expert's reading in another notation, for example a cadential six-four written as the tonic six-four, I64, where the expert wrote V64.
- **A defensible alternative:** another answer to a question the textbooks leave open, where the notes allow it, such as placing a key change a chord earlier, or V7 where the expert wrote V for a chord whose seventh enters partway through.
- **Against a tendency:** a reading the textbooks call less usual rather than wrong, such as a whole passage in the parallel minor where a single borrowed chord is more usual.
- **Unexplained:** a difference that no source accounts for, or one against what the sources fix. This is a ceiling on what is wrong, not a count of mistakes. To see how many are wrong, two AI judges each read 40 of them without knowing how we had sorted them (`tools/practical/earned/scheme10/readings`). Both called 26 wrong, and one of the two called 4 more wrong.

The first three groups are acceptable.

| | Right | Written differently | Defensible | Tendency | Unexplained |
|---|---:|---:|---:|---:|---:|
{}
{}
{}

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening. It does about as well at both: one of its readings is acceptable for {}% of the music at the end of the piece, and for {}% two bars after each moment.

These are the {} pieces we develop on. On {} pieces held back for testing, the best of the readings offered at the end is {}% right and {}% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for {}% of the music, and none has an acceptable key for {}%.
- **Some of the readings it offers are doubtful.** Of all the readings it offers at the end, {}% are unexplained. Of the 40 that two AI judges read (above), both judges found only one as good as the expert's. That matters if a student is shown them as plausible. Readings that no comparison tells apart share a rank. Of the doubtful readings, {}% are ranked above every acceptable reading at their moment, {}% level with the first acceptable one, {}% below it, and {}% are at moments where nothing acceptable is offered. For {}% of the music the first rank holds only doubtful readings: {}% where an acceptable reading is offered further down, and {}% where none is. Counting readings in one rank as level, {}% of the doubtful readings are ranked above at least one acceptable reading of their moment, and {}% of the acceptable readings are ranked below at least one doubtful reading.
- **Where two experts disagree, it often offers only one of their readings.** On the {} pieces with two analyses, where the experts differ, it offers both their keys for {}% of the music, both their chords for {}%, and both whole labels for {}%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for {}% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for {}%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For {}% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for {}% of these moments, against {}% elsewhere.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's. harmo is meant to offer several readings of a moment, so for this comparison alone we take the one it lists first at the end of the piece. We do not claim that reading is the one to prefer.

Counted the way AugmentedNet counts, on the six collections it reports, harmo's first reading is exactly the expert's label for {}% of the music, against AugmentedNet's {}%. On all {} test pieces it is {}%. Some of the experts' labels are corrected here; on the labels as published, harmo's figure is {}% (from a fixed run on {}). On the key alone AugmentedNet is ahead, {}% to {}%. Overall the two are about level.

| Collection | harmo, whole label | AugmentedNet, whole label | harmo, key alone | AugmentedNet, key alone |
|---|---:|---:|---:|---:|
{}
| The six collections AugmentedNet reports | {}% | {}% | {}% | {}% |

A dash means AugmentedNet reports no figure for that collection. For the variations, both analyses of each piece count, as AugmentedNet counts them.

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
        one_decimal(f.end_acceptable),
        one_decimal(f.two_bars_acceptable),
        f.tune_pieces,
        f.test_pieces,
        whole(f.test_right),
        whole(f.test_unexplained),
        f.no_chord_text(),
        f.no_key_text(),
        whole(every[4]),
        one_decimal(f.standing[0]),
        one_decimal(f.standing[1]),
        one_decimal(f.standing[2]),
        one_decimal(f.standing[3]),
        one_decimal(f.first_doubtful[0] + f.first_doubtful[1]),
        one_decimal(f.first_doubtful[0]),
        one_decimal(f.first_doubtful[1]),
        one_decimal(f.above_some),
        one_decimal(f.below_some),
        f.agreement_pieces,
        whole(both_key),
        whole(both_chord),
        whole(both_full),
        one_decimal(f.shared[0]),
        one_decimal(f.shared[1]),
        one_decimal(f.thin),
        whole(f.thin_acceptable),
        whole(f.elsewhere_acceptable),
        one_decimal(six_whole),
        one_decimal(anet_six_whole),
        f.test_pieces,
        one_decimal(f.test_exact),
        one_decimal(PUBLISHED_LABELS_FIGURE),
        PUBLISHED_LABELS_DATE,
        one_decimal(anet_six_key),
        one_decimal(six_key),
        comparison.join("\n"),
        one_decimal(six_whole),
        one_decimal(anet_six_whole),
        one_decimal(six_key),
        one_decimal(anet_six_key),
    )
}

/// Formats a percentage to one decimal place.
fn one_decimal(percent: f64) -> String {
    format!("{percent:.1}")
}
