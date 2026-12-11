//! Writes a comparison of two runs: the summary, then the places of each group with a command to open each.

use super::experts::{ExpertLabels, views_at};
use super::frame_effect::{GROUPS, Group};
use super::places::Place;
use super::position::{number_text, place_of};
use super::summary::{Summary, Tally};
use crate::offered::lists::{Offer, label_text, letter};
use harmo::score::frames::FRAME;
use harmo::score::model::Measure;
use serde_json::json;
use std::collections::HashMap;

/// A piece's score path, as the commands that open it take it, and its measures.
pub type PieceScores = HashMap<String, (String, Vec<Measure>)>;

pub const LEGEND: &str = "each reading is followed by the letters of its verdicts on the whole label, the key alone \
and the chord alone: r right, w written differently, d defensible, u unexplained";

/// Prints the shares of the labelled frames in each group, with the number of places, overall, by set and by kind.
pub fn print_summary(summary: &Summary) {
    let header: String = GROUPS.iter().map(|group| format!("{:>16}", group.name())).collect();
    println!("\n{:<48}{header}", "% of labelled frames (places)");
    print_row("all", &summary.all);
    summary.sets.iter().for_each(|(name, tally)| print_row(name, tally));
    println!("\nby kind of difference (a place of several kinds counts under each)");
    summary.kinds.iter().for_each(|(kind, tally)| print_row(kind, tally));
}

fn print_row(name: &str, tally: &Tally) {
    let cell = |index: usize| format!("{:.2}% ({})", tally.share(tally.frames[index]), tally.places[index]);
    let cells: String = (0..GROUPS.len()).map(|index| format!("{:>16}", cell(index))).collect();
    println!("{name:<48}{cells}");
}

/// Prints the largest places of a group, at most `limit` of them.
pub fn print_group(
    group: Group,
    places: &[&Place],
    limit: usize,
    scores: &PieceScores,
    experts: &ExpertLabels,
) {
    println!("\n{}: {} places, the {} largest", group.name(), places.len(), limit.min(places.len()));
    for place in places.iter().take(limit) {
        let (at, command) = opening(place, scores);
        println!("  {} at {at}, {} quarters  [{}]", place.piece, quarters(place), place.kinds.join("; "));
        println!("    before  {}", offers_text(&place.before));
        println!("    after   {}", offers_text(&place.after));
        if !place.effects.is_empty() {
            let effects: Vec<&str> = place.effects.iter().map(|effect| effect.name()).collect();
            println!("    {}", effects.join(", "));
        }
        if let Some(views) = views_at(place, experts) {
            let view = |expert: usize, name: &str| {
                let offered = |yes: bool| if yes { "offered" } else { "not offered" };
                let (before, after) = (views.before[expert], views.after[expert]);
                let fate = if before == after {
                    format!("{} before and after", offered(before))
                } else {
                    format!("{} before, {} after", offered(before), offered(after))
                };
                format!("{name} {} {fate}", label_text(&views.labels[expert]))
            };
            println!(
                "    experts disagree at {} frames: {}; {}",
                views.frames,
                view(0, "main"),
                view(1, "second")
            );
        }
        println!("    {command}");
    }
}

/// Writes a place as one JSON object.
pub fn place_json(place: &Place, scores: &PieceScores, experts: &ExpertLabels) -> serde_json::Value {
    let (at, command) = opening(place, scores);
    let offers = |offers: &[Offer]| offers.iter().map(offer_text).collect::<Vec<_>>();
    json!({
        "piece": place.piece,
        "place": at,
        "first_frame": place.first,
        "frames": place.length,
        "quarters": place.length as f64 * FRAME,
        "group": place.group,
        "effects": place.effects,
        "kinds": place.kinds,
        "before": offers(&place.before),
        "after": offers(&place.after),
        "experts": views_at(place, experts).map(|views| json!({
            "labels": views.labels.map(|label| label_text(&label)),
            "frames": views.frames,
            "offered_before": views.before,
            "offered_after": views.after,
        })),
        "explain": command,
    })
}

/// The place as MEASURE.BEAT and the command that explains it.
fn opening(place: &Place, scores: &PieceScores) -> (String, String) {
    let Some((path, measures)) = scores.get(&place.piece) else {
        return (format!("frame {}", place.first), String::new());
    };
    let at = place_of(measures, place.first).unwrap_or_else(|| format!("frame {}", place.first));
    let command = format!("harmo explain {} {at}", shell_quoted(path));
    (at, command)
}

fn quarters(place: &Place) -> String {
    number_text(place.length as f64 * FRAME)
}

fn offers_text(offers: &[Offer]) -> String {
    if offers.is_empty() {
        "nothing offered".to_string()
    } else {
        offers.iter().map(offer_text).collect::<Vec<_>>().join(", ")
    }
}

fn offer_text(offer: &Offer) -> String {
    let letters: String = offer.verdicts.iter().map(|category| letter(*category)).collect();
    format!("{} {letters}", label_text(&offer.label))
}

/// Quotes a path for the shell where it holds anything but plain path characters.
fn shell_quoted(path: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._-,+".contains(c);
    if path.chars().all(is_plain) { path.to_string() } else { format!("'{}'", path.replace('\'', "'\\''")) }
}
