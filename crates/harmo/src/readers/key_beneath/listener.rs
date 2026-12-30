//! The home key as a listener holds it while the chords go by, and the stretches heard within it.

use super::closes::{self, Closes};
use super::findings::{found, pointed};
use super::{ShownBy, Visit};
use crate::rules::key::opening::{has_as_degree, tonic_triad};
use crate::theory::key::Key;
use crate::theory::label::Label;

/// The home key as a listener holds it, and the stretches heard since.
pub struct Listener<'a> {
    chords: &'a [Label],
    home: Key,
    /// Whether the home key has closed and gone on, or the music opened on its tonic.
    is_settled: bool,
    /// Every stretch in a key since the music began, up to the moment at which the first key is settled.
    opening: Vec<Stretch>,
    /// The stretches in other keys since the home key last sounded.
    away: Vec<Stretch>,
    closes: Closes,
    visits: Vec<Visit>,
}

impl<'a> Listener<'a> {
    pub fn opening(chords: &'a [Label], first: &Label) -> Listener<'a> {
        let is_settled = closes::is_tonic_triad(first);
        let (opening, away, visits) = (vec![], vec![], vec![]);
        Listener { chords, home: first.key, is_settled, opening, away, closes: Closes::default(), visits }
    }

    /// Hears the chords from first to last, and returns the stretches heard within a home key.
    pub fn listen(mut self) -> Vec<Visit> {
        for (at, chord) in self.chords.iter().enumerate() {
            self.hear(at, chord);
        }
        self.hear_the_end();
        self.visits
    }

    fn hear(&mut self, at: usize, chord: &Label) {
        extend(&mut self.opening, at, chord.key);
        match chord.key == self.home {
            true => self.come_back(at),
            false => extend(&mut self.away, at, chord.key),
        }
        if self.closes.hear(chord, self.home) {
            self.settle(chord.key, Some(at));
        }
    }

    /// The last key counts as settled where it closes the music, since nothing is left that could take it elsewhere.
    fn hear_the_end(&mut self) {
        if let Some(key) = self.closes.closed_last().filter(|_| !self.is_settled) {
            self.settle(key, None);
        }
    }

    /// Hears the home key again after the stretches away from it.
    fn come_back(&mut self, at: usize) {
        let away = std::mem::take(&mut self.away);
        self.hear_within(&away, ShownBy::Return, Some(at));
    }

    /// Takes a key that has closed and gone on as the home key from now on.
    fn settle(&mut self, key: Key, at: Option<usize>) {
        if !self.is_settled && key != self.home {
            let opening = std::mem::take(&mut self.opening);
            self.home = key;
            self.hear_within(&opening, ShownBy::Settling, at);
        }
        if key != self.home {
            self.home = key;
            self.closes.forget_others(key);
        }
        self.is_settled = true;
        self.away.clear();
    }

    /// Hears the stretches within the home key, if every one of them is in the key of one of its degrees. A change between
    /// major and minor on the home tonic is no visit and keeps none from being one.
    fn hear_within(&mut self, stretches: &[Stretch], shown_by: ShownBy, known_by: Option<usize>) {
        let home = self.home;
        let others: Vec<&Stretch> = stretches.iter().filter(|s| s.key.tonic != home.tonic).collect();
        if !others.iter().all(|stretch| has_as_degree(home, stretch.key)) {
            return;
        }
        for &&stretch in &others {
            let Stretch { key, first, last } = stretch;
            let is_said = self.visits.iter().any(|visit| visit.first == first);
            if is_said || self.opens_on_tonic(key) {
                continue;
            }
            let Some(dominant) = self.own_dominant(stretch) else { continue };
            let mut visit = Visit { first, last, home, key, shown_by, known_by, found: vec![] };
            visit.found = vec![found(&visit, others.len()), pointed(&visit, dominant)];
            self.visits.push(visit);
        }
    }

    /// Reports whether the music opens on the tonic triad of the key, in whatever key that chord is read. Such a key can be the
    /// home key itself, so that it is not said to be visited.
    fn opens_on_tonic(&self, key: Key) -> bool {
        self.chords[0].chord() == tonic_triad(key)
    }

    /// Returns the dominant that points to the key of the stretch. It may come just before it as an applied chord.
    fn own_dominant(&self, Stretch { key, first, last }: Stretch) -> Option<&'a Label> {
        let chords = &self.chords[first.saturating_sub(1)..=last];
        closes::own_dominant((chords, self.chords.get(last + 1)), key, self.home)
    }
}

fn extend(stretches: &mut Vec<Stretch>, at: usize, key: Key) {
    match stretches.last_mut().filter(|last| last.key == key && last.last + 1 == at) {
        Some(last) => last.last = at,
        None => stretches.push(Stretch { key, first: at, last: at }),
    }
}

/// A stretch of neighboring chords in one key.
#[derive(Clone, Copy)]
struct Stretch {
    key: Key,
    first: usize,
    last: usize,
}
