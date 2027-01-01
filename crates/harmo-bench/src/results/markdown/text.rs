//! The text of RESULTS.md, in one place so that it can be revised as a whole. Every number comes from
//! `Figures`; every sentence whose wording depends on the numbers is checked by `Figures::check` first.

use crate::practical::CATEGORIES;
use crate::results::closure::{CollectionClosure, Tally, pooled};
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
    let by_chance = {
        let key = pooled(&f.closure[0]);
        100.0 * key.key_changes_by_chance / key.key_changes.labels.max(1.0)
    };
    let share = |t: Tally| {
        t.found_share().map_or("no labels".to_string(), |s| format!("{}% ({})", whole(s), t.labels))
    };
    let test = pooled(&f.closure[1]);
    let (test_found, test_key_found) = (share(test.cadences_and_phrases()), share(test.key_changes));
    let [six_whole, six_key] = f.six.harmo;
    let [anet_six_whole, anet_six_key] = f.six.augmentednet.unwrap_or([f64::NAN; 2]);
    let third_expert = f
        .third_expert
        .iter()
        .map(|(name, figures)| {
            let cells: String = figures.iter().map(|share| format!(" {}% |", one_decimal(*share))).collect();
            format!("| {name} |{cells}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length. The figures on the readings cover chords and keys only; [cadences, phrase endings and key changes](#cadences-phrase-endings-and-key-changes) are checked separately, further down.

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

## The readings it prefers

Some of the readings offered have a good reason of their own, and harmo marks them as preferred. The first fits the music best; the others have something else to be said for them, for example that the chord of the strong beat goes on under a passing chord. The rest are possible, which doesn't mean wrong. [The design](docs/design/preferred-readings.md) gives the rule and its sources.

| | Readings a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
{}
{}

A preferred reading is more often right: {}% of the preferred readings are doubtful, against {}% of all those offered, so most of them are acceptable. The price is that for {}% of the music an acceptable reading is offered only as a possible one. Marking readings changes nothing in what is offered, so the fall in doubtful readings is not a gain in correct ones.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for {}% of the music, and none has an acceptable key for {}%.
- **Some of the readings it offers are doubtful.** Of all the readings it offers at the end, {}% are unexplained. Of the 40 that two AI judges read (above), both judges found only one as good as the expert's. That matters if a student is shown them as plausible. Readings that no comparison tells apart share a rank. Of the doubtful readings, {}% are ranked above every acceptable reading at their moment, {}% level with the first acceptable one, {}% below it, and {}% are at moments where nothing acceptable is offered. For {}% of the music the first rank holds only doubtful readings: {}% where an acceptable reading is offered further down, and {}% where none is. Counting readings in one rank as level, {}% of the doubtful readings are ranked above at least one acceptable reading of their moment, and {}% of the acceptable readings are ranked below at least one doubtful reading.
- **Where two experts disagree, it offers both their readings for only about half of the music.** On the {} pieces with two analyses, where the experts differ, it offers both their keys for {}% of the music, both their chords for {}%, and both whole labels for {}%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for {}% of the music; without the Mozart and Beethoven variations, for {}%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For {}% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for {}% of these moments, against {}% elsewhere.

## Beside a third expert

Where two experts give exactly the same label, how often would a third expert give it too? We take the square root of how often two experts agree, which assumes that each works independently ([how we measure](docs/measures.md#third-expert)). harmo offers a list and an expert gives one reading, so harmo should offer the shared label at least that often. For the order the comparison is strict, since harmo can rank only one reading first. These are the pieces we develop on that have two analyses; where the two agree, the last four columns give how often harmo does each thing.

| | Experts agree | A third expert | Offered, also written differently | Offered exactly | Before any doubtful reading | Ranked first |
|---|---:|---:|---:|---:|---:|---:|
{}

## Cadences, phrase endings and key changes

The figures above are about chords and keys. harmo also marks where a phrase ends, what kind of cadence ends it (perfect, imperfect, half or deceptive), and where the key changes. We check these on the {} pieces we develop on, against the experts' labels, in the readings it offers at the end of the piece. A label counts as found when some reading it offers has the same event within a quarter note of it; a key change must also be between the same two keys.

How many of the experts' labels we find (the number of labels is in brackets):

{}

How much of what we offer matches none of the experts' labels (in brackets, the number of offers: an event offered at several moments of the piece counts at each):

{}

A dash means the collection has no labels of that kind. Only some collections carry them, so most pieces are not in the first five columns. Collections with fewer than ten pieces are left out of the tables. For a key change, \"matches none\" leaves out the changes an expert marks as a brief excursion to the new key; by luck alone, {}% of the key changes would be found, because a change is offered over a stretch of the piece. On the {} test pieces, we find {} of the cadence and phrase-ending labels, and {} of the key changes.

These figures cannot say how good the cadences are. The experts leave out real cadences, so an event that matches none of their labels is not necessarily wrong. The same holds for key changes and phrase endings. The figures show how far we agree with the experts, and no more.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's. harmo is meant to offer several readings of a moment, so for this comparison alone we take the one it lists first at the end of the piece. We do not claim that reading is the one to prefer.

Counted the way AugmentedNet counts, on the six collections it reports, harmo's first reading is exactly the expert's label for {}% of the music, against AugmentedNet's {}%. On all {} test pieces it is {}%. Some of the experts' labels are corrected here. Among them are chords of the variations that were lost when the analyses were converted to another format, which we have put back. On the labels as published, on which AugmentedNet was scored, harmo's figure is {}% (from a fixed run on {}), still ahead of AugmentedNet. On the key alone AugmentedNet is ahead, {}% to {}%.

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
        preferred_row("All the readings offered", &f.preferred[0]),
        preferred_row("The readings preferred", &f.preferred[1]),
        whole(100.0 * f.preferred[1][1] / f.preferred[1][0]),
        whole(100.0 * f.preferred[0][1] / f.preferred[0][0]),
        one_decimal(f.preferred[0][2] - f.preferred[1][2]),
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
        third_expert,
        f.tune_pieces,
        closure_table(&f.closure[0], Tally::found_share, |t| t.labels),
        closure_table(&f.closure[0], Tally::unmatched_share, |t| t.offered),
        one_decimal(by_chance),
        f.test_pieces,
        test_found,
        test_key_found,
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

/// A row of the table of the readings preferred: two numbers a moment, then four shares.
fn preferred_row(name: &str, figures: &[f64; 6]) -> String {
    let [readings, doubtful, shares @ ..] = figures;
    let shares: Vec<String> = shares.iter().map(|share| format!(" {}% |", one_decimal(*share))).collect();
    format!("| {name} | {readings:.1} | {doubtful:.2} |{}", shares.concat())
}

/// Formats a percentage to one decimal place.
fn one_decimal(percent: f64) -> String {
    format!("{percent:.1}")
}

/// Makes a table with a row for each collection and one for all of them, and a column for each cadence type, for phrase
/// endings and for key changes, each cell a share and, in brackets, the count it is a share of.
fn closure_table(
    rows: &[CollectionClosure],
    share: fn(&Tally) -> Option<f64>,
    count: fn(&Tally) -> f64,
) -> String {
    let cell = |t: &Tally| share(t).map_or("–".to_string(), |s| format!("{}% ({})", whole(s), count(t)));
    let line = |name: &str, row: &CollectionClosure| {
        let cells: Vec<String> = row.columns().into_iter().map(cell).collect();
        format!("| {name} | {} |", cells.join(" | "))
    };
    let mut lines = vec![
        "| Collection | Perfect | Imperfect | Half | Deceptive | Phrase endings | Key changes |".to_string(),
        "|---|---:|---:|---:|---:|---:|---:|".to_string(),
    ];
    lines.extend(rows.iter().map(|row| line(&row.name, row)));
    lines.push(line("All of these", &pooled(rows)));
    lines.join("\n")
}
