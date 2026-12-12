//! How often the experts' own key would lapse for want of support (`rules::key::sign::has_lapsed`) at each
//! limit: each main expert's area is walked as a hearing, and from the first chord at which a tonicization in it has
//! lasted longer than the limit, the rest of the area counts as out of play.

use super::expert_reading;
use harmo::memory::key::Tonicization;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;

/// The limits measured, in quarter notes.
pub const LIMITS: [f64; 8] = [4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0];

/// Frames labelled, and for each limit the frames of the main expert's key that would lapse.
pub fn probe(pieces: &[BenchPiece]) -> (u64, Vec<u64>) {
    let parts: Vec<(u64, Vec<u64>)> = pieces.par_iter().map(piece_lapses).collect();
    let mut sum = (0, vec![0; LIMITS.len()]);
    for (frames, out) in parts {
        sum.0 += frames;
        for (total, n) in sum.1.iter_mut().zip(out) {
            *total += n;
        }
    }
    sum
}

fn piece_lapses(piece: &BenchPiece) -> (u64, Vec<u64>) {
    let labels = &piece.analyses[0].1;
    let frames = labels.iter().filter(|l| l.is_some()).count() as u64;
    let out = LIMITS.iter().map(|&limit| lapsed_frames(labels, limit)).collect();
    (frames, out)
}

/// Counts the labelled frames from each lapse to the end of its area.
fn lapsed_frames(labels: &[Option<Label>], limit: f64) -> u64 {
    let (mut out, mut lapsed) = (0, false);
    let (mut tonicization, mut previous): (Option<Tonicization>, Option<Label>) = (None, None);
    for (frame, label) in labels.iter().enumerate() {
        let Some(label) = *label else { continue };
        let now = frame as f64 * FRAME;
        if previous.is_none_or(|p| p.key != label.key) {
            (lapsed, tonicization) = (false, Tonicization::after(None, &expert_reading(label), now));
        } else if previous != Some(label) {
            lapsed |= tonicization.is_some_and(|t| now - t.since > limit);
            tonicization = Tonicization::after(tonicization, &expert_reading(label), now);
        }
        out += u64::from(lapsed);
        previous = Some(label);
    }
    out
}

/// Prints the share of labelled frames that lapse at each limit.
pub fn print(frames: u64, out: &[u64]) {
    println!("main expert's key lapsed for want of support, by limit:");
    for (limit, n) in LIMITS.iter().zip(out) {
        println!("  {limit} qn: {:.2}%", 100.0 * *n as f64 / frames.max(1) as f64);
    }
}
