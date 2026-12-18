//! Traces which step of the offering added each reading offered at each labelled frame, for diagnosis.
//! Writes nothing unless `HARMO_OFFER_SOURCES` names a directory; with `HARMO_OFFER_CLASSES` set as well, each line also
//! gives the reading's classes (`classes`).

use super::lists::{letter, reading_text};
use crate::compare_runs::position::place_of;
use crate::practical::tally::OfferedVerdict;
use crate::runner::BenchPiece;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Analysis;
use harmo::engine::search::listener::allowances::allowances;
use harmo::engine::search::listener::chord_kind::kind_heard;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::evidence::notes::MomentNotes;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::by_states::unsettled::unsettled_places;
use harmo::offers::offered::holders::offered_given;
use harmo::offers::offered::holders::offered_sourced;
use harmo::score::frames::frame_slices;
use std::fmt::Write as _;

/// A reading offered, with the step that added it, its holder's gap, whether the holder is a merged past, and
/// whether it passes the evidence tests: support so far, stated by the slice, and supported at the moment, its chord's
/// kind, and its classes (`classes`, empty unless `HARMO_OFFER_CLASSES` is set).
type Traced = (String, &'static str, f32, bool, bool, bool, bool, String, String);

/// Writes one line per reading offered at each labelled frame: the frame, its slice, the reading's place, the
/// reading, the step that added it, its holder's gap below the best, whether its holder is a merged past, its
/// verdicts on the whole label, the key and the chord, and the three evidence tests.
pub fn write_sources(
    analysis: &Analysis,
    piece: &BenchPiece,
    (config, rules): (&OfferConfig, &RuleSet),
    (verdicts, labelled): (&[Vec<OfferedVerdict>], &[bool]),
) {
    let Ok(dir) = std::env::var("HARMO_OFFER_SOURCES") else { return };
    let slices = &piece.slices;
    let per_slice: Vec<Vec<Traced>> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(analysis, slices, at, config.offer_lag);
            let Some(pool) = OfferPool::for_offers(&heard, config) else { return vec![] };
            let notes = MomentNotes::of(&heard);
            let offered = offered_sourced(&heard, &pool, config);
            let given = offered_given(&heard, &pool, config);
            let places = unsettled_places(&heard, &given);
            let extended: Vec<(bool, bool)> = given
                .iter()
                .map(|(givers, label, _)| {
                    let flags: Vec<(bool, bool)> = givers.iter().map(|&g| pool.extended(g, *label)).collect();
                    (flags.iter().any(|f| f.0), !flags.is_empty() && flags.iter().all(|f| f.1))
                })
                .collect();
            offered
                .into_iter()
                .zip(places)
                .zip(extended)
                .map(|(((h, label, source), place), extended)| {
                    let support = notes.support_so_far(&heard, h, &label);
                    let states = notes.states(label.chord(), label.bass());
                    let moment = notes.supports_at_moment(&label);
                    let kind = kind_heard(&heard, h)
                        .map_or(format!("-:0:0:{place}"), |(kind, (members, bass))| {
                            format!("{kind:?}:{members:x}:{bass}:{place}")
                        });
                    let classes = match super::classes::is_on() {
                        true => {
                            format!(
                                "\t{}\t{}\t{}\t{}",
                                super::classes::classes(&heard, &pool, &notes, (h, &label)),
                                u8::from(pool.none_borne_out()),
                                u8::from(extended.0),
                                u8::from(extended.1)
                            ) + "\t"
                                + &allowances(&heard, h, rules)
                        }
                        false => String::new(),
                    };
                    (
                        reading_text(&label),
                        source,
                        pool.best - pool.score(&heard, h),
                        pool.is_merged(h),
                        support,
                        states,
                        moment,
                        kind,
                        classes,
                    )
                })
                .collect()
        })
        .collect();
    let mut text = String::new();
    for (frame, slice) in frame_slices(slices, verdicts.len()).into_iter().enumerate() {
        if !labelled[frame] {
            continue;
        }
        let offers = per_slice.get(slice).map_or(&[][..], |offers| &offers[..]);
        for (place, ((reading, source, gap, merged, support, states, moment, kind, classes), verdict)) in
            offers.iter().zip(&verdicts[frame]).enumerate()
        {
            let [whole, key, chord] = [verdict.kind.category(), verdict.key, verdict.chord].map(letter);
            let at = match super::classes::is_on() {
                true => format!("\t{}", place_of(&piece.measures, frame).unwrap_or_default()),
                false => String::new(),
            };
            let _ = writeln!(
                text,
                "{frame}\t{slice}\t{place}\t{reading}\t{source}\t{gap:.3}\t{merged}\t{whole}{key}{chord}\t{support}\t{states}\t{moment}\t{kind}{classes}{at}"
            );
        }
    }
    let _ = std::fs::write(format!("{dir}/{}.tsv", piece.id), text);
}
