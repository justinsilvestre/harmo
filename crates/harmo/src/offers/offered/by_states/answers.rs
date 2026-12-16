//! The other answers to the open questions that a reading offered in the search that holds a listener state holds
//! as one reading (docs/design/listener-state.md, decision 1: an open question is one reading, offered both ways).
//! Each answer names the same chord, or the same harmony, as the reading it answers, and is offered right after it.

use crate::engine::model::{Category, KeyHypothesisId};
use crate::engine::search::listener::alternative::{Alternative, is_on as is_alternative_on};
use crate::heard::Heard;
use crate::memory::key::play::KeyPlay;
use crate::offers::added::rootless::rootless_spelling;
use crate::offers::config::OfferConfig;
use crate::offers::offer::OFFER_RULES;
use crate::offers::offer::common_chord::common_chord_readings;
use crate::offers::offer::pool::OfferPool;
use crate::pitch::Tpc;
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::mode::holds_mode;
use crate::theory::chord::Chord;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// Returns the other answers to the open questions that `label`, held by `holder`, holds at the moment heard, each
/// with the step that names it.
pub fn open_answers(
    heard: &Heard,
    (config, pool): (&OfferConfig, &OfferPool),
    (holder, label): (KeyHypothesisId, Label),
) -> Vec<(Label, &'static str)> {
    let pivots = match is_on(config, "offer.common_chord_before_sign") {
        true => common_chord_readings(heard, pool.futures(), &(holder, label)),
        false => Vec::new(),
    };
    let answers = [
        (local_tonic(heard, holder, &label), "open.local_tonic"),
        (dominant_spelling(heard, &label), "open.dominant"),
        (parallel_mode(heard, holder, &label), "open.parallel_mode"),
    ];
    let pivots = pivots.into_iter().map(|pivot| (Some(pivot), "offer.common_chord_before_sign"));
    answers.into_iter().chain(pivots).filter_map(|(answer, source)| Some((answer?, source))).collect()
}

/// A local tonic X heard within K, answered both ways (decision 5): an applied chord named in K is named again in
/// the key it tonicizes, as V in G beside V/V in C; and a chord named in the key in play X is named again in the
/// key held K, as V in C beside I in G, or V/V in C beside V in G. Whether such a span tonicizes X or modulates to
/// it "is not clearly defined" (Kostka, Payne and Almén 2023, p. 298).
fn local_tonic(heard: &Heard, holder: KeyHypothesisId, label: &Label) -> Option<Label> {
    let (chord, bass) = (label.chord(), label.bass());
    if let Some(local) = label.tonicized {
        return named_in(local, chord, bass, None);
    }
    let play = keys_at_moment(heard, holder)?;
    let local = play.locals.keys().find(|key| *key == label.key)?;
    named_in(play.established, chord, bass, Some(local))
}

/// The dominant whose root is silent, V or vii° not told apart: the leading-tone triad beside an inverted dominant
/// seventh, or the reverse, over the same bass (Condit-Schultz et al. 2018, p. 67; Burstein and Straus 2016,
/// p. 198). It is settled as V once the root sounds.
fn dominant_spelling(heard: &Heard, label: &Label) -> Option<Label> {
    let other = rootless_spelling(label, &heard.slices()[heard.now()])?;
    let chord = Chord::new(other.root, other.quality);
    Some(Label::new(label.key, label.tonicized, chord, label.bass()))
}

/// A chord borrowed from the parallel minor, named again in that key: moving between parallel keys is "change of
/// mode, or mode mixture" (Kostka, Payne and Almén 2023, p. 300), and the mode is a less settled part of the reading
/// than the tonic. It is named so only where the minor mode has taken over (`rules::key::mode`, decision 23);
/// otherwise it is mixture in the major key.
fn parallel_mode(heard: &Heard, holder: KeyHypothesisId, label: &Label) -> Option<Label> {
    let category = heard.segment_at(holder, heard.now())?.function.category;
    if category != Category::Mixture || label.key.mode != Mode::Major || label.tonicized.is_some() {
        return None;
    }
    let minor = Key::new(label.key.tonic, Mode::Minor);
    let taken_over = is_alternative_on(Alternative::ModeByTonic)
        || holds_mode(minor, label.key, heard.slices(), heard.now());
    taken_over.then(|| named_in(minor, label.chord(), label.bass(), None)).flatten()
}

/// The keys in play for the holder's history at the moment: its own, or those of the hypothesis it grew from there.
fn keys_at_moment(heard: &Heard, holder: KeyHypothesisId) -> Option<KeyPlay> {
    let after = heard.first_stored_after(heard.now());
    let mut hypothesis = holder;
    while hypothesis != KeyHypothesisId::NONE && hypothesis.0 >= after {
        hypothesis = heard.parent_of(hypothesis);
    }
    if hypothesis == KeyHypothesisId::NONE {
        return None;
    }
    Some(heard.keys_in_play(hypothesis)?.play)
}

/// Names the chord in `key` as the vocabulary reads it there: a diatonic chord where it is one; otherwise, with
/// `goal`, the chord applied to that key's tonic, and without it, any reading that tonicizes nothing.
fn named_in(key: Key, chord: Chord, bass: Tpc, goal: Option<Key>) -> Option<Label> {
    let readings = interpret(key, chord);
    let diatonic = readings.iter().find(|f| f.category == Category::Diatonic);
    let other = readings.iter().find(|f| match goal {
        Some(goal) => f.tonicized.is_some_and(|t| t.tonic == goal.tonic),
        None => f.tonicized.is_none(),
    });
    let function = diatonic.or(other)?;
    Some(Label::new(function.key, function.tonicized, chord, bass))
}

fn is_on(config: &OfferConfig, id: &str) -> bool {
    OFFER_RULES.iter().position(|rule| rule.id == id).is_some_and(|index| config.offers_by(index))
}
