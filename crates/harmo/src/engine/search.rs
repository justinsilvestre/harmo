//! The engine core:
//! a left-to-right beam search in which every slice either extends the current chord segment
//! or opens a new one with a freshly proposed reading.
//!
//! The search keeps two layers. The chord layer holds chord hypotheses (`ChordHypothesis`),
//! scored by the chord rules alone. The key layer holds key hypotheses (`KeyHypothesis`),
//! each of which reads one chord hypothesis's latest segment in a key
//! and is scored by the key layer's rules alone.
//! Several key hypotheses can share one chord hypothesis. A key hypothesis is a complete
//! interpretation, scored by the sum of its own score and its chord hypothesis's,
//! so the beam holds key hypotheses, and "hypothesis" alone means one of them.
//!
//! The beam at each slice is the set of interpretations a listener might hold at that moment.
//! Hypotheses that open the same reading at the same slice after the same chord hypothesis are one,
//! keeping the best history.

pub mod audit;
pub mod candidate_cut;
pub mod cloud;
pub mod continuations;
pub mod evidence;
pub mod exits;
pub mod listener;
pub mod near_copies;
pub mod onward;
pub mod passengers;
pub mod pending;
pub mod proposals;
pub mod pruning;
pub mod segment_extension;
pub mod state_census;
pub mod step;
pub mod timing;

use super::chord::hooks::{ChordHistory, RivalKind};
use super::key::contexts::KeyHistory;
use super::layers::Layers;
use super::model::KeyHypothesisId;
use super::moment::Moment;
use super::rule::Layer;
use super::ruleset::RuleSet;
use crate::engine::search::candidate_cut::CandidateCut;
use crate::engine::search::exits::{chord_close, key_close};
use crate::engine::search::near_copies::{Recent, stretch_starts};
use crate::engine::search::pending::commit;
use crate::engine::search::pruning::{Pruned, prune, prune_detail};
use crate::memory::bass::{BASS_HELD, BassMemory};
use crate::memory::pitch::{PITCH, PitchMemory};
use crate::offers::offer::pool::SharedPools;
use crate::score::slicing::Reckoning;
use crate::score::slicing::Slice;
use crate::score::texture::TextureAnalysis;
use std::sync::Arc;
use step::Search;
use timing::{SearchPart, SearchTiming, Stopwatch};

#[derive(Clone, Debug)]
pub struct Config {
    /// The most hypotheses kept after each slice, apart from those kept by `each_key`.
    pub beam_width: usize,
    /// How far below the best a hypothesis's score may fall and still be kept, zero setting no margin:
    /// with a margin, the beam keeps every hypothesis within it, up to `beam_width`.
    pub beam_margin: f32,
    /// Whether the beam also keeps, beyond its margin and width, the best hypothesis of each way of hearing a key
    /// that no other hypothesis kept hears, whatever its score: each key with where its key area began,
    /// up to `hearings_per_key` places where it began for each key.
    pub each_key: bool,
    /// With `each_key`, how many places where a key's area began the beam keeps a hypothesis for, per key.
    /// One keeps the best hypothesis of each key alone.
    pub hearings_per_key: usize,
    /// Number of chord hypotheses kept after each slice,
    /// each ranked by the best hypothesis that interprets it.
    /// Zero keeps every chord hypothesis that some kept hypothesis interprets.
    pub chord_hypothesis_width: usize,
    /// Number of new readings, ranked by their fit to the opening slice, considered per slice.
    pub candidate_limit: usize,
    /// Keeps the hypotheses that pruning drops at every slice, with the reason,
    /// for explaining why readings leave the beam.
    pub record_pruning: bool,
    /// How far back, in quarter notes, the hearing and seventh parents and the merged hearings compare
    /// two hypotheses' readings of the recent music.
    pub history_window: f64,
    /// Off at zero: a new reading also opens after the best hypothesis for each place where its key area
    /// would have begun that its other parents do not hold, among those that hear the last `history_window`
    /// quarter notes as the same chords as the best parent, while its lead-in falls no more than this margin
    /// below the best parent's. Its new segment is held at the best parent's level.
    pub hearing_parent_margin: f32,
    /// Off at zero: records, for each new segment, the hearings of the recent music merged into it there, each
    /// the best of its kind among those whose lead-in falls no more than this margin below the best parent's,
    /// so that readings offered later count them at their standing (see `merged`). In the search that holds a
    /// listener state the margin cuts nothing: any value above zero records every hearing merged.
    pub merged_margin: f32,
    /// Where set, a merged hearing is recorded only where it hears the chords of the recent music change where
    /// the best parent does, and hears them alike to this degree: 1 the same roots, 2 also the same basses,
    /// 3 also the same triads, 4 the same chords in full, so that the two differ only in key or function.
    pub merged_kin: Option<u8>,
    /// Off at zero: a new reading also opens after the best hypothesis for each other way of hearing sevenths
    /// over the last `history_window` quarter notes, among those that hear the same triads, basses and keys
    /// as the best parent and differ from it only by hearing, as chord members, sevenths that have sounded,
    /// while its lead-in falls no more than this margin below the best parent's.
    /// Its new segment is held as `seventh_parent_kind` gives.
    pub seventh_parent_margin: f32,
    /// Where a segment opened after such a parent is held: with `Reading`, at the level of the hypothesis it
    /// competes with; with `Detail`, beside the beam at another level of detail.
    pub seventh_parent_kind: RivalKind,
    /// Also keeps, as seventh parents, hearings that leave out sevenths that the best parent hears as members,
    /// where the seventh has not sounded since the segment's first slice: 0 never, 1 held as
    /// `seventh_parent_kind` gives, 2 held beside the beam, at another level of detail. Round 50 (2): a
    /// sounded seventh heard as decoration keeps the hearing of the triad open, which the cost of notes
    /// struck together as a chord (`chord.ornamental_dissonance`) would otherwise close.
    pub seventh_parent_omits: u8,
    /// How many hypotheses are held at another level of detail than the beam's.
    pub detail: DetailConfig,
    /// For explaining a reading that pruning drops: keeps, beside the hypotheses kept otherwise, the best
    /// hypothesis that reads a slice with a label, at every slice from that one on. Off (`None`) in the bench.
    pub kept_reading: Option<KeptReading>,
    /// Holds hypotheses by evidence rather than score: every reading proposed opens after every history that
    /// admits it, once for each state those histories leave for what follows (see `onward`), and every
    /// hypothesis is kept unless the notes contradict its chord (see `evidence`). Score then only orders them.
    pub hold_by_evidence: bool,
    /// With `hold_by_evidence`, how the notes are tested for contradicting a chord (see `evidence::ContradictionTest`).
    pub contradiction_test: u8,
    /// With `hold_by_evidence`, whether a new chord opens only where the notes point away from the chord held
    /// before it (`chord::contradiction::points_to_new_chord`).
    pub chord_entry: bool,
    /// With `hold_by_evidence`, the most hypotheses held after a slice, a guard on running time only:
    /// where more remain, the best-scoring are kept and the stop is reported. In the search that holds a listener
    /// state, where no score decides what is held, it is the most states held, and where more remain the search
    /// aborts with a report rather than cut them. Zero sets no limit.
    pub safety_stop: usize,
    /// With `hold_by_evidence`, opens a reading in another key than the one held only where a sign in the notes
    /// points to that key (see `rules::key::sign`).
    pub key_entry_sign: bool,
    /// With `hold_by_evidence`, holds hypotheses whose keys are unsettled as one group (see `cloud`).
    pub cloud_keys: bool,
    /// With `hold_by_evidence`, holds hypotheses whose chords the notes do not yet tell apart as one group
    /// (see `cloud`).
    pub cloud_chords: bool,
    /// With `cloud_keys`, whether the best member of a group in each of its keys opens new segments in its own key.
    pub cloud_keys_own: bool,
    /// With `cloud_keys` or `cloud_chords`, whether the members of a group that open nothing are held at all;
    /// where not, a group is held as its best member alone.
    pub cloud_members_held: bool,
    /// With `hold_by_evidence`, records what became of everything proposed at each slice (see `audit`), for tests.
    pub record_holding: bool,
    /// With `hold_by_evidence`, holds hypotheses whose last change of chord the notes have not yet shown as one
    /// group with those that hear the chord before go on (see `cloud`).
    pub cloud_changes: bool,
    /// With `cloud_keys`, also groups a settled key with the others reading the same chords where it hears its
    /// chord as diatonic.
    pub cloud_keys_common: bool,
    /// With grouping, carries the members of a group that open nothing without extending them, and brings each
    /// back once the notes tell it from its carrier (see `passengers`).
    pub cloud_carry: bool,
    /// Holds one hypothesis per listener state after every slice, the others kept as its pasts, with the key at
    /// the opening read from the notes' scale (see `listener`). The `listener_state` setting switches it on with
    /// the evidence search's other settings.
    pub listener_state: bool,
    /// How the score's time and metre are reckoned where it is sliced. The search reads slices already cut, so it
    /// is the callers that slice the score who apply it (`slice_score_with`).
    pub reckoning: Reckoning,
    /// The alternatives to decisions of the listener state switched on for a trial, one bit for each
    /// (`listener::alternative`).
    pub listener_alternatives: u64,
    /// Holds the local tonics possible as one set in a listener state, where histories leave the same state but
    /// for their local tonic (`listener::merge`, docs/design/listener-state.md, decision 18).
    pub listener_key_set: bool,
    /// The order in which the search that holds a listener state takes the histories proposed at a slice, merges
    /// them and stores their pasts, for the tests that show it decides nothing (`listener::order`).
    pub listener_order: listener::order::Order,
    /// Reads the texture of the piece, the voices a passage implies, before the search
    /// (docs/design/listener-state.md, "Texture"). No condition reads it yet; `harmo explain` reports it.
    pub texture_analysis: bool,
}

/// A slice and the label that `Config::kept_reading` keeps a hypothesis reading it with.
#[derive(Clone, Copy, Debug)]
pub struct KeptReading {
    pub slice: usize,
    pub label: crate::theory::label::Label,
}

/// The hypotheses held beside the beam at another level of detail:
/// those descending from a new segment opened after a rival of the `Detail` kind
/// (see `hooks::RivalKind`), such as a brief chord that the beam hears as part of a longer one.
/// They never enter the beam, never lead a hypothesis of the beam, and take no part in the reading
/// at the moment, so the beam is the same with or without them.
/// Readings are offered from them beside the beam's. They take no part in the ranking at the end.
#[derive(Clone, Copy, Debug)]
pub struct DetailConfig {
    /// The most hypotheses held at another level of detail after each slice.
    /// Zero holds none, and a segment opened after a rival of the `Detail` kind then joins the beam.
    pub width: usize,
    /// The most chord hypotheses that they may read (zero: no limit).
    pub chord_width: usize,
}

impl DetailConfig {
    /// Holds no hypotheses at another level of detail.
    pub const OFF: DetailConfig = DetailConfig { width: 0, chord_width: 0 };
}

impl Config {
    /// Returns the most hypotheses of a layer that the beam may hold after each slice:
    /// for the top layer, the beam width. Zero sets no limit.
    pub fn width(&self, layer: Layer) -> usize {
        match layer {
            Layer::Chord => self.chord_hypothesis_width,
            Layer::Key => self.beam_width,
        }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config {
            beam_width: 200,
            beam_margin: 3.5,
            each_key: true,
            hearings_per_key: 2,
            chord_hypothesis_width: 40,
            candidate_limit: 48,
            record_pruning: false,
            history_window: 8.0,
            hearing_parent_margin: 0.25,
            merged_margin: 1.75,
            merged_kin: Some(4),
            seventh_parent_margin: 0.5,
            seventh_parent_kind: RivalKind::Reading,
            seventh_parent_omits: 2,
            kept_reading: None,
            detail: DetailConfig { width: 64, chord_width: 32 },
            hold_by_evidence: false,
            contradiction_test: 1,
            chord_entry: false,
            safety_stop: 20000,
            key_entry_sign: false,
            cloud_keys: false,
            cloud_chords: false,
            cloud_keys_own: true,
            cloud_members_held: true,
            record_holding: false,
            cloud_changes: false,
            cloud_keys_common: false,
            cloud_carry: false,
            listener_state: false,
            reckoning: Reckoning::default(),
            listener_alternatives: 0,
            listener_key_set: false,
            listener_order: listener::order::Order::Proposed,
            texture_analysis: false,
        }
    }
}

pub struct Analysis {
    /// Every hypothesis that survived pruning,
    /// and every chord hypothesis that one of them interprets.
    /// The key layer's ranking at each slice is the beam after it.
    pub layers: Layers,
    /// The settled reading: the hypotheses left at the end, best first, each with its score once its last segment
    /// is closed. They are ranked after the whole piece has been heard, so only reports that may use
    /// hindsight read them; what is heard at a moment is read through `Heard`. In the search that holds a listener
    /// state, which computes no score, they are the states held at the end in their order, each scoring nothing.
    pub settled: Vec<(KeyHypothesisId, f32)>,
    /// The hypotheses dropped at each slice, best first. Empty unless `Config::record_pruning` is set.
    pub pruned: Vec<Vec<Pruned>>,
    /// The new readings that the limit on candidates dropped at each slice.
    /// Empty unless `Config::record_pruning` is set.
    pub candidate_cuts: Vec<CandidateCut>,
    /// The time the search spent on each layer's work.
    pub timing: SearchTiming,
    /// Each time the safety stop cut what the search held (see `Config::safety_stop`).
    pub safety_stops: Vec<evidence::SafetyStop>,
    /// What became of everything proposed at each slice. Empty unless `Config::record_holding` is set.
    pub holding: Vec<audit::SliceAudit>,
    /// The pools from which readings were offered last, shared by the readers of a moment (`OfferPool::for_offers`).
    pub offer_pools: SharedPools,
    /// The texture of the whole piece, where `Config::texture_analysis` is set. What it finds at a slice reads no
    /// note after the report point it is asked at.
    pub texture: Option<Arc<TextureAnalysis>>,
}

impl Analysis {
    /// Returns the analysis as it stood once the search had read slice `last`: the beams, hypotheses, memories
    /// and merged hearings stored by then, and nothing stored after it. The settled ranking is kept only when
    /// `last` ends the piece, since it is ranked once the whole piece has been heard.
    pub fn heard_by(&self, last: usize) -> Analysis {
        let is_end = last + 1 == self.layers.pitch.len();
        Analysis {
            layers: self.layers.heard_by(last),
            settled: if is_end { self.settled.clone() } else { Vec::new() },
            pruned: self.pruned.iter().take(last + 1).cloned().collect(),
            candidate_cuts: self.candidate_cuts.iter().take(last + 1).cloned().collect(),
            timing: self.timing,
            safety_stops: self.safety_stops.iter().filter(|s| s.slice <= last).copied().collect(),
            holding: self.holding.iter().take(last + 1).cloned().collect(),
            offer_pools: SharedPools::default(),
            texture: self.texture.clone(),
        }
    }
}

pub fn analyze(slices: &[Slice], rules: &RuleSet, config: &Config) -> Analysis {
    let _unscored = crate::engine::unscored::forbid(config.listener_state);
    let unscored;
    let rules = match config.listener_state {
        true => {
            unscored = rules.unscored();
            &unscored
        }
        false => rules,
    };
    listener::alternative::set(config.listener_alternatives);
    // Only the search that holds a listener state reads the key set: leaving it alone elsewhere keeps runs of
    // other searches in the same process from changing it under one that does.
    if config.listener_state {
        listener::merge::set_key_set(config.listener_key_set);
    }
    let stretches = stretch_starts(slices);
    let stopwatch = Stopwatch::start();
    let mut search = Search { rules, config, stopwatch, stretches: &stretches, audit: None };
    let mut holding = Vec::new();
    let mut layers = Layers::default();
    layers.merged.at_every_slice = config.listener_state;
    let (mut beam, mut detail): (Vec<KeyHypothesisId>, Vec<KeyHypothesisId>) = (Vec::new(), Vec::new());
    let (mut pruned, mut candidate_cuts) = (Vec::new(), Vec::new());
    let mut safety_stops = Vec::new();
    let mut settled_keys = Vec::new();
    let mut cloud_marks: Vec<u8> = Vec::new();
    let mut cloud_carriers: Vec<usize> = Vec::new();
    let mut passengers: Vec<passengers::Passenger> = Vec::new();
    let mut states_held = 0;
    let pitch_params = rules.memory.of(&PITCH);
    let bass_params = rules.memory.of(&BASS_HELD);
    for index in 0..slices.len() {
        layers.pitch.push(PitchMemory::after(layers.pitch.last(), slices, index, pitch_params));
        layers.bass.push(BassMemory::after(layers.bass.last(), slices, index, bass_params));
        let (held, carried_beside) = beam.split_at(states_held);
        let (mut pending, cut) =
            search.step(&Moment { slices, index, layers: &layers }, (held, &detail, carried_beside));
        if config.each_key && config.hearings_per_key > 1 {
            pending.remember_area_starts(&layers);
        }
        let recent = Recent {
            layers: &layers,
            slices,
            stretches: &stretches,
            at: index,
            window: config.history_window,
        };
        let mut pasts: Vec<Vec<crate::engine::merged::Merged>> = Vec::new();
        let mut keys_now = Vec::new();
        let (kept, dropped, kept_detail) = if config.hold_by_evidence {
            let moment = Moment { slices, index, layers: &layers };
            let clouds = config.cloud_keys || config.cloud_chords || config.cloud_changes;
            let unstopped = Config { safety_stop: 0, ..config.clone() };
            let heard = config.listener_state.then(|| listener::chord::hear_all(&mut pending, &moment));
            let (mut kept, _, ruled) =
                evidence::hold_by_evidence(&pending, &moment, (&unstopped, rules), heard.as_ref());
            if listener::watch::is_on() {
                let fate = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                    let reason = heard.as_ref().and_then(|heard| heard.ruled[h.reads.0 as usize]);
                    reason.map_or("no chord entry".to_string(), |r| format!("ruled: {}", r.name()))
                };
                listener::watch::dropped(&pending, &moment, &pending.key.hypotheses, &kept, &fate);
            }
            if listener::trace::is_on() {
                let line = heard.as_ref().is_some_and(|heard| heard.line.is_some());
                let fate = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                    let ruled = heard.as_ref().and_then(|heard| heard.ruled[h.reads.0 as usize]);
                    listener::trace::chord_fate(ruled, line)
                };
                let culprit = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                    heard.as_ref().and_then(|heard| heard.culprits.get(h.reads.0 as usize).copied().flatten())
                };
                let all = (&pending.key.hypotheses[..], &kept[..]);
                listener::trace::dropped(&pending, &moment, all, (&fate, &culprit));
            }
            if config.listener_state {
                let record = search.audit.as_mut().map(|audit| audit.listener.insert(Default::default()));
                config.listener_order.apply(&mut kept, index);
                let holding = listener::hold(
                    &pending,
                    &moment,
                    (kept, &mut settled_keys),
                    (record, config.listener_order),
                );
                assert!(
                    config.safety_stop == 0 || holding.states <= config.safety_stop,
                    "the search holding a listener state aborts: {} states held after slice {index}, above the \
                     safety stop of {}",
                    holding.states,
                    config.safety_stop
                );
                (kept, pasts, keys_now) = (holding.kept, holding.pasts, holding.keys);
                states_held = holding.states;
            }
            let tested = kept.len();
            if clouds {
                (cloud_marks, cloud_carriers) = cloud::marks(&pending, &moment, &kept, config);
                if !config.cloud_members_held && !config.cloud_carry {
                    (kept, cloud_marks) = cloud::without_dormant(kept, std::mem::take(&mut cloud_marks));
                    keys_now.clear();
                }
            }
            let held = kept.len();
            let stop = (config.safety_stop > 0 && held > config.safety_stop && !config.listener_state)
                .then_some(evidence::SafetyStop { slice: index, held });
            if stop.is_some() {
                if listener::watch::is_on() {
                    let moment = Moment { slices, index, layers: &layers };
                    let (within, _) = kept.split_at(config.safety_stop);
                    listener::watch::dropped(&pending, &moment, &kept, within, &|_| "safety stop".into());
                }
                kept.truncate(config.safety_stop);
                pasts.truncate(config.safety_stop);
                keys_now.truncate(config.safety_stop);
                cloud_marks.truncate(config.safety_stop);
                cloud_carriers.truncate(config.safety_stop);
            }
            safety_stops.extend(stop);
            if let Some(mut audit) = search.audit.take() {
                let counts = [(tested, held), (held, kept.len())];
                audit::record_held(&mut audit, &pending, ruled, counts);
                holding.push(audit);
            }
            if std::env::var_os("HARMO_CLOUD_COUNT").is_some() {
                cloud::count(&pending, &kept, &cloud_marks, Some(held));
            }
            if std::env::var_os("HARMO_CLOUD_TRACE").is_some() {
                cloud::trace(&pending, &moment, &kept, rules);
            }
            (kept, Vec::new(), Vec::new())
        } else {
            let (kept, dropped) = prune(&pending, config, Some(&recent));
            (kept, dropped, prune_detail(&pending, config))
        };
        let extended: Vec<Option<KeyHypothesisId>> =
            kept.iter().map(|h| (h.parent != h.previous).then_some(h.parent)).collect();
        (beam, detail) = commit(&mut layers, &pending.chord, kept, kept_detail);
        if listener::trace::is_on() {
            listener::trace::committed(&Moment { slices, index, layers: &layers }, &beam);
        }
        if !config.listener_state {
            states_held = beam.len();
        }
        if let Some(&first) = beam.first().filter(|_| !keys_now.is_empty()) {
            layers.key_memory.record_keys_now(first, keys_now);
        }
        let carry = config.cloud_carry && !cloud_marks.is_empty();
        let dormant: Vec<bool> = (cloud_marks.iter().zip(&cloud_carriers))
            .map(|(m, &c)| m & cloud::DORMANT != 0 && c < cloud_marks.len())
            .collect();
        if !cloud_marks.is_empty() {
            layers.cloud.resize(beam.first().map_or(layers.cloud.len(), |b| b.0 as usize), 0);
            layers.cloud.append(&mut cloud_marks);
        }
        if carry {
            let mut extensions: std::collections::HashMap<KeyHypothesisId, KeyHypothesisId> =
                std::collections::HashMap::new();
            for (stored, parent) in beam.iter().zip(&extended) {
                if let Some(parent) = parent {
                    extensions.entry(*parent).or_insert(*stored);
                }
            }
            let (mut carried, released) = passengers::carry(
                std::mem::take(&mut passengers),
                &extensions,
                (&mut layers, slices, index),
                rules,
            );
            layers.cloud.resize(layers.key.len(), 0);
            let joining: Vec<passengers::Passenger> = (0..beam.len())
                .filter(|&i| dormant[i])
                .map(|i| passengers::Passenger { hypothesis: beam[i], carrier: beam[cloud_carriers[i]] })
                .collect();
            let carrier_of: std::collections::HashMap<KeyHypothesisId, KeyHypothesisId> =
                joining.iter().map(|p| (p.hypothesis, p.carrier)).collect();
            for passenger in &mut carried {
                if let Some(&carrier) = carrier_of.get(&passenger.carrier) {
                    passenger.carrier = carrier;
                }
            }
            carried.extend(joining);
            passengers = carried;
            beam = beam.iter().zip(&dormant).filter(|(_, d)| !**d).map(|(b, _)| *b).chain(released).collect();
            states_held = beam.len();
            if std::env::var_os("HARMO_CLOUD_COUNT").is_some() {
                eprintln!("cloudcarry carried {} held {}", passengers.len(), beam.len());
            }
        }
        if config.merged_margin > 0.0 {
            let Layers { key, chord, merged, .. } = &mut layers;
            merged.record((key, chord), &pending.merged, (&beam, &detail), config.merged_margin);
        }
        if let Some(record) = holding
            .last_mut()
            .filter(|a: &&mut audit::SliceAudit| a.slice == index)
            .and_then(|a| a.listener.as_mut())
        {
            record.stored = beam.clone();
        }
        layers.merged.record_pasts(&beam, pasts);
        layers.remember(slices);
        if config.record_pruning {
            pruned.push(dropped);
            candidate_cuts.push(cut.unwrap_or_default());
        }
        search.stopwatch.lap(SearchPart::Shared);
    }
    if config.listener_state && std::env::var_os("HARMO_LISTENER_TRACE").is_some() {
        let (entries, hearings, bytes) = layers.merged.size();
        eprintln!(
            "listener record slices={} hypotheses={} entries={entries} pasts={hearings} bytes={bytes}",
            slices.len(),
            layers.key.len()
        );
    }
    let ranking = match config.listener_state {
        true => beam.iter().map(|&hypothesis| (hypothesis, 0.0)).collect(),
        false => rank_final(slices, &layers, &beam, rules),
    };
    search.stopwatch.lap(SearchPart::Shared);
    let timing = search.stopwatch.timing();
    let offer_pools = SharedPools::default();
    let texture = config.texture_analysis.then(|| Arc::new(TextureAnalysis::new(slices)));
    Analysis {
        layers,
        settled: ranking,
        pruned,
        candidate_cuts,
        timing,
        safety_stops,
        holding,
        offer_pools,
        texture,
    }
}

/// Ranks the hypotheses left at the end by their scores once their last segments are closed, best first.
fn rank_final(
    slices: &[Slice],
    layers: &Layers,
    beam: &[KeyHypothesisId],
    rules: &RuleSet,
) -> Vec<(KeyHypothesisId, f32)> {
    let end = slices.len();
    let finish = |hypothesis: KeyHypothesisId| {
        let (segment, key_hypothesis) = (layers.segment(hypothesis), layers.key.get(hypothesis));
        let chord_history = ChordHistory::new(layers, slices, key_hypothesis.reads);
        crate::engine::unscored::touched("settled ranking");
        let chord = layers.chord.get(key_hypothesis.reads).score
            + chord_close(chord_history, &segment.heard, end, rules);
        let history = KeyHistory::new(layers, slices, hypothesis);
        let key = key_hypothesis.score + key_close(history, &segment, end, rules);
        (hypothesis, chord + key)
    };
    let mut ranking: Vec<(KeyHypothesisId, f32)> =
        beam.iter().map(|&hypothesis| finish(hypothesis)).collect();
    ranking.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranking
}
