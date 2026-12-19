//! The engine core: a left-to-right search that holds, after every slice, one hypothesis for each listener state
//! the music heard so far leaves (see `listener`). Every slice either extends a held hypothesis's current chord
//! segment or opens a new one with a freshly proposed reading.
//!
//! The search keeps two layers. The chord layer holds chord hypotheses (`ChordHypothesis`), and the key layer
//! holds key hypotheses (`KeyHypothesis`), each of which reads one chord hypothesis's latest segment in a key.
//! Several key hypotheses can share one chord hypothesis. A key hypothesis is a complete interpretation, so
//! "hypothesis" alone means one of them.
//!
//! A hypothesis is held unless the notes rule out its chord (see `evidence`); hypotheses that leave the same
//! listener state are held as one, the others kept as its pasts (see `merged`).

pub mod audit;
pub mod continuations;
pub mod evidence;
pub mod exits;
pub mod listener;
pub mod pending;
pub mod proposals;
pub mod segment_extension;
pub mod step;
pub mod timing;

use super::layers::Layers;
use super::model::KeyHypothesisId;
use super::moment::Moment;
use super::ruleset::RuleSet;
use crate::engine::search::listener::alternative::Alternative;
use crate::engine::search::pending::commit;
use crate::memory::bass::{BASS_HELD, BassMemory};
use crate::offers::offer::pool::SharedPools;
use crate::score::slicing::Reckoning;
use crate::score::slicing::Slice;
use crate::score::texture::TextureAnalysis;
use std::sync::Arc;
use step::Search;
use timing::{SearchPart, SearchTiming, Stopwatch};

#[derive(Clone, Debug)]
pub struct Config {
    /// Whether a new chord opens only where the notes point away from the chord held before it
    /// (`search::listener::chord`).
    pub chord_entry: bool,
    /// The most states held after a slice, a guard on running time only: where more remain, the search aborts with
    /// a report. Zero sets no limit.
    pub safety_stop: usize,
    /// Opens a reading in another key than the one held only where a sign in the notes points to that key
    /// (see `rules::key::sign`).
    pub key_entry_sign: bool,
    /// Records what became of everything proposed at each slice (see `audit`), for tests.
    pub record_holding: bool,
    /// How the score's time and metre are reckoned where it is sliced. The search reads slices already cut, so it
    /// is the callers that slice the score who apply it (`slice_score_with`).
    pub reckoning: Reckoning,
    /// The alternatives to decisions of the listener state switched on, one bit for each
    /// (`listener::alternative`).
    pub listener_alternatives: u128,
    /// Holds the local tonics possible as one set in a listener state, where histories leave the same state but
    /// for their local tonic (`listener::merge`, docs/design/listener-state.md, decision 18).
    pub listener_key_set: bool,
    /// The order in which the search takes the histories proposed at a slice, merges them and stores their pasts,
    /// for the tests that show it decides nothing (`listener::order`).
    pub listener_order: listener::order::Order,
    /// Reads the texture of the piece, the voices a passage implies, before the search
    /// (docs/design/listener-state.md, "Texture"). No condition reads it yet; `harmo explain` reports it.
    pub texture_analysis: bool,
    /// How far a history whose chord the notes rule out rehears it, a new chord opening after it whatever the
    /// tests that keep a chord from giving way say (`listener::rehear`): 0, not at all; 1, those tests set aside;
    /// 2, the test of a new chord's entry as well.
    pub listener_rehear: u8,
    /// Whether a slice at which the conditions on where a kind of nonchord tone may come, and on when a chord may
    /// give way, rule out every chord proposed after every history held is heard again with them set aside
    /// (`listener::undo`): 0, not; 1, heard again.
    pub listener_undo: u8,
}

/// The alternatives to decisions of the listener state on by default: trials that passed every check together and
/// were judged right where they act.
const ALTERNATIVES_ON: [Alternative; 6] = [
    Alternative::SignChromaticTone,
    Alternative::BassPedalRest,
    Alternative::PedalRestSounded,
    Alternative::PedalRestRoot,
    Alternative::BassPedalEnds,
    Alternative::NinthLeft,
];

impl Default for Config {
    fn default() -> Config {
        Config {
            chord_entry: true,
            safety_stop: 20000,
            key_entry_sign: true,
            record_holding: false,
            reckoning: Reckoning::default(),
            listener_alternatives: ALTERNATIVES_ON
                .iter()
                .fold(0, |bits, &alternative| bits | alternative as u128),
            listener_key_set: true,
            listener_order: listener::order::Order::Proposed,
            texture_analysis: false,
            listener_rehear: 0,
            listener_undo: 0,
        }
    }
}

pub struct Analysis {
    /// Every hypothesis held, and every chord hypothesis that one of them interprets.
    /// The key layer's ranking at each slice is the hypotheses held after it.
    pub layers: Layers,
    /// The states held at the end, in their order. Only reports that may use hindsight read them; what is heard at a
    /// moment is read through `Heard`.
    pub settled: Vec<KeyHypothesisId>,
    /// The time the search spent on each layer's work.
    pub timing: SearchTiming,
    /// What became of everything proposed at each slice. Empty unless `Config::record_holding` is set.
    pub holding: Vec<audit::SliceAudit>,
    /// The pools from which readings were offered last, shared by the readers of a moment (`OfferPool::for_offers`).
    pub offer_pools: SharedPools,
    /// The texture of the whole piece, where `Config::texture_analysis` is set. What it finds at a slice reads no
    /// note after the report point it is asked at.
    pub texture: Option<Arc<TextureAnalysis>>,
}

impl Analysis {
    /// Returns the analysis as it stood once the search had read slice `last`: the hypotheses held, memories
    /// and merged hearings stored by then, and nothing stored after it. The states settled are kept only when
    /// `last` ends the piece.
    pub fn heard_by(&self, last: usize) -> Analysis {
        let is_end = last + 1 == self.layers.bass.len();
        Analysis {
            layers: self.layers.heard_by(last),
            settled: if is_end { self.settled.clone() } else { Vec::new() },
            timing: self.timing,
            holding: self.holding.iter().take(last + 1).cloned().collect(),
            offer_pools: SharedPools::default(),
            texture: self.texture.clone(),
        }
    }
}

pub fn analyze(slices: &[Slice], rules: &RuleSet, config: &Config) -> Analysis {
    let _unscored = crate::engine::unscored::forbid(true);
    listener::alternative::set(config.listener_alternatives);
    listener::merge::set_key_set(config.listener_key_set);
    listener::rehear::set(config.listener_rehear);
    listener::undo::set(config.listener_undo);
    let stopwatch = Stopwatch::start();
    let mut search = Search { rules, config, stopwatch, audit: None };
    let mut holding = Vec::new();
    let mut layers = Layers::default();
    let mut beam: Vec<KeyHypothesisId> = Vec::new();
    let mut settled_keys = Vec::new();
    let mut states_held = 0;
    let bass_params = rules.memory.of(&BASS_HELD);
    for index in 0..slices.len() {
        layers.bass.push(BassMemory::after(layers.bass.last(), slices, index, bass_params));
        let (held, carried) = beam.split_at(states_held);
        let moment = Moment { slices, index, layers: &layers };
        let hear_slice = |search: &mut Search| {
            let mut pending = search.step(&moment, (held, carried));
            let heard = listener::chord::hear_all(&mut pending, &moment);
            let (kept, ruled) = evidence::hold_by_evidence(&pending, &moment, config, &heard);
            (pending, heard, kept, ruled)
        };
        let (mut pending, mut heard, mut kept, mut ruled) = hear_slice(&mut search);
        if kept.is_empty() && !held.is_empty() && listener::undo::level() > 0 {
            (pending, heard, kept, ruled) = listener::undo::heard_again(|| hear_slice(&mut search));
            listener::undo::report(&moment, !kept.is_empty());
        }
        if listener::watch::is_on() {
            let fate = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                let reason = heard.ruled[h.reads.0 as usize];
                reason.map_or("no chord entry".to_string(), |r| format!("ruled: {}", r.name()))
            };
            listener::watch::dropped(&pending, &moment, &pending.key.hypotheses, &kept, &fate);
        }
        if listener::trace::is_on() {
            let line = heard.line.is_some();
            let fate = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                listener::trace::chord_fate(heard.ruled[h.reads.0 as usize], line)
            };
            let culprit = |h: &crate::engine::search::pending::PendingKeyHypothesis| {
                heard.culprits.get(h.reads.0 as usize).copied().flatten()
            };
            let all = (&pending.key.hypotheses[..], &kept[..]);
            listener::trace::dropped(&pending, &moment, all, (&fate, &culprit));
        }
        let record = search.audit.as_mut().map(|audit| audit.listener.insert(Default::default()));
        config.listener_order.apply(&mut kept, index);
        let held =
            listener::hold(&pending, &moment, (kept, &mut settled_keys), (record, config.listener_order));
        assert!(
            config.safety_stop == 0 || held.states <= config.safety_stop,
            "the search aborts: {} states held after slice {index}, above the safety stop of {}",
            held.states,
            config.safety_stop
        );
        states_held = held.states;
        if let Some(mut audit) = search.audit.take() {
            audit::record_held(&mut audit, &pending, ruled, held.kept.len());
            holding.push(audit);
        }
        beam = commit(&mut layers, &pending.chord, held.kept);
        if listener::trace::is_on() {
            listener::trace::committed(&Moment { slices, index, layers: &layers }, &beam);
        }
        if let Some(&first) = beam.first().filter(|_| !held.keys.is_empty()) {
            layers.key_memory.record_keys_now(first, held.keys);
        }
        let Layers { key, chord, merged, .. } = &mut layers;
        merged.record((key, chord), &pending.merged, &beam);
        if let Some(record) = holding
            .last_mut()
            .filter(|a: &&mut audit::SliceAudit| a.slice == index)
            .and_then(|a| a.listener.as_mut())
        {
            record.stored = beam.clone();
        }
        layers.merged.record_pasts(&beam, held.pasts);
        layers.remember(slices);
        search.stopwatch.lap(SearchPart::Shared);
    }
    if std::env::var_os("HARMO_LISTENER_TRACE").is_some() {
        let (entries, hearings, bytes) = layers.merged.size();
        eprintln!(
            "listener record slices={} hypotheses={} entries={entries} pasts={hearings} bytes={bytes}",
            slices.len(),
            layers.key.len()
        );
    }
    let settled = beam;
    search.stopwatch.lap(SearchPart::Shared);
    let timing = search.stopwatch.timing();
    let offer_pools = SharedPools::default();
    let texture = config.texture_analysis.then(|| Arc::new(TextureAnalysis::new(slices)));
    Analysis { layers, settled, timing, holding, offer_pools, texture }
}
