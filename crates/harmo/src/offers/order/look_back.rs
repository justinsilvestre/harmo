//! Going back from a cadence: once a dominant has gone to its tonic, both in root position, and the listener hears the music in
//! that key, the chords that led there are heard in it too, as far back as they make sense there. "The continuation makes us
//! reinterpret in retrospect" (Aldwell, Schachter and Cadwallader 2019, p. 248). How far that is, textbooks tell by a test of each
//! chord: "Find the point of modulation; that is, the first chord that seems to be functioning more naturally in the second key
//! than in the first one", then "back up one chord", where "a diatonic common chord" should stand (Kostka, Payne and Almén 2023,
//! p. 304).

use super::chords::{self, HeardChord};
use super::{KEYS, KeyFits, SegmentsHeard, resolution};
use crate::score::slicing::Slice;

/// A stretch of music heard in the key of the cadence it leads to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookBack {
    /// The key of the cadence.
    pub key: usize,
    /// The key heard before, where the stretch doesn't begin its phrase.
    pub before: Option<usize>,
    /// The first slice of the stretch: of the first chord that belongs to the new key and not to the one before.
    pub from: usize,
    /// The slice at which the tonic of the cadence arrives, and the last of the stretch.
    pub arrival: (usize, usize),
}

static WAY: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
    std::env::var("LB").unwrap_or_default().split(',').map(String::from).collect()
});
fn way(name: &str) -> bool {
    WAY.iter().any(|w| w == name)
}

/// The stretch that leads to the cadence at which the chord with index `at` arrives, if one is heard there.
pub fn look_back(slices: &[Slice], heard: &SegmentsHeard, at: usize) -> Option<LookBack> {
    if !way("look") {
        return None;
    }
    let chords = &if !way("split") { &heard.chords } else { &heard.apart };
    let (dominant, tonic) = (chords.get(at.checked_sub(1)?)?, &chords[at]);
    let key = (0..KEYS).find(|&key| {
        chords::resolves(dominant, tonic, key) && (key % 2 == 1 || tonic.raised_until.is_none())
    })?;
    if !chords::is_cadence(slices, dominant, tonic) || !chords::is_dominant(dominant.chord, key) {
        return None;
    }
    if first_at(slices, heard, tonic.slice) & 1 << key == 0
        || way("alone")
            && KeyFits::before_look_back(slices, heard, (tonic.slice, slices.len() - 1)).first() != key
    {
        return None;
    }
    let begins = (1..=dominant.slice).rev().find(|&at| chords::begins_phrase(slices, at)).unwrap_or(0);
    let begins = if way("fermata") {
        (1..=dominant.slice).rev().find(|&at| slices[at].phrase != slices[at - 1].phrase).unwrap_or(0)
    } else {
        begins
    };
    let heard_in =
        |index: usize| *heard.first_keys[index].get_or_init(|| first_at(slices, heard, chords[index].slice));
    let is_natural_in_one = |index: usize| {
        (0..KEYS).any(|other| {
            other != key && heard_in(index) & 1 << other != 0 && chords::is_natural(&chords[index], other)
        })
    };
    let mut first = at;
    let mut already = false;
    for index in (0..at).rev() {
        let chord = &chords[index];
        if chord.slice < begins {
            break;
        }
        let before = heard_in(index);
        if before == 1 << key && !way("on") {
            already = true;
            break;
        }
        let next = chords[index + 1].slice;
        let is_foreign = !way("nonotes")
            && (chord.slice..next).any(|slice| {
                let notes = resolution::essential(slices, slice) & !of_key(key);
                let members = if chords::is_applied(chord.chord, key) {
                    chord.chord.members().fold(0, |set, note| set | 1 << crate::pitch::pitch_class(note))
                } else {
                    0
                };
                let strange = notes & !members;
                strange != 0 && {
                    let before = first_at(slices, heard, slice);
                    (0..KEYS).any(|other| {
                        other != key && before & 1 << other != 0 && strange & !of_key(other) == 0
                    })
                }
            });
        if is_foreign {
            break;
        }
        let makes_sense = chords::is_natural(chord, key)
            || chords::is_applied(chord.chord, key) && !is_natural_in_one(index);
        if !makes_sense
            || !way("past") && index + 1 < at && index > 0 && {
                let (dominant, tonic) = (&chords[index - 1], chord);
                chords::is_cadence(slices, dominant, tonic)
                    && (0..KEYS).any(|other| {
                        other != key
                            && before & 1 << other != 0
                            && chords::is_dominant(dominant.chord, other)
                            && chords::resolves(dominant, tonic, other)
                    })
            }
        {
            break;
        }
        first = index;
    }
    let own = |index: &usize| {
        heard_in(*index) == 1 << key || chords::is_natural(&chords[*index], key) && !is_natural_in_one(*index)
    };
    let own = if already { (first < at).then_some(first)? } else { (first..at).find(own)? };
    let own = if way("back1") { own.saturating_sub(1).max(first) } else { own };
    let (from, before) = (chords[own].slice, heard_in(own));
    let prepares = (0..at)
        .rev()
        .map(|index| &chords[index])
        .find(|chord| !chords::is_dominant_or_six_four(chord.chord, key));
    let is_prepared = prepares.is_some_and(|chord| {
        chord.slice >= chords[first].slice.min(chords[own.saturating_sub(1)].slice)
            && chords::is_predominant(chord.chord, key)
    });
    let until = chords.get(at + 1).map_or(slices.len() - 1, |next| next.slice);
    let ends =
        (tonic.slice + 1..=until).any(|at| chords::begins_phrase(slices, at)) || until == slices.len() - 1;
    let ends_fermata = (tonic.slice + 1..=until).any(|at| slices[at].phrase != slices[at - 1].phrase)
        || until == slices.len() - 1;
    if way("pre") && !is_prepared
        || way("end") && !ends
        || way("either") && !(ends || is_prepared)
        || way("eitherf") && !(ends_fermata || is_prepared)
    {
        return None;
    }
    if way("debug") {
        let named = |k: usize| super::key_name(k, 0);
        eprintln!(
            "m{} {} -> {} in {}, before {}; from m{} t{} first chord m{}",
            slices[tonic.slice].measure,
            crate::pitch::tpc_name(dominant.chord.root),
            crate::pitch::tpc_name(tonic.chord.root),
            named(key),
            (0..KEYS).filter(|k| before & 1 << k != 0).map(named).collect::<Vec<_>>().join("/"),
            slices[from].measure,
            slices[from].start,
            slices[chords[first].slice].measure
        );
    }
    let next = chords.get(at + 1).map_or(slices.len(), |next| next.slice);
    let is_left =
        |at: &usize| slices[*at].notes.iter().any(|note| tonic.chord.member_index(note.tpc).is_none());
    let last = (tonic.slice + 1..next).find(is_left).unwrap_or(next) - 1;
    Some(LookBack { key, before: None, from, arrival: (tonic.slice, last) })
}

fn of_key(key: usize) -> u16 {
    let mode = if key % 2 == 1 { crate::theory::key::Mode::Minor } else { crate::theory::key::Mode::Major };
    super::key_notes(mode).iter().fold(0, |set, step| set | 1 << ((key as u8 / 2 + step) % 12))
}

fn first_at(slices: &[Slice], heard: &SegmentsHeard, at: usize) -> u32 {
    let end =
        (at + 1..slices.len()).find(|&next| super::begins_group(slices, next)).unwrap_or(slices.len()) - 1;
    KeyFits::before_look_back(slices, heard, (at, end)).level_with_first()
}

/// The stretches that hold slice `now`, by the cadences heard after it.
pub fn stretches(slices: &[Slice], heard: &SegmentsHeard, now: usize) -> Vec<LookBack> {
    let chords: &[HeardChord] = if !way("split") { &heard.chords } else { &heard.apart };
    let next = chords.partition_point(|chord| chord.slice <= now).saturating_sub(1);
    (next..chords.len())
        .filter_map(|at| *heard.looked_back[at].get_or_init(|| look_back(slices, heard, at)))
        .filter(|stretch| (stretch.from..=stretch.arrival.1).contains(&now))
        .collect()
}

/// A trial's dump: every arrival of a dominant at its tonic with the chords before it, once the piece is over.
pub fn arrivals(slices: &[Slice]) -> Vec<serde_json::Value> {
    use serde_json::json;
    let heard = SegmentsHeard::of(slices);
    let chords = &heard.chords;
    let naturals = |chord: &HeardChord| {
        (0..KEYS).filter(|&k| chords::is_natural(chord, k)).fold(0u32, |set, k| set | 1 << k)
    };
    let rows: Vec<_> = (0..chords.len()).map(|i| {
        let chord = &chords[i];
        let next = chords.get(i + 1).map_or(slices.len(), |next| next.slice);
        // Every essential note sounding, with the keys level first where each new set of notes sounds.
        let mut notes: Vec<(u16, u32, f64)> = Vec::new();
        for slice in chord.slice..next {
            let now = resolution::essential(slices, slice);
            if notes.iter().all(|(before, ..)| now & !before != 0) {
                notes.push((now, first_at(slices, &heard, slice), slices[slice].start));
            }
        }
        let cadence = if i > 0 { (0..KEYS).filter(|&k| {
            let before = &chords[i - 1];
            chords::resolves(before, chord, k) && chords::is_cadence(slices, before, chord) && chords::is_dominant(before.chord, k)
                && (k % 2 == 1 || chord.raised_until.is_none())
        }).collect::<Vec<_>>() } else { Default::default() };
        let weak = if i > 0 { (0..KEYS).filter(|&k| {
            let before = &chords[i - 1];
            chords::resolves(before, chord, k) && (k % 2 == 1 || chord.raised_until.is_none())
        }).collect::<Vec<_>>() } else { Default::default() };
        let is_left = |at: &usize| slices[*at].notes.iter().any(|note| chord.chord.member_index(note.tpc).is_none());
        let last = (chord.slice + 1..next).find(is_left).unwrap_or(next);
        json!({"t": slices[chord.slice].start, "e": if last < slices.len() { slices[last].start } else { 1e9 },
            "m": slices[chord.slice].measure, "c": format!("{}{:?}", chord.chord.root, chord.chord.quality), "l": slices[chord.slice].metric_level,
            "k": first_at(slices, &heard, chord.slice), "nat": naturals(chord),
            "app": (0..KEYS).filter(|&k| chords::is_applied(chord.chord, k)).fold(0u32, |set, k| set | 1 << k),
            "pre": (0..KEYS).filter(|&k| chords::is_predominant(chord.chord, k)).fold(0u32, |set, k| set | 1 << k),
            "dom": (0..KEYS).filter(|&k| chords::is_dominant_or_six_four(chord.chord, k)).fold(0u32, |set, k| set | 1 << k),
            "n": notes, "cad": cadence, "res": weak,
            "p": slices[chord.slice].phrase,
            "g": (chord.slice + 1..next.min(slices.len() - 1) + 1).any(|at| at < slices.len() && chords::begins_phrase(slices, at)),
        })
    }).collect();
    let all = |at: usize| {
        slices[at].notes.iter().fold(0u16, |set, note| set | 1 << crate::pitch::pitch_class(note.tpc))
    };
    let per_slice: Vec<_> = (0..slices.len())
        .map(|at| {
            json!([
                slices[at].start,
                slices[at].metric_level,
                slices[at].phrase,
                all(at),
                resolution::essential(slices, at),
                slices[at].bass().map(|bass| crate::pitch::pitch_class(bass.tpc)),
                first_at(slices, &heard, at),
                at > 0 && chords::begins_phrase(slices, at),
                slices[at].measure
            ])
        })
        .collect();
    let segments: Vec<_> = heard
        .firsts
        .iter()
        .zip(&heard.likelihoods.heard)
        .map(|(first, by_key)| {
            json!([slices[*first].start, by_key.map(|p| (p * 1000.0).round() / 1000.0).to_vec()])
        })
        .collect();
    vec![json!(rows), json!(per_slice), json!(segments)]
}
