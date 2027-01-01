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
use crate::rules::function::vocabulary::interpret_within_degrees;
use crate::rules::key::opening::tonic_triad;
use crate::rules::key::sign::is_dominant_of;
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::sync::Arc;

/// A home key that goes on beneath a key visited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeBeneath {
    pub home: Key,
    pub key: Key,
    /// The slice at which the music goes to the key visited.
    pub left: usize,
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
    /// Each stretch with the place of the first chord that belongs to it (`first_of`).
    within: Vec<(usize, Visit)>,
}

impl HomesHeard {
    fn of(heard: &Heard, config: &OfferConfig) -> HomesHeard {
        let mut line: Vec<((usize, usize), Label)> = Vec::new();
        // Each slice is read as it was first heard once settled, so the only key that it may keep is that of the opening tonic.
        let config = &OfferConfig { keeps_keys: true, ..config.clone() };
        for at in (0..heard.slices().len()).take_while(|&at| is_settled(heard, at, config)) {
            let then = heard.when(at, config.settled_lag);
            let Some(listing) = listing_before_home(&then, config) else { continue };
            let held = line.last().filter(|((_, end), _)| *end == at).map(|(_, label)| *label);
            let held = held.filter(|held| listing.first_in_itself().any(|first| first == *held));
            let Some(first) = held.or_else(|| listing.first_in_itself().next()) else { continue };
            match line.last_mut().filter(|_| held.is_some()) {
                Some(((_, end), _)) => *end = at + 1,
                None => line.push(((at, at + 1), first)),
            }
        }
        let chords: Vec<Label> = line.iter().map(|(_, label)| *label).collect();
        let within = visits(&chords).into_iter().map(|visit| (first_of(&chords, &visit), visit)).collect();
        HomesHeard { line, within }
    }

    /// The names from home of the chord ranked first at the slice, each with that chord and the home key.
    fn names(&self, now: usize) -> impl Iterator<Item = (Label, Label, HomeBeneath)> + '_ {
        let at = self.line.iter().position(|((first, end), _)| (*first..*end).contains(&now));
        at.into_iter().flat_map(move |at| {
            let ranked = self.line[at].1;
            let covers = move |(first, visit): &&(usize, Visit)| (*first..=visit.last).contains(&at);
            self.within.iter().filter(covers).flat_map(move |(first, visit)| {
                let Visit { home, key, .. } = *visit;
                // A dominant before the stretch may be read as applied in another key. It is that of the key visited all the same.
                let chord = match at < visit.first {
                    true => Label::new(key, None, ranked.chord(), ranked.bass()),
                    false => ranked,
                };
                let of_degree = Label::new(home, Some(key), chord.chord(), chord.bass());
                let is_so_named = self.delays_dominant(at, key) || is_home_tonic_in(key, home, &chord);
                let named = visit.read_from_home(&chord).into_iter().chain(is_so_named.then_some(of_degree));
                named.map(move |name| (name, chord, self.beneath(*first, visit)))
            })
        })
    }

    /// Whether the chord at a place of the line is the tonic six-four of the key and delays its dominant, which follows over the same
    /// bass. By its plain numeral in another key, such as V⁶₄, nothing would be said of that.
    fn delays_dominant(&self, at: usize, key: Key) -> bool {
        let (six_four, next) = (self.line[at].1, self.line.get(at + 1).map(|(_, next)| next));
        let is_dominant = |next: &Label| {
            next.reference_key() == key && next.inversion == 0 && is_dominant_of(next.chord(), key)
        };
        let is_over_same_bass = |next: &Label| next.bass() == six_four.bass();
        six_four.chord() == tonic_triad(key)
            && six_four.inversion == 2
            && next.is_some_and(|next| is_dominant(next) && is_over_same_bass(next))
    }

    fn beneath(&self, first: usize, visit: &Visit) -> HomeBeneath {
        let slice = |at: usize| self.line[at].0.0;
        let (left, known) = (slice(first), visit.known_by.map(slice));
        HomeBeneath { home: visit.home, key: visit.key, left, shown_by: visit.shown_by, known }
    }
}

/// Whether the chord is the tonic triad of home, read in the key visited as another degree there, such as IV/V beside I.
fn is_home_tonic_in(key: Key, home: Key, chord: &Label) -> bool {
    let by_way_of_key =
        |chord| interpret_within_degrees(home, chord).iter().any(|function| function.tonicized == Some(key));
    chord.reference_key() == key && chord.chord() == tonic_triad(home) && by_way_of_key(chord.chord())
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
    let labels: Vec<Label> = offered.iter().map(Given::label).collect();
    let named = names_from_home(heard, &labels, config).into_iter();
    let given = |label: Label| offered.iter().find(|given| given.label() == label);
    named
        .filter_map(|(name, chord, beneath)| Some(given(chord)?.renamed(name, Question::FromHome(beneath))))
        .collect()
}

/// Those names, each with the chord that it names and the home key.
pub fn names_from_home(
    heard: &Heard,
    offered: &[Label],
    config: &OfferConfig,
) -> Vec<(Label, Label, HomeBeneath)> {
    // The home key comes back after the moment, and is known to once its chord there is settled.
    let next = heard.now() + 1;
    if next >= heard.slices().len() || !is_settled(heard, next, config) {
        return Vec::new();
    }
    let key = (heard.music(), config.readings());
    let homes = heard.shared_pools().homes.get_or_build(key, || Arc::new(HomesHeard::of(heard, config)));
    let mut named: Vec<(Label, Label, HomeBeneath)> = Vec::new();
    for (name, chord, beneath) in homes.names(heard.now()) {
        let is_new = !offered.contains(&name) && !named.iter().any(|(other, _, _)| *other == name);
        if is_new && offered.contains(&chord) {
            named.push((name, chord, beneath));
        }
    }
    named
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::Mode;

    fn is_home_tonic(root: &str, quality: Quality) -> bool {
        let major_key = |tonic| Key::new(tpc_from_name(tonic).unwrap(), Mode::Major);
        let root = tpc_from_name(root).unwrap();
        let chord = Label::new(major_key("G"), None, Chord { root, quality }, root);
        is_home_tonic_in(major_key("G"), major_key("C"), &chord)
    }

    #[test]
    fn the_tonic_of_home_is_the_fourth_degree_of_its_dominant() {
        assert!(is_home_tonic("C", Quality::Major));
    }

    #[test]
    fn another_chord_of_the_key_visited_is_no_tonic_of_home() {
        assert!(!is_home_tonic("A", Quality::Minor));
    }
}
