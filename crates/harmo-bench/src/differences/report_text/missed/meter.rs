//! Prints missed chords by the metric level of their onset (see `missed_chord::onset`),
//! and both sides of the bass's moves on a beat (see `bass_change_sites`).

use crate::differences::bass_change_sites::ChangeCells;
use crate::differences::missed_chord::tally::{MissedSide, MissedTally};
use crate::differences::report_text::percent;

const LEVEL_NAMES: [&str; 5] = ["below subdivision", "subdivision", "beat", "half bar", "downbeat"];

/// Prints, for each metric level from the downbeat down, the missed chords that begin there.
pub fn print_missed_by_level(missed: &MissedTally, print_side: fn(&MissedSide)) {
    let total = missed.total();
    println!("  by the metric level of the onset:");
    for level in (0..5).rev() {
        let side = &missed.levels[level];
        println!(
            "  level {level} ({}): {} chords ({:.1}%), {} frames ({:.1}%)",
            LEVEL_NAMES[level],
            side.chords,
            percent(side.chords, total.chords),
            side.frames,
            percent(side.frames, total.frames)
        );
        print_onset(side);
        print_side(side);
    }
    print_bass_sites(missed);
}

fn print_onset(side: &MissedSide) {
    let (onset, chords) = (&side.onset, side.onset.chords);
    println!(
        "    onsets ({chords} with a bass): first-ranked holds the previous root {:.1}; bass moves {:.1}; \
         bass in the analyst's chord {:.1}, in the first-ranked's {:.1}; moves to a member of the analyst's chord \
         that the first-ranked's lacks {:.1}; notes above the bass: all members {:.1}, one held outside {:.1}, \
         attacked outside {:.1}",
        percent(onset.top_previous_root, chords),
        percent(onset.bass_moving, chords),
        percent(onset.bass_in_analyst_chord, chords),
        percent(onset.bass_in_top_chord, chords),
        percent(onset.new_bass_against_top, chords),
        percent(onset.upper[0], chords),
        percent(onset.upper[1], chords),
        percent(onset.upper[2], chords),
    );
}

fn print_bass_sites(missed: &MissedTally) {
    println!(
        "  bass attacked on a new pitch class on a beat, where the analysts agree: who changes root within \
         a sixteenth (both / analyst only / engine only / neither)"
    );
    for level in (2..5).rev() {
        for (membership, name) in
            [(0, "not in the first-ranked chord before"), (1, "in the first-ranked chord before")]
        {
            let cells = &missed.bass_sites[level].by_membership[membership];
            println!("    level {level}, new bass {name}: {}", format_cells(cells));
        }
    }
}

fn format_cells(cells: &ChangeCells) -> String {
    let total = cells.both + cells.analyst_only + cells.engine_only + cells.neither;
    format!(
        "{total} sites: {} / {} / {} / {} ({:.1} / {:.1} / {:.1} / {:.1}%)",
        cells.both,
        cells.analyst_only,
        cells.engine_only,
        cells.neither,
        percent(cells.both, total),
        percent(cells.analyst_only, total),
        percent(cells.engine_only, total),
        percent(cells.neither, total)
    )
}
