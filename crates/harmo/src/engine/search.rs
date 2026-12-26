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
pub mod decisions;
pub mod evidence;
pub mod exits;
#[cfg(test)]
pub mod fixture;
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
use crate::engine::search::pending::commit;
use crate::memory::bass::{BASS_HELD, BassMemory};
use crate::offers::offer::pool::SharedPools;
use crate::score::slicing::Slice;
use crate::score::texture::TextureAnalysis;
use std::sync::Arc;
use step::Search;
use timing::{SearchPart, SearchTiming, Stopwatch};

#[derive(Clone, Debug)]
pub struct Config {
    /// The most states held after a slice, a guard on running time only: where more remain, the search aborts with
    /// a report. Zero sets no limit.
    pub safety_stop: usize,
    /// Records what became of everything proposed at each slice (see `audit`), for tests.
    pub record_holding: bool,
    /// Records what each step decided of everything proposed at each slice (see `decisions`), for `considered`.
    pub record_decisions: bool,
    /// The order in which the search takes the histories proposed at a slice, merges them and stores their pasts,
    /// for the tests that show it decides nothing (`listener::order`).
    pub listener_order: listener::order::Order,
    /// Reads the texture of the piece, the voices a passage implies, before the search
    /// (docs/design/listener-state.md, "Texture"). No condition reads it yet; `harmo explain` reports it.
    pub texture_analysis: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            safety_stop: 20000,
            record_holding: false,
            record_decisions: false,
            listener_order: listener::order::Order::Proposed,
            texture_analysis: false,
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
    /// What each step decided at each slice. Empty unless `Config::record_decisions` is set.
    pub decisions: Vec<decisions::SliceDecisions>,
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
            decisions: self.decisions.iter().take(last + 1).cloned().collect(),
            offer_pools: SharedPools::default(),
            texture: self.texture.clone(),
        }
    }
}

pub fn analyze(slices: &[Slice], rules: &RuleSet, config: &Config) -> Analysis {
    let _unscored = crate::engine::unscored::forbid(true);
    crate::rules::key::mode::begin_search();
    let stopwatch = Stopwatch::start();
    let mut search = Search { rules, config, stopwatch, audit: None, decisions: None };
    let mut holding = Vec::new();
    let mut decisions = Vec::new();
    let mut layers = Layers::default();
    let mut beam: Vec<KeyHypothesisId> = Vec::new();
    let mut keys_heard = listener::given_up::KeysHeard::default();
    let mut states_held = 0;
    let bass_params = rules.memory.of(&BASS_HELD);
    layers.listened.take_examined();
    for index in 0..slices.len() {
        layers.listened.begin_slice();
        for look_ahead in crate::rules::LOOK_AHEADS {
            layers.listened.extend_by(slices, look_ahead);
        }
        layers.bass.push(BassMemory::after(layers.bass.last(), slices, index, bass_params));
        let (held, carried) = beam.split_at(states_held);
        let moment = Moment { slices, index, layers: &layers };
        let mut pending = search.step(&moment, (held, carried));
        let ruled = listener::chord::hear_all(&mut pending, &moment);
        let mut decided = evidence::hold_by_evidence(&mut pending, &moment, &ruled);
        let left_out = decided.left_out.iter().map(|(h, by)| (h, format!("ruled: {}", by.ruled.name())));
        listener::watch::dropped(&pending, &moment, left_out);
        listener::trace::contradicted(&pending, &moment, &decided);
        let record = search.audit.as_mut().map(|audit| audit.listener.insert(Default::default()));
        config.listener_order.apply(decided.kept.as_mut_slice(), index);
        let held = listener::hold(
            &pending,
            &moment,
            (decided.kept, &mut keys_heard),
            (record, config.listener_order),
        );
        assert!(
            config.safety_stop == 0 || held.states <= config.safety_stop,
            "the search aborts: {} states held after slice {index}, above the safety stop of {}",
            held.states,
            config.safety_stop
        );
        states_held = held.states;
        let behind = layers.keys_behind.last().copied().unwrap_or_default();
        layers.keys_behind.push(behind.after(&slices[index], &keys_heard.established));
        if let Some(mut audit) = search.audit.take() {
            audit::record_held(&mut audit, &pending, &decided.left_out, held.kept.len());
            holding.push(audit);
        }
        if let Some(mut record) = search.decisions.take() {
            record.record_dropped(&pending, decided.left_out.iter().map(|(h, why)| (h, *why)));
            record.record_dropped(&pending, held.by_opening.iter().map(|((h, _), why)| (h, *why)));
            record.record_dropped(&pending, held.by_key.iter().map(|((h, _), why)| (h, *why)));
            decisions.push(record);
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
        listener::too_costly::record(&layers, &beam, (slices[index].start, index));
        layers.remember(slices);
        layers.listened.take_examined();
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
    if std::env::var_os("HARMO_PRUNE_STATS").is_some() {
        use listener::too_costly::{KEPT, PROPOSED};
        listener::too_costly::report();
        let sum = |count: &std::sync::atomic::AtomicU64| count.load(std::sync::atomic::Ordering::Relaxed);
        let (_, pasts, bytes) = layers.merged.size();
        eprintln!(
            "pruned slices={} hypotheses={} pasts={pasts} bytes={bytes} so-far-proposed={} so-far-kept={}",
            slices.len(),
            layers.key.len(),
            sum(&PROPOSED),
            sum(&KEPT)
        );
    }
    let settled = beam;
    search.stopwatch.lap(SearchPart::Shared);
    let timing = search.stopwatch.timing();
    let offer_pools = SharedPools::default();
    let texture = config.texture_analysis.then(|| Arc::new(TextureAnalysis::new(slices)));
    Analysis { layers, settled, timing, holding, decisions, offer_pools, texture }
}
