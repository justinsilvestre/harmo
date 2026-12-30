//! Prints the table of a moment for the terminal.

use super::document::{MomentOutput, ReasonOutput, RowOutput, TableOutput};
use crate::beneath;
use crate::explain::trace::words::Music;
use harmo::score::model::Score;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use harmo_bench::judgements::{Judged, Subject};

/// The last column: why a reading offered is preferred, or that it is only possible.
const PREFERRED: &str = "Preferred";

/// The mark of a step passed.
const PASSED: &str = "✓";

/// Prints the first moment of the tables, then each step in full for the readings `asked` about, and for the experts' the
/// step that stopped them.
pub fn print(tables: &TableOutput, (score, slices): (&Score, &[Slice]), asked: &[Label]) {
    let moment = &tables.moments[0];
    let music = Music { score, slices };
    println!(
        "Readings considered for {}, as heard by {}\n",
        music.where_sounding(moment.slice),
        music.place(moment.given)
    );
    lines(tables, moment).iter().for_each(|line| println!("{line}"));
    println!();
    legend(tables, moment).iter().for_each(|line| println!("{line}"));
    for row in &moment.rows {
        let reading = &tables.readings[row.reading];
        let is_it = |label: &Label| label.key.name() == reading.key && label.figure() == reading.figure;
        let told = match asked.iter().any(is_it) {
            true => &row.reasons[..],
            false if moment.experts.contains(&row.reading) && row.rank.is_none() => {
                &row.reasons[row.reasons.len() - 1..]
            }
            false => continue,
        };
        println!("\n{}:", name(tables, row.reading));
        told.iter().for_each(|&place| println!("- {}", in_full(tables, &tables.reasons[place])));
        if let Some(place) = row.preferred {
            println!("- {PREFERRED} {PASSED} {}", tables.preferences[place].says);
        }
    }
    if let Some(place) = moment.beneath {
        println!("\nThe chord beneath:");
        beneath::lines(&tables.beneath[place], music).iter().for_each(|line| println!("{line}"));
    }
    if let Some(place) = moment.key_beneath {
        println!("\nThe key beneath:");
        let lines = beneath::key_lines(&tables.keys_beneath[place], moment.slice, music);
        lines.iter().for_each(|line| println!("{line}"));
    }
    print_judged(tables);
}

/// Prints what past rounds' judges said of the readings of the moment.
fn print_judged(tables: &TableOutput) {
    if tables.judged.is_empty() {
        return;
    }
    println!("\nJudged blind in past rounds:");
    for judged in &tables.judged {
        let what = match judged.subject {
            Subject::Reading => "",
            Subject::Chord => "the chord ",
            Subject::Key => "the key ",
        };
        println!("- {what}{}: {}", judged.named, judged_words(judged));
        for judgement in &judged.judgements {
            println!("    {}: {} [{}]", judgement.verdict, judgement.reason, judgement.by);
        }
    }
}

/// How many of its judges found a reading wrong: "judged wrong by 2 of 2".
fn judged_words(judged: &Judged) -> String {
    let count = judged.judgements.len();
    match judged.count_wrong() {
        0 => format!("judged not wrong by {count}"),
        wrong => format!("judged wrong by {wrong} of {count}"),
    }
}

/// A step's reason in full, with its source: "Borne out ✗: D of its chord does not sound …".
fn in_full(tables: &TableOutput, reason: &ReasonOutput) -> String {
    let mark = if reason.stops { "✗" } else { PASSED };
    let source = reason.source.map_or(String::new(), |place| format!(" Rule: {}.", tables.sources[place]));
    format!("{} {mark} {}.{source}", tables.steps[reason.step].name, reason.says)
}

/// The lines of the table: the steps, then the readings, those that a step stopped after those offered.
fn lines(tables: &TableOutput, moment: &MomentOutput) -> Vec<String> {
    let steps = tables.steps.iter().map(|step| step.name.to_string());
    let header: Vec<String> = ["Rank".to_string(), "Reading".to_string(), "Chord".to_string()]
        .into_iter()
        .chain(steps)
        .chain([PREFERRED.to_string()])
        .collect();
    let rows: Vec<Vec<String>> =
        moment.rows.iter().map(|row| cells(tables, row, moment.experts.contains(&row.reading))).collect();
    let width = |column: usize| {
        // A reason that ends its row runs on past its column.
        let whole =
            rows.iter().filter(|cells| column + 1 < cells.len()).map(|cells| cells[column].chars().count());
        whole.chain([header[column].chars().count()]).max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..header.len()).map(width).collect();
    let line = |cells: &Vec<String>| {
        let padded = cells.iter().zip(&widths).map(|(cell, &width)| format!("{cell:<width$}"));
        padded.collect::<Vec<_>>().join("  ").trim_end().to_string()
    };
    std::iter::once(line(&header)).chain(rows.iter().map(line)).collect()
}

fn cells(tables: &TableOutput, row: &RowOutput, is_expert: bool) -> Vec<String> {
    let judged = row.judged.iter().map(|&place| &tables.judged[place]);
    let of_reading = judged.filter(|judged| judged.subject == Subject::Reading).map(judged_words);
    let marks: Vec<String> = is_expert.then(|| "expert".to_string()).into_iter().chain(of_reading).collect();
    let mark = if marks.is_empty() { String::new() } else { format!(" ({})", marks.join("; ")) };
    let rank = row.rank.map_or("-".to_string(), |rank| rank.to_string());
    let chord = tables.readings[row.reading].notes.replace(' ', "–");
    let mut cells = vec![rank, format!("{}{mark}", name(tables, row.reading)), chord];
    let reasons: Vec<&ReasonOutput> = row.reasons.iter().map(|&place| &tables.reasons[place]).collect();
    for step in 0..tables.steps.len() {
        match reasons.iter().find(|reason| reason.step == step) {
            Some(reason) if reason.stops => {
                cells.push(format!("✗ {}", reason.short));
                break;
            }
            Some(_) => cells.push(PASSED.to_string()),
            None => cells.push("·".to_string()),
        }
    }
    if let Some(through) = row.through {
        let last = cells.last_mut().expect("a row has cells");
        last.push_str(&format!(", another name of {}", name(tables, through)));
    }
    if row.rank.is_some() {
        let short = row.preferred.map_or("possible", |place| tables.preferences[place].short);
        cells.push(short.to_string());
    }
    cells
}

/// Says what the marks mean, and how many readings the table leaves out.
fn legend(tables: &TableOutput, moment: &MomentOutput) -> Vec<String> {
    let mut lines: Vec<String> =
        tables.steps.iter().map(|step| format!("{}: {}", step.name, step.asks)).collect();
    lines.push(format!(
        "{PREFERRED}: Is there a good reason of its own to prefer it? The others are possible, which doesn't mean wrong"
    ));
    if moment.rows.iter().any(|row| row.through.is_some()) {
        lines.push("·: the step was taken by the reading whose chord this names another way".to_string());
    }
    if moment.others > 0 {
        lines.push(format!(
            "{} other readings stopped at the moment itself, before any interpretation held them (--all lists them)",
            moment.others
        ));
    }
    lines
}

fn name(tables: &TableOutput, reading: usize) -> String {
    let reading = &tables.readings[reading];
    format!("{} in {}", reading.figure, reading.key)
}
