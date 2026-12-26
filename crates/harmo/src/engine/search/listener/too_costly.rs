//! Trial: drops from the search the hypotheses whose reading of the slice costs more to believe than the cheapest one's by
//! more than a number of changes of key (`offers::order::cost`). `HARMO_PRUNE` switches it on (`Test`).

use super::keys::Named;
use super::merge::opening_merged;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::heard::lagged_slice;
use crate::offers::order::Moment as Compared;
use crate::offers::order::cost::{Cost, costs_in, costs_of_keys, margin};
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::cell::RefCell;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How far past the slice the readings are judged, as for the readings offered at the time.
const LAG: f64 = 2.0;

/// `HARMO_PRUNE`: tests joined by commas, each `GROUP/PART:TIMES`. A hypothesis goes where any test drops it.
struct Test {
    /// Which hypotheses are compared: `all`, those that name their chord in one key (`named`) or hold one key (`held`).
    group: String,
    /// What is compared: `total`, `key`, `chord`, or `heldkey`, the key held whatever the chord is named in.
    part: String,
    limit: f64,
}

static TESTS: LazyLock<Vec<Test>> = LazyLock::new(|| {
    let Ok(setting) = std::env::var("HARMO_PRUNE") else { return Vec::new() };
    let test = |text: &str| {
        let (what, times) = text.split_once(':').expect("GROUP/PART:TIMES");
        let (group, part) = what.split_once('/').expect("GROUP/PART");
        let times: f64 = times.parse().expect("a number");
        Test { group: group.into(), part: part.into(), limit: times * margin() }
    };
    setting.split(',').map(test).collect()
});

pub static PROPOSED: AtomicU64 = AtomicU64::new(0);
pub static KEPT: AtomicU64 = AtomicU64::new(0);

pub fn prune(pending: &Pending, moment: &Moment, stated: Named) -> Named {
    if TESTS.is_empty() || stated.len() < 2 {
        return stated;
    }
    let _allowed = crate::engine::unscored::ordering();
    let (all, now) = (moment.slices, moment.index);
    let last = lagged_slice(all, now, LAG);
    let slices = &all[..=last];
    let end = all.get(last + 1).map_or(all[last].start + all[last].duration, |next| next.start);
    let mut places: FastHashMap<(Label, Key), usize> = FastHashMap::default();
    let mut found: Vec<(Label, Key)> = Vec::new();
    let of: Vec<usize> = stated
        .iter()
        .map(|((h, (state, _)), _)| {
            let id = (pending.segment(h).label(), state.play.established);
            *places.entry(id).or_insert_with(|| {
                found.push(id);
                found.len() - 1
            })
        })
        .collect();
    if found.len() < 2 {
        return stated;
    }
    let compared = Compared::of_slices(slices, now, (end, last + 1 == all.len()));
    let labels: Vec<Label> = found.iter().map(|(label, _)| *label).collect();
    let costs = costs_in((slices, now), &compared, &labels);
    let held: Vec<Key> = found.iter().map(|(_, key)| *key).collect();
    let mut keep = vec![true; found.len()];
    for test in TESTS.iter() {
        let amounts: Vec<f64> = match test.part.as_str() {
            "total" => costs.iter().map(Cost::total).collect(),
            "key" => costs.iter().map(|cost| cost.key).collect(),
            "chord" => costs.iter().map(|cost| cost.total() - cost.key).collect(),
            "notes" => costs.iter().map(|cost| 12f64.ln() * cost.unexplained() as f64).collect(),
            "heldkey" => costs_of_keys(&compared, &held),
            part => panic!("unknown part {part}"),
        };
        let is_with = |a: usize, b: usize| match test.group.as_str() {
            "all" => true,
            "named" => labels[a].key == labels[b].key,
            "held" => held[a] == held[b],
            group => panic!("unknown group {group}"),
        };
        for at in 0..found.len() {
            let with = (0..found.len()).filter(|&other| is_with(at, other));
            let least = with.map(|other| amounts[other]).fold(f64::INFINITY, f64::min);
            keep[at] &= amounts[at] - least < test.limit;
        }
    }
    PROPOSED.fetch_add(of.len() as u64, Relaxed);
    if let Ok(range) = std::env::var("HARMO_PRUNE_SHOW") {
        let bounds: Vec<f64> = range.split('-').map(|text| text.parse().expect("a number")).collect();
        if (bounds[0]..=bounds[1]).contains(&all[now].start) {
            let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
            let mut order: Vec<usize> = (0..found.len()).collect();
            order.sort_by(|&a, &b| costs[a].total().total_cmp(&costs[b].total()));
            for at in order {
                let (label, held) = (&labels[at], held[at]);
                eprintln!(
                    "{:.2} {} in {} held {} more {:.1} beat {} span {} key {:.1} steps {}",
                    all[now].start,
                    label.figure(),
                    label.key.name(),
                    held.name(),
                    costs[at].total() - least,
                    costs[at].on_beat,
                    costs[at].over_span,
                    costs[at].key,
                    costs[at].steps
                );
            }
        }
    }
    let mut goes_on: Vec<bool> = of.iter().map(|&place| keep[place]).collect();
    if *AFTER > 0.0 {
        LAST.with_borrow_mut(|last| {
            last.good.clear();
            last.more.clear();
            let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
            for (&(label, _), cost) in found.iter().zip(&costs) {
                last.more.insert(label, (cost.total() - least) / margin());
            }
            for (&(label, _), &keep) in found.iter().zip(&keep) {
                *last.good.entry(label).or_insert(false) |= keep;
            }
            let now = all[now].start;
            for at in (0..goes_on.len()).filter(|&at| !keep[of[at]]) {
                let ((h, _), _) = &stated.as_slice()[at];
                let before = std::iter::once(h.parent).chain(opening_merged(pending, h).iter().copied());
                goes_on[at] = now - last.latest(before) < *AFTER - 1e-6;
            }
        });
    }
    if *ENTRY {
        for (goes_on, ((h, _), _)) in goes_on.iter_mut().zip(stated.iter()) {
            *goes_on |= h.parent != h.previous;
        }
    }
    if !goes_on.iter().any(|&keep| keep) {
        return stated;
    }
    if *WAYS_ON {
        keep_ways_on(pending, &stated, &mut goes_on, |at| costs[of[at]].total());
    }
    KEPT.fetch_add(goes_on.iter().filter(|&&keep| keep).count() as u64, Relaxed);
    let mut at = 0;
    stated.filter_map(|item| {
        at += 1;
        goes_on[at - 1].then_some(item)
    })
}

/// Whether every hypothesis held at the slice before keeps its cheapest way on, so that no reading of an earlier moment ends
/// because the ways on from it cost too much (`HARMO_PRUNE_WAYS`).
static WAYS_ON: LazyLock<bool> = LazyLock::new(|| std::env::var_os("HARMO_PRUNE_WAYS").is_some());

/// Keeps, for each history that the hypotheses kept leave without a way on, the cheapest of its ways on.
fn keep_ways_on(pending: &Pending, stated: &Named, goes_on: &mut [bool], cost: impl Fn(usize) -> f64) {
    // For each history before, the least cost among its ways on, or `None` where one of them is kept.
    let mut before: FastHashMap<u32, Option<f64>> = FastHashMap::default();
    let histories = |at: usize| {
        let ((h, _), _) = &stated.as_slice()[at];
        std::iter::once(h.parent).chain(opening_merged(pending, h).iter().copied()).map(|id| id.0)
    };
    for (at, &is_kept) in goes_on.iter().enumerate() {
        for history in histories(at) {
            let least = before.entry(history).or_insert(Some(f64::INFINITY));
            *least = least.filter(|_| !is_kept).map(|least| least.min(cost(at)));
        }
    }
    let kept = |at: usize| {
        histories(at).any(|history| before[&history].is_some_and(|least| cost(at) <= least + 1e-9))
    };
    let more: Vec<usize> = (0..goes_on.len()).filter(|&at| !goes_on[at] && kept(at)).collect();
    for at in more {
        goes_on[at] = true;
    }
}

/// How long a hypothesis goes on, in quarter notes, once its readings have begun to cost too much (`HARMO_PRUNE_AFTER`).
static AFTER: LazyLock<f64> =
    LazyLock::new(|| std::env::var("HARMO_PRUNE_AFTER").map_or(0.0, |text| text.parse().expect("a number")));

/// When each hypothesis stored last gave a reading that did not cost too much.
#[derive(Default)]
struct Last {
    by_hypothesis: Vec<f64>,
    /// Whether each reading of the slice under way costs little enough.
    good: FastHashMap<Label, bool>,
    /// For the census: how much more than the cheapest each reading costs, in changes of key.
    more: FastHashMap<Label, f64>,
    /// Hypotheses stored, by how much more their reading costs (below 1, 1 to 1.5, to 2, to 3, more), and of those above 1,
    /// by how long they have cost too much (0 to under 1 quarter, under 2, under 4, under 8, more) and by whether their chord
    /// begins at the slice; then the distinct readings and those below 1.
    census: [u64; 16],
}

impl Last {
    fn latest(&self, histories: impl Iterator<Item = KeyHypothesisId>) -> f64 {
        histories.filter_map(|id| self.by_hypothesis.get(id.0 as usize)).copied().fold(0.0, f64::max)
    }
}

thread_local! {
    static LAST: RefCell<Last> = RefCell::default();
}

/// Records, for the hypotheses just stored, when each last gave a reading that did not cost too much.
pub fn record(layers: &Layers, stored: &[KeyHypothesisId], (now, index): (f64, usize)) {
    if *AFTER <= 0.0 {
        return;
    }
    LAST.with_borrow_mut(|last| {
        if index == 0 {
            last.by_hypothesis.clear();
        }
        for &id in stored {
            let parent = layers.key.get(id).parent;
            let when = match last.good.get(&layers.segment(id).label()) {
                Some(false) => last.latest(std::iter::once(parent).chain(layers.merged.pasts_of(id))),
                _ => now,
            };
            let more = last.more.get(&layers.segment(id).label()).copied().unwrap_or(0.0);
            let class = |edges: [f64; 4], value: f64| edges.iter().filter(|&&edge| value >= edge).count();
            last.census[class([1.0, 1.5, 2.0, 3.0], more)] += 1;
            if more >= 1.0 {
                last.census[5 + class([1.0, 2.0, 4.0, 8.0], now - when)] += 1;
                last.census[10] += u64::from(layers.key.get(id).previous == parent);
            }
            if layers.key_memory.keys_now(id).is_some_and(|keys| keys.play.opening) {
                last.census[14] += 1;
                last.census[15] += u64::from(more < 1.0);
            }
            assert_eq!(id.0 as usize, last.by_hypothesis.len());
            last.by_hypothesis.push(when);
        }
        last.census[11] += last.more.len() as u64;
        last.census[12] += last.more.values().filter(|&&more| more < 1.0).count() as u64;
        last.census[13] += 1;
        last.good.clear();
    });
}

/// Prints the census of the search just ended.
pub fn report() {
    LAST.with_borrow_mut(|last| eprintln!("census {:?}", std::mem::take(&mut last.census)));
}

/// Whether only a chord that begins at the slice may be dropped, not one that goes on (`HARMO_PRUNE_ENTRY`).
static ENTRY: LazyLock<bool> = LazyLock::new(|| std::env::var_os("HARMO_PRUNE_ENTRY").is_some());
