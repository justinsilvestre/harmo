//! The chord of a key visited, named from the home key that goes on beneath it (docs/design/listener-state.md, "The reading from
//! home").
//!
//! The search gives a key up where another one's dominant sounds, so in a stretch of ii–V–i in F♯ minor within D major no
//! interpretation holds D major. When D major comes back, the listener knows that it went on, and hears the stretch as its iii: such
//! chords are "labeled in relation to" the chord they lead to (Burstein and Straus 2016, p. 386), and a passage that returns to the
//! first key "immediately" might "more properly be called a tonicization" (Kostka, Payne and Almén 2023, p. 256). The finding is that
//! of `readers::key_beneath`, from the readings ranked first at each slice once settled.

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::listing_before_home;
use crate::offers::offered::reasons::Question;
use crate::readers::key_beneath::{ShownBy, Visit, degree_of, visits};
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::sync::Arc;

/// A home key that goes on beneath a key visited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeBeneath {
    pub home: Key,
    pub key: Key,
    /// The slice at which the music goes to the key visited, and the one at which the home key comes back.
    pub left: usize,
    pub back: usize,
    /// Whether the music opens in the key visited, so that the home key comes for the first time at `back`.
    pub opens_music: bool,
    pub shown_by: ShownBy,
    /// The slice that showed which key is home, or `None` where the end of the music did.
    pub known: Option<usize>,
}

impl HomeBeneath {
    /// The numeral of the visited key's tonic triad in the home key.
    pub fn degree(&self) -> String {
        degree_of(self.home, self.key)
    }
}

/// The chords ranked first in the music heard, each with its slices, and the stretches of them within a home key.
pub struct HomesHeard {
    line: Vec<((usize, usize), Label)>,
    within: Vec<WithinHome>,
}

/// A visit with the places of the first chord that belongs to it and of the chord at which the home key follows.
struct WithinHome {
    visit: Visit,
    first: usize,
    back: usize,
}

impl HomesHeard {
    fn of(heard: &Heard, config: &OfferConfig) -> HomesHeard {
        let mut line: Vec<((usize, usize), Label)> = Vec::new();
        for at in (0..heard.slices().len()).take_while(|&at| is_settled(heard, at, config)) {
            let then = heard.when(at, config.settled_lag);
            let Some(listing) = listing_before_home(&then, config) else { continue };
            let held = line.last().filter(|((_, end), _)| *end == at).map(|(_, label)| *label);
            let held = held.filter(|held| listing.ranked_first().any(|first| first == *held));
            let Some(first) = held.or_else(|| listing.ranked_first().next()) else { continue };
            match line.last_mut().filter(|_| held.is_some()) {
                Some(((_, end), _)) => *end = at + 1,
                None => line.push(((at, at + 1), first)),
            }
        }
        let chords: Vec<Label> = line.iter().map(|(_, label)| *label).collect();
        let visits = visits(&chords);
        let within = visits.iter().filter_map(|visit| within_home(&chords, visit, &visits)).collect();
        HomesHeard { line, within }
    }

    /// The names from home of the chord ranked first at the slice, each with that chord and the home key.
    fn names(&self, now: usize) -> impl Iterator<Item = (Label, Label, HomeBeneath)> + '_ {
        let at = self.line.iter().position(|((first, end), _)| (*first..*end).contains(&now));
        at.into_iter().flat_map(move |at| {
            let ranked = self.line[at].1;
            let covers = move |within: &&WithinHome| (within.first..=within.visit.last).contains(&at);
            self.within.iter().filter(covers).filter_map(move |within| {
                // A dominant before the stretch may be read as applied in another key. It is that of the key visited all the same.
                let chord = match at < within.visit.first {
                    true => Label::new(within.visit.key, None, ranked.chord(), ranked.bass()),
                    false => ranked,
                };
                Some((within.visit.read_from_home(&chord)?, chord, self.beneath(within)))
            })
        })
    }

    fn beneath(&self, WithinHome { visit, first, back }: &WithinHome) -> HomeBeneath {
        let slice = |at: usize| self.line[at].0.0;
        HomeBeneath {
            home: visit.home,
            key: visit.key,
            left: slice(*first),
            back: slice(*back),
            opens_music: *first == 0,
            shown_by: visit.shown_by,
            known: visit.known_by.map(slice),
        }
    }
}

/// The visit as it lies within its home key: that key stands right after it, or after others that follow it, and right before it,
/// unless the music opens with it. A home key that the listener learns of only later, by its close, may be far from the visit, and
/// then no reading is named from it.
fn within_home(chords: &[Label], visit: &Visit, visits: &[Visit]) -> Option<WithinHome> {
    let first = first_of(chords, visit);
    let is_visited = |at: usize| {
        let covers = |other: &Visit| (first_of(chords, other)..=other.last).contains(&at);
        visits.iter().any(|other| other.home == visit.home && covers(other))
    };
    let is_home = |at: &usize| chords[*at].key == visit.home;
    if let (ShownBy::Return, Some(back)) = (visit.shown_by, visit.known_by) {
        return Some(WithinHome { visit: visit.clone(), first, back });
    }
    let back = (visit.last + 1..chords.len()).find(|&at| !is_visited(at)).filter(is_home)?;
    let before = (0..first).rev().find(|&at| !is_visited(at));
    before.as_ref().is_none_or(is_home).then(|| WithinHome { visit: visit.clone(), first, back })
}

/// The place of the first chord of a visit, with the dominants that point to its key right before it, in whatever key they are read:
/// V⁶₅/♭VI in B♭ before a stretch in G♭ belongs to that stretch.
fn first_of(chords: &[Label], visit: &Visit) -> usize {
    let points_there = |at: &usize| chords[*at].tonicized == Some(visit.key);
    (0..visit.first).rev().take_while(points_there).last().unwrap_or(visit.first)
}

/// Whether enough has been heard after a slice for its readings to stand as they do once settled.
fn is_settled(heard: &Heard, at: usize, config: &OfferConfig) -> bool {
    let horizon = heard.slices()[at].start + config.settled_lag;
    heard.is_over() || heard.end() > horizon + 1e-6
}

/// The chord of the moment named from each home key that has been heard to go on beneath, where the readings `offered` have that
/// chord in the key visited, and lack the name.
pub fn named_from_home(heard: &Heard, offered: &[Given], config: &OfferConfig) -> Vec<Given> {
    // The home key comes back after the moment, and is known to once its chord there is settled.
    let next = heard.now() + 1;
    if next >= heard.slices().len() || !is_settled(heard, next, config) {
        return Vec::new();
    }
    let key = (heard.music(), config.offers());
    let homes = heard.shared_pools().homes.get_or_build(key, || Arc::new(HomesHeard::of(heard, config)));
    let given = |label: Label| offered.iter().find(|given| given.label() == label);
    let mut named: Vec<Given> = Vec::new();
    for (name, chord, beneath) in homes.names(heard.now()) {
        let is_new = given(name).is_none() && !named.iter().any(|other| other.label() == name);
        if let Some(chord) = given(chord).filter(|_| is_new) {
            named.push(chord.renamed(name, Question::FromHome(beneath)));
        }
    }
    named
}
