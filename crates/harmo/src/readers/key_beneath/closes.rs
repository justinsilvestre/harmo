//! Which keys have closed, and which have gone on after it.

use crate::rules::key::opening::tonic_triad;
use crate::theory::chord::Quality;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// The keys that a dominant and tonic in root position have closed so far.
#[derive(Default)]
pub struct Closes {
    before: Option<Label>,
    closed: Vec<Key>,
}

impl Closes {
    /// Hears the next chord. Returns whether its key had closed earlier and now goes on to a chord on another root. The tonic
    /// triad of the home key brings the music home and doesn't go on in the key that closed.
    pub fn hear(&mut self, chord: &Label, home: Key) -> bool {
        let is_close = self.before.is_some_and(|before| is_close(&before, chord));
        self.before = Some(*chord);
        if is_close && !self.closed.contains(&chord.key) {
            self.closed.push(chord.key);
        }
        let is_elsewhere = chord.root != chord.key.tonic || chord.tonicized.is_some();
        let is_home = chord.key != home && chord.chord() == tonic_triad(home);
        is_elsewhere && !is_home && self.closed.contains(&chord.key)
    }

    /// Returns the key of the last chord heard, if it has closed.
    pub fn closed_last(&self) -> Option<Key> {
        self.before.map(|chord| chord.key).filter(|key| self.closed.contains(key))
    }

    /// Forgets the closes of every key but one, so that a key must close again before it can take the place of that one.
    pub fn forget_others(&mut self, kept: Key) {
        self.closed.retain(|&key| key == kept);
    }
}

/// Reports whether two neighboring chords close a key: its V or V7 and its tonic triad, both in root position.
pub fn is_close(before: &Label, chord: &Label) -> bool {
    before.key == chord.key && is_plain_dominant(before) && is_tonic_in_root_position(chord)
}

/// Returns the first dominant by which chords that follow one another point to a key, in that key or applied to its tonic: a V
/// or vii° that isn't a chord of the home key too, or that goes to the tonic triad of the key. That triad may be the chord
/// `after` them, which the music may already hear as a degree of home.
pub fn own_dominant<'a>(
    (chords, after): (&'a [Label], Option<&Label>),
    key: Key,
    home: Key,
) -> Option<&'a Label> {
    let goes_to_tonic =
        |at: usize| chords.get(at + 1).or(after).is_some_and(|next| next.chord() == tonic_triad(key));
    let is_own = |(at, chord): (usize, &Label)| {
        is_dominant_of(chord, key) && (!is_diatonic(chord.chord(), home) || goes_to_tonic(at))
    };
    chords.iter().enumerate().find(|&found| is_own(found)).map(|(_, chord)| chord)
}

/// Reports whether the chord is a V or vii° of the key, with or without a seventh.
fn is_dominant_of(chord: &Label, key: Key) -> bool {
    let is_leading = matches!(
        chord.quality,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh
    );
    let is_fifth = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let above_tonic = chord.root - key.tonic;
    chord.reference_key() == key && ((above_tonic == 1 && is_fifth) || (above_tonic == 5 && is_leading))
}

/// Reports whether a dominant triad or seventh chord, in any position, goes to the tonic triad of its key.
pub fn is_dominant_to_tonic(chord: &Label, next: &Label) -> bool {
    let is_dominant = chord.tonicized.is_none() && chord.root == chord.key.tonic + 1;
    is_dominant && next.key == chord.key && is_tonic_triad(next)
}

fn is_plain_dominant(chord: &Label) -> bool {
    chord.tonicized.is_none()
        && chord.root == chord.key.tonic + 1
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
        && chord.inversion == 0
}

/// Returns the key whose tonic triad the chord is, whatever key it is read in.
pub fn triad_key(chord: &Label) -> Option<Key> {
    let keys = [Mode::Major, Mode::Minor].map(|mode| Key::new(chord.root, mode));
    keys.into_iter().find(|&key| chord.chord() == tonic_triad(key))
}

/// Reports whether the chord is the tonic triad of its key.
pub fn is_tonic_triad(chord: &Label) -> bool {
    chord.tonicized.is_none() && chord.chord() == tonic_triad(chord.key)
}

pub fn is_tonic_in_root_position(chord: &Label) -> bool {
    is_tonic_triad(chord) && chord.inversion == 0
}
