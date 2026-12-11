//! Prints how often the key held at the moment is open, how often it is right when open and when settled,
//! and where the open frames fall against two analysts' keys.

use crate::key_status::analysts::AnalystKeyStatus;
use crate::key_status::counts::{FrameTally, KEY_STATUS_MARGINS, KeyStatusCounts};
use crate::report::SetRecord;

/// Prints one line for each set, in percentages.
pub fn print_key_status(sets: &[SetRecord]) {
    let margins: Vec<String> = KEY_STATUS_MARGINS.iter().map(|m| m.to_string()).collect();
    println!(
        "\n{:<28} {:>8}  open at {}, key right open/settled, open where experts' keys \
         differ/tonicization/same chord/agree",
        "key status at the time (%)",
        "frames",
        margins.join("/")
    );
    for set in sets {
        if let Some(counts) = &set.key_status {
            println!("{:<28} {:>8}  {}", set.name, counts.frames, key_status_cells(counts));
        }
    }
}

fn key_status_cells(counts: &KeyStatusCounts) -> String {
    let open = counts.open_by_margin.map(|open| share(FrameTally { frames: counts.frames, with: open }));
    let right = format!("{}/{}", share(counts.open_right), share(counts.settled_right));
    let analysts = counts.analysts.as_ref().map_or(String::new(), analyst_cells);
    format!("{}  {right}  {analysts}", open.join("/"))
}

fn analyst_cells(counts: &AnalystKeyStatus) -> String {
    [counts.keys_differ, counts.tonicization, counts.same_chord, counts.keys_agree].map(share).join("/")
}

fn share(tally: FrameTally) -> String {
    format!("{:.1}", 100.0 * tally.with as f64 / tally.frames.max(1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_open_shares_and_the_key_right_when_open_and_settled() {
        let counts = KeyStatusCounts {
            frames: 4,
            open_by_margin: [1, 2, 4],
            open_right: FrameTally { frames: 2, with: 1 },
            settled_right: FrameTally { frames: 2, with: 2 },
            analysts: None,
        };
        assert_eq!(key_status_cells(&counts), "25.0/50.0/100.0  50.0/100.0  ");
    }
}
