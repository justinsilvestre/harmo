//! The key that a moment keeps whatever comes later, since it had shown itself as the moment was first heard.

use crate::heard::Heard;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::config::OfferConfig;
use crate::offers::offered::holders::{Listing, listing, listing_before_home, ranked_first_unkept};
use crate::offers::order::{SegmentsHeard, key_index};
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use serde::{Serialize, Serializer};
use std::sync::Arc;

/// The key in which a moment was first heard, which it keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptKey {
    pub key: usize,
    pub why: WhyKept,
}

/// Why a moment keeps the key in which it was first heard, from what is heard in the stay around it, the music that was first heard in
/// that key without a break.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum WhyKept {
    /// Its dominant goes to its tonic, both in root position: the slice of the tonic, the moment or a later one.
    Cadence { tonic: usize },
    /// Its own dominant is heard there, at the slice `dominant`, but none in the stretch that all the music heard gives to the key that
    /// it would put first, `later`, and that key isn't the one the stay only visits it from.
    Dominant {
        dominant: usize,
        #[serde(serialize_with = "by_name")]
        later: Key,
    },
    /// The music opens on its tonic, and the moment lies in that chord (`opening_tonic`). Somewhere in the music heard its dominant goes to
    /// its tonic, first at the slice `tonic`.
    Opening { tonic: usize },
}

fn by_name<S: Serializer>(key: &Key, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&key.name())
}

/// The key that the moment keeps, where what comes after it was first heard would put another first.
pub fn kept_key(heard: &Heard, config: &OfferConfig) -> Option<KeptKey> {
    if let Some(key) = opening_tonic(heard) {
        let opening = Opening { heard, config: config.unkept() };
        let here = opening.readings(heard.now())?;
        if is_first(&here, key) {
            return None;
        }
        // A chord that lacks a member doesn't come in as one of its own (`chords::heard`), but may have another root.
        let is_opening_chord =
            here.ranked_first().any(|label| usize::from(pitch_class(label.root)) == key / 2);
        if let Some(tonic) = opening.confirmed(key).filter(|_| is_opening_chord) {
            return Some(KeptKey { key, why: WhyKept::Opening { tonic } });
        }
    }
    let first = First { heard, config };
    let now = heard.now();
    if first.of(now).last() == heard.last() {
        return None;
    }
    let key = first.only_key(now)?;
    let now_first = ranked_first_unkept(heard, config)?;
    if now_first.iter().any(|label| key_of(label) == key) {
        return None;
    }
    let later = Later { heard, config: config.unkept() };
    let cadence = first.cadence(key).map(|tonic| WhyKept::Cadence { tonic });
    let why = cadence.or_else(|| {
        let dominant = first.dominant(key)?;
        let later = later.without_dominant(&now_first)?;
        (!first.is_visit_from(index(later), key)).then_some(WhyKept::Dominant { dominant, later })
    });
    why.map(|why| KeptKey { key, why })
}

/// The key whose tonic the first chord heard is, where the moment lies in it: a major or minor triad in root position, with which the
/// music begins at the start of a bar or half bar, unless the next chord lies a fifth below, and the first was its dominant. Its notes may
/// come in one by one.
fn opening_tonic(heard: &Heard) -> Option<usize> {
    let segments = SegmentsHeard::shared(heard);
    let first = segments.chords().first()?;
    let next =
        segments.chords().iter().find(|other| pitch_class(other.chord.root) != pitch_class(first.chord.root));
    if next.is_some_and(|next| heard.now() >= next.slice) {
        return None;
    }
    let mode = match first.chord.quality {
        Quality::Major => Mode::Major,
        Quality::Minor => Mode::Minor,
        _ => return None,
    };
    let root = pitch_class(first.chord.root);
    let opening = &heard.slices()[..=first.slice];
    let mut notes = opening.iter().flat_map(|slice| &slice.notes);
    let is_over_root =
        notes.clone().min_by_key(|note| note.midi).is_some_and(|bass| pitch_class(bass.tpc) == root);
    let holds_them = notes.all(|note| first.chord.member_index_enharmonic(note.tpc).is_some());
    let is_dominant = next.is_some_and(|next| (pitch_class(next.chord.root) + 12 - root) % 12 == 5);
    (opening[0].metric_level > BEAT_LEVEL && is_over_root && holds_them && !is_dominant)
        .then(|| key_index(root, mode))
}

/// The slices as all the music heard orders their readings, no key being kept and no chord named from home. Which chords those are is
/// found from the readings of the opening (`from_home`), among others.
struct Opening<'a> {
    heard: &'a Heard<'a>,
    config: OfferConfig,
}

impl Opening<'_> {
    fn readings(&self, at: usize) -> Option<Arc<Listing>> {
        listing_before_home(&self.heard.when(at, f64::INFINITY), &self.config)
            .filter(|listing| listing.ranked_first().next().is_some())
    }

    /// The first tonic triad of `key` in the music heard to which a dominant of the key goes, in any position.
    fn confirmed(&self, key: usize) -> Option<usize> {
        let mut is_after_dominant = false;
        let mut heard = (0..=self.heard.last()).filter_map(|at| Some((at, self.readings(at)?)));
        let tonic = heard.find(|(_, listing)| {
            let is_tonic = || listing.ranked_first().any(|label| is_tonic_triad(&label, key));
            let is_confirmed = is_after_dominant && is_tonic();
            is_after_dominant = is_dominant(listing, key);
            is_confirmed
        });
        tonic.map(|(at, _)| at)
    }
}

/// The slices as all the music heard orders their readings, no key being kept.
struct Later<'a> {
    heard: &'a Heard<'a>,
    config: OfferConfig,
}

impl Later<'_> {
    fn readings(&self, at: usize) -> Option<Arc<Listing>> {
        listing(&self.heard.when(at, f64::INFINITY), &self.config)
            .filter(|listing| listing.ranked_first().next().is_some())
    }

    /// The key of `here`, the readings ranked first at the moment, where none of its dominants is heard in the stretch around the moment
    /// in which that key is ranked first without a break.
    fn without_dominant(&self, here: &[Label]) -> Option<Key> {
        let now = self.heard.now();
        let later = here.first()?.key;
        let key = index(later);
        let before = stay((0..now).rev(), key, |at| self.readings(at));
        let after = stay(now + 1..=self.heard.last(), key, |at| self.readings(at));
        let has_dominant = here.iter().any(|label| is_dominant_reading(label, key))
            || before.chain(after).any(|(_, listing)| is_dominant(&listing, key));
        (!has_dominant).then_some(later)
    }
}

/// The slices from the first of `slices` on that have readings, as long as one in `key` is ranked first.
fn stay(
    slices: impl Iterator<Item = usize>,
    key: usize,
    readings: impl Fn(usize) -> Option<Arc<Listing>>,
) -> impl Iterator<Item = (usize, Arc<Listing>)> {
    let heard = slices.filter_map(move |at| Some((at, readings(at)?)));
    heard.take_while(move |(_, listing)| is_first(listing, key))
}

/// The slices as each was first heard, once its readings had settled.
struct First<'a> {
    heard: &'a Heard<'a>,
    config: &'a OfferConfig,
}

impl<'a> First<'a> {
    fn of(&self, at: usize) -> Heard<'a> {
        self.heard.when(at, self.config.settled_lag)
    }

    /// The readings of a slice, if it has any.
    fn readings(&self, at: usize) -> Option<Arc<Listing>> {
        listing(&self.of(at), self.config).filter(|listing| listing.ranked_first().next().is_some())
    }

    /// The key of the readings ranked first at a slice, if they share one.
    fn only_key(&self, at: usize) -> Option<usize> {
        let listing = self.readings(at)?;
        let key = key_of(&listing.ranked_first().next()?);
        listing.ranked_first().all(|label| key_of(&label) == key).then_some(key)
    }

    /// The slices of the stay in `key` after the moment, in their order, with their readings.
    fn after(&self, key: usize) -> impl Iterator<Item = (usize, Arc<Listing>)> {
        stay(self.heard.now() + 1..=self.heard.last(), key, |at| self.readings(at))
    }

    /// The slices of the stay in `key` before the moment, from the last back.
    fn before(&self, key: usize) -> impl Iterator<Item = (usize, Arc<Listing>)> {
        stay((0..self.heard.now()).rev(), key, |at| self.readings(at))
    }

    /// Whether the stay in `key` only visits it from `home`, the key first heard on both sides of it.
    fn is_visit_from(&self, home: usize, key: usize) -> bool {
        let next = |slices: &mut dyn Iterator<Item = usize>| {
            slices.filter_map(|at| self.readings(at)).find(|listing| !is_first(listing, key))
        };
        let now = self.heard.now();
        let is_home = |listing: Option<Arc<Listing>>| listing.is_some_and(|listing| is_first(&listing, home));
        is_home(next(&mut (0..now).rev())) && is_home(next(&mut (now + 1..=self.heard.last())))
    }

    /// Where the dominant of `key` is heard in the stay: the moment, or else the nearest before it, or else after it.
    fn dominant(&self, key: usize) -> Option<usize> {
        let now = self.heard.now();
        let here = self.readings(now).map(|listing| (now, listing));
        let mut stay = here.into_iter().chain(self.before(key)).chain(self.after(key));
        stay.find(|(_, listing)| is_dominant(listing, key)).map(|(at, _)| at)
    }

    /// The first tonic of `key`, at the moment or later in the stay, that its dominant goes to, both in root position.
    fn cadence(&self, key: usize) -> Option<usize> {
        let now = self.heard.now();
        let mut last = self.before(key).next().map(|(_, listing)| listing);
        let here = self.readings(now).map(|listing| (now, listing));
        for (at, listing) in here.into_iter().chain(self.after(key)) {
            let is_after_dominant = last.is_some_and(|last| is_on(&last, key, DOMINANT));
            if is_after_dominant && is_on(&listing, key, TONIC) {
                return Some(at);
            }
            last = Some(listing);
        }
        None
    }
}

/// How many semitones the root of a chord lies above the tonic, and the qualities it may have.
type OnDegree = (u8, &'static [Quality]);
const TONIC: OnDegree = (0, &[Quality::Major, Quality::Minor]);
const DOMINANT: OnDegree = (7, &[Quality::Major, Quality::DominantSeventh]);

/// Whether a reading ranked first is that chord of `key`, in root position.
fn is_on(listing: &Listing, key: usize, (above, qualities): OnDegree) -> bool {
    let is_it = |label: Label| {
        key_of(&label) == key
            && label.tonicized.is_none()
            && label.inversion == 0
            && (pitch_class(label.root) + 12 - pitch_class(label.key.tonic)) % 12 == above
            && qualities.contains(&label.quality)
    };
    listing.ranked_first().any(is_it)
}

/// Whether a reading ranked first is a dominant of `key` (`is_dominant_reading`).
fn is_dominant(listing: &Listing, key: usize) -> bool {
    listing.ranked_first().any(|label| is_dominant_reading(&label, key))
}

/// Whether the reading is a dominant of `key`, in any position: a chord on its fifth degree with the leading tone, or a leading-tone
/// chord.
fn is_dominant_reading(label: &Label, key: usize) -> bool {
    let above = (pitch_class(label.root) + 12 - pitch_class(label.key.tonic)) % 12;
    let has_leading_tone = match above {
        7 => matches!(label.quality, Quality::Major | Quality::DominantSeventh | Quality::Augmented),
        11 => matches!(
            label.quality,
            Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh
        ),
        _ => false,
    };
    key_of(label) == key && label.tonicized.is_none() && has_leading_tone
}

/// Whether the reading is the tonic triad of `key`, in any position.
fn is_tonic_triad(label: &Label, key: usize) -> bool {
    key_of(label) == key
        && label.tonicized.is_none()
        && pitch_class(label.root) == pitch_class(label.key.tonic)
        && matches!(label.quality, Quality::Major | Quality::Minor)
}

fn is_first(listing: &Listing, key: usize) -> bool {
    listing.ranked_first().any(|label| key_of(&label) == key)
}

fn key_of(label: &Label) -> usize {
    index(label.key)
}

fn index(key: Key) -> usize {
    key_index(pitch_class(key.tonic), key.mode)
}
