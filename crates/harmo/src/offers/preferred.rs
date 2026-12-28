//! Which of the readings offered at a moment are preferred (docs/design/preferred-readings.md): the one ranked first, and any
//! other with a good reason of its own (`rules`). The rest stay offered, as possible. Nothing here changes what is offered or
//! its order.
//!
//! The strong beat's chord is read from the same `Heard` as the moment, so nothing here uses music heard after the readings can
//! be given.

pub mod reasons;
pub mod rules;

use crate::heard::Heard;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::sounds_together;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::offered_given;
use crate::offers::order::cost::{Cost, KeyStanding, costs, key_standings, margin, unexplained_in_part};
use crate::offers::order::{Moment, tied_groups};
use crate::pitch::pitch_class;
use crate::rules::chord::condition::change::sounds_another_chord;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use reasons::{Because, KeySign};

/// The metric level from which a beat is strong: the start of a bar, or of its second half.
const STRONG_BEAT: u8 = 3;

/// Decides which of the readings offered of the moment heard are preferred: for each, in the order given, why, or `None` where it
/// is only possible.
pub fn preferred(heard: &Heard, offered: &[Given], config: &OfferConfig) -> Vec<Option<Because>> {
    let labels: Vec<Label> = offered.iter().map(Given::label).collect();
    let ranks = tied_groups(heard, &labels, config);
    let mut chosen: Vec<Option<Because>> =
        ranks.iter().map(|&rank| (rank == 0).then_some(Because::RankedFirst)).collect();
    if chosen.iter().all(Option::is_some) {
        return chosen;
    }
    let _ordering = crate::engine::unscored::ordering();
    let compared = Compared::of(heard, offered, (labels, ranks));
    add(&mut chosen, compared.going_on_from_strong_beat(heard, config));
    for find in [Compared::chords_of_moment, Compared::in_close_keys, Compared::dominant_sevenths] {
        let found = find(&compared, &chosen);
        add(&mut chosen, found);
    }
    chosen
}

/// Adds the readings found to those preferred, each of which keeps the first reason found.
fn add(chosen: &mut [Option<Because>], found: Vec<(usize, Because)>) {
    for (index, why) in found {
        chosen[index].get_or_insert(why);
    }
}

/// What the rules compare the readings offered by.
struct Compared {
    labels: Vec<Label>,
    ranks: Vec<usize>,
    costs: Vec<Cost>,
    /// How many notes each chord leaves unexplained over the part of the beat.
    in_part: Vec<usize>,
    /// Whether every note sounding belongs to the chord, and its own notes sound together somewhere in its span.
    is_stated: Vec<bool>,
    keys: Vec<KeyStanding>,
}

impl Compared {
    fn of(heard: &Heard, offered: &[Given], (labels, ranks): (Vec<Label>, Vec<usize>)) -> Compared {
        let moment = Moment::alone(heard);
        let is_stated = |given: &Given| {
            let chord = given.label().chord();
            holds_every_note(&heard.slices()[heard.now()], chord)
                && sounds_together(heard.slices(), given.span(heard), chord)
        };
        Compared {
            costs: costs(&moment, &labels),
            in_part: unexplained_in_part(&moment, &labels),
            is_stated: offered.iter().map(is_stated).collect(),
            keys: key_standings(&moment, &labels),
            labels,
            ranks,
        }
    }

    /// `rules::STRONG_BEAT_CHORD`
    fn going_on_from_strong_beat(&self, heard: &Heard, config: &OfferConfig) -> Vec<(usize, Because)> {
        let (slices, now) = (heard.slices(), heard.now());
        let strong = unit(slices, now, STRONG_BEAT).onset;
        if strong == now {
            return vec![];
        }
        let first = ranked_first_at(heard, strong, config);
        let is_beat = |slice: &&Slice| slice.metric_level >= BEAT_LEVEL || slice.is_held_over(BEAT_LEVEL);
        let is_replaced =
            |chord| slices[strong + 1..=now].iter().filter(is_beat).any(|s| sounds_another_chord(s, chord));
        let goes_on = |label: &Label| first.contains(label) && !is_replaced(label.chord());
        self.all()
            .filter(|&i| goes_on(&self.labels[i]))
            .map(|i| (i, Because::GoesOn { from: strong }))
            .collect()
    }

    /// `rules::MOMENT_CHORD`
    fn chords_of_moment(&self, chosen: &[Option<Because>]) -> Vec<(usize, Because)> {
        let find = |i: usize| {
            let in_key = || self.all().filter(|&j| self.labels[j].key == self.labels[i].key);
            let ahead = in_key().filter(|&j| chosen[j].is_some()).min_by_key(|&j| self.ranks[j])?;
            let place = |j: usize| (self.in_part[j], self.ranks[j]);
            let is_best = in_key().all(|j| place(i) <= place(j));
            let is_better = self.in_part[i] < self.in_part[ahead];
            (is_best && is_better && self.is_stated[i])
                .then(|| (i, Because::FitsMoment { better_than: self.labels[ahead] }))
        };
        self.all().filter_map(find).collect()
    }

    /// `rules::CLOSE_KEY`
    fn in_close_keys(&self, chosen: &[Option<Because>]) -> Vec<(usize, Because)> {
        let find = |i: usize| {
            let label = &self.labels[i];
            let names_same_chord = |j: &usize| {
                chosen[*j].is_some()
                    && self.labels[*j].key != label.key
                    && is_same_chord(&self.labels[*j], label)
            };
            let sign = |j: usize| {
                let is_likelier_around = self.keys[i].around > self.keys[j].around;
                let sign = is_likelier_around.then_some(KeySign::BarsAround);
                let sign = sign.or(self.keys[i].stays_open.map(KeySign::StaysOpen))?;
                Some((i, Because::CloseKey { beside: self.labels[j], sign }))
            };
            let is_close = self.keys[i].short_of_best < margin();
            is_close.then(|| self.all().filter(names_same_chord).find_map(sign)).flatten()
        };
        self.all().filter_map(find).collect()
    }

    /// `rules::DOMINANT_SEVENTH`
    fn dominant_sevenths(&self, chosen: &[Option<Because>]) -> Vec<(usize, Because)> {
        let find = |i: usize| {
            let stands_for = |j: &usize| {
                chosen[*j].is_some()
                    && self.labels[*j].key == self.labels[i].key
                    && is_dominant_seventh_of(&self.labels[i], &self.labels[*j])
                    && self.costs[i].unexplained() <= self.costs[*j].unexplained()
            };
            let beside = self.all().find(stands_for)?;
            Some((i, Because::DominantSeventh { beside: self.labels[beside] }))
        };
        self.all().filter_map(find).collect()
    }

    fn all(&self) -> std::ops::Range<usize> {
        0..self.labels.len()
    }
}

/// The readings ranked first at an earlier slice, by all that has been heard now.
fn ranked_first_at(heard: &Heard, at: usize, config: &OfferConfig) -> Vec<Label> {
    let heard = heard.when(at, f64::INFINITY);
    let Some(pool) = OfferPool::for_offers(&heard, config) else { return vec![] };
    let labels: Vec<Label> = offered_given(&heard, &pool, config).iter().map(Given::label).collect();
    let ranks = tied_groups(&heard, &labels, config);
    labels.into_iter().zip(ranks).take_while(|(_, rank)| *rank == 0).map(|(label, _)| label).collect()
}

fn holds_every_note(slice: &Slice, chord: Chord) -> bool {
    slice.notes.iter().all(|note| chord.member_index_enharmonic(note.tpc).is_some())
}

/// Whether two readings name the same notes as one chord over one bass, however spelled.
fn is_same_chord(a: &Label, b: &Label) -> bool {
    let chord = |label: &Label| (pitch_class(label.root), label.quality, label.inversion);
    chord(a) == chord(b)
}

/// Whether `seventh` is the dominant seventh chord whose upper notes are the leading-tone chord `leading`: V⁷ for vii°, or for
/// either of its sevenths.
fn is_dominant_seventh_of(seventh: &Label, leading: &Label) -> bool {
    let is_leading = matches!(
        leading.quality,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh
    );
    let third = (pitch_class(seventh.root) + 4) % 12;
    seventh.quality == Quality::DominantSeventh && is_leading && third == pitch_class(leading.root)
}
