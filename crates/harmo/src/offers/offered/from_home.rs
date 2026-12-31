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
}

impl HomeBeneath {
    /// The numeral of the visited key's tonic triad in the home key.
    pub fn degree(&self) -> String {
        degree_of(self.home, self.key)
    }
}

/// The chords ranked first in the music heard, each with its slices, and the stretches of them within a home key that has come back.
pub struct HomesHeard {
    line: Vec<((usize, usize), Label)>,
    visits: Vec<Visit>,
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
        let mut visits = visits(&chords);
        let within: Vec<Visit> = visits.clone();
        visits.retain(|visit| visit.shown_by == ShownBy::Return || lies_within_home(&chords, visit, &within));
        HomesHeard { line, visits }
    }

    /// The names from home of the chord ranked first at the slice, each with that chord and the home key.
    fn names(&self, now: usize) -> impl Iterator<Item = (Label, Label, HomeBeneath)> + '_ {
        let at = self.line.iter().position(|((first, end), _)| (*first..*end).contains(&now));
        at.into_iter().flat_map(move |at| {
            let chord = self.line[at].1;
            let covers = move |visit: &&Visit| (visit.first..=visit.last).contains(&at);
            self.visits.iter().filter(covers).filter_map(move |visit| {
                let left = self.line[visit.first].0.0;
                let back = self.line[visit.known_by.unwrap_or(self.line.len() - 1)].0.0;
                let beneath = HomeBeneath { home: visit.home, key: visit.key, left, back };
                Some((visit.read_from_home(&chord)?, chord, beneath))
            })
        })
    }
}

/// Whether the home key stands right after the visit, or after others that follow it, and right before it, unless the music opens
/// with it.
fn lies_within_home(chords: &[Label], visit: &Visit, visits: &[Visit]) -> bool {
    let is_visited = |at: usize| {
        visits.iter().any(|other| other.home == visit.home && (other.first..=other.last).contains(&at))
    };
    let after = (visit.last + 1..chords.len()).find(|&at| !is_visited(at));
    let before = (0..visit.first).rev().find(|&at| !is_visited(at));
    let is_home = |at: usize| chords[at].key == visit.home;
    after.is_some_and(is_home) && before.is_none_or(is_home)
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
