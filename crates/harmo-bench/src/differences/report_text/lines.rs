//! Prints the music where one pitch class sounds, by texture: how much there is, how the reading ranked first at the end
//! fares there, how the analyst and the reading ranked first at the end label it, and how much of the error lies there.

use crate::differences::line::tally::{Labelling, TextureCounts};
use crate::differences::line::texture::{BRIEF_QUARTERS, LINE_TEXTURES};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;

/// Prints, for every set, the share of frames in each texture and the share of the key split's error there.
pub fn print_lines_overview(sets: &[SetDifferences]) {
    println!(
        "\nmusic where one pitch class sounds, by texture (% of frames; key error: % of the key split's error part)"
    );
    let columns: String = LINE_TEXTURES.iter().map(|t| format!("{:>16}", t.name())).collect();
    println!("{:<28}{columns} {:>8} {:>10}", "set", "all", "key error");
    for set in sets {
        let shares: String = LINE_TEXTURES
            .iter()
            .map(|t| format!("{:>16.1}", percent(texture(set, t.name()).frames, set.frames)))
            .collect();
        let all = all_textures(set);
        let key_error = percent(all.key_error, set.key_split.total().error);
        println!("{:<28}{shares} {:>8.1} {key_error:>10.1}", set.name, percent(all.frames, set.frames));
    }
}

/// Prints the accuracy, labelling and error of each texture on one set, and the stretches with most key error.
pub fn print_lines(set: &SetDifferences) {
    println!(
        "\none pitch class sounding, by texture (single line and unison last {BRIEF_QUARTERS} quarter note or more; % of the texture's frames where the reading ranked first at the end has the main expert's key, chord or whole label, is right or written differently, or has the key right or written differently, and where the reading ranked first at the time has the key right and the whole label right)"
    );
    println!(
        "  {:<16} {:>8} {:>6} {:>6} {:>6} {:>6} {:>28} {:>32} {:>21} {:>17}",
        "texture",
        "frames",
        "% set",
        "key",
        "chord",
        "right",
        "right or written differently",
        "key right or written differently",
        "key right at the time",
        "right at the time"
    );
    for (name, c) in rows(set) {
        let rate = |part: u64| percent(part, c.frames);
        println!(
            "  {name:<16} {:>8} {:>6.2} {:>6.1} {:>6.1} {:>6.1} {:>28.1} {:>32.1} {:>21.1} {:>17.1}",
            c.frames,
            percent(c.frames, set.frames),
            rate(c.key),
            rate(c.chord),
            rate(c.right),
            rate(c.rewritten),
            rate(c.key_rewritten),
            rate(c.key_right_at_time),
            rate(c.right_at_time)
        );
    }
    print_labelling(set);
    print_errors(set);
    print_examples(set);
}

fn print_labelling(set: &SetDifferences) {
    println!(
        "  labelling against the reader's own last label before the stretch (% of the texture's frames)"
    );
    println!(
        "  {:<16} {:<7} {:>6} {:>8} {:>6} {:>8} {:>9}",
        "texture", "reader", "held", "implied", "other", "no prev", "key kept"
    );
    for (name, c) in rows(set) {
        for (reader, labelling) in [("expert", &c.expert), ("engine", &c.engine)] {
            println!("  {name:<16} {reader:<7} {}", format_labelling(labelling, c.frames));
        }
    }
}

fn format_labelling(l: &Labelling, frames: u64) -> String {
    let rate = |part: u64| percent(part, frames);
    let (held, implied, other) = (rate(l.held), rate(l.implied), rate(l.other));
    format!("{held:>6.1} {implied:>8.1} {other:>6.1} {:>8.1} {:>9.1}", rate(l.no_previous), rate(l.key_kept))
}

fn print_errors(set: &SetDifferences) {
    let (key_total, chord_total) = (set.key_split.total().error, set.lines.chord_error);
    println!(
        "  error (key: the key split's error part, {:.2}% of the set; chord: key right, chord differs, analysts agree, not written differently, {:.2}% of the set)",
        percent(key_total, set.frames),
        percent(chord_total, set.frames)
    );
    println!(
        "  {:<16} {:>10} {:>12} {:>12} {:>14}",
        "texture", "key % set", "% key error", "chord % set", "% chord error"
    );
    for (name, c) in rows(set) {
        println!(
            "  {name:<16} {:>10.2} {:>12.1} {:>12.2} {:>14.1}",
            percent(c.key_error, set.frames),
            percent(c.key_error, key_total),
            percent(c.chord_error, set.frames),
            percent(c.chord_error, chord_total)
        );
    }
}

fn print_examples(set: &SetDifferences) {
    println!("  stretches with the most key error (frames of error, time in quarter notes)");
    for kind in LINE_TEXTURES {
        for e in &texture(set, kind.name()).examples {
            println!(
                "    {}: {:>5} {} m. {} (t {:.2}): {} | engine {}",
                kind.name(),
                e.frames,
                e.piece,
                e.measure,
                e.time,
                e.expert,
                e.engine
            );
        }
    }
}

/// Returns each texture's counts and their sum, labelled for a table.
fn rows(set: &SetDifferences) -> Vec<(&'static str, TextureCounts)> {
    let mut rows: Vec<(&str, TextureCounts)> =
        LINE_TEXTURES.iter().map(|t| (t.name(), texture(set, t.name()))).collect();
    rows.push(("all", all_textures(set)));
    rows
}

fn all_textures(set: &SetDifferences) -> TextureCounts {
    let mut all = TextureCounts::default();
    set.lines.textures.values().for_each(|c| all.merge(c));
    all.examples.clear();
    all
}

fn texture(set: &SetDifferences, name: &str) -> TextureCounts {
    set.lines.textures.get(name).cloned().unwrap_or_default()
}
