//! Finds the moments whose notes state no chord: a single line, bare octaves or two voices whose notes, over a
//! quarter note on either side, hold no complete triad. There the harmony is implied rather than stated, and
//! the notes alone do not decide between several readings (Kostka, Payne and Almén 2023, pp. 131, 153, 213;
//! Temperley 2001, pp. 159–160). The verdicts judge such moments apart from the rest.

/// How far on either side of a frame the notes are read, in frames: a quarter note.
pub const REACH_FRAMES: usize = 8;

/// The most pitch classes that may sound together anywhere near a frame whose texture is thin.
pub const MOST_SOUNDING_TOGETHER: u32 = 2;

/// Returns, for each frame, whether its texture is thin: some note sounds within a quarter note of it, no
/// moment there sounds more than two pitch classes together, and the pitch classes sounding there, taken
/// together, hold no complete triad and no dominant seventh's root, third and seventh.
/// `sounding` gives the pitch classes sounding at each frame, one bit each.
pub fn thin_frames(sounding: &[u16]) -> Vec<bool> {
    (0..sounding.len())
        .map(|frame| {
            let window =
                &sounding[frame.saturating_sub(REACH_FRAMES)..(frame + REACH_FRAMES).min(sounding.len())];
            let together = window.iter().map(|mask| mask.count_ones()).max().unwrap_or(0);
            let heard = window.iter().fold(0, |all, mask| all | mask);
            heard != 0 && together <= MOST_SOUNDING_TOGETHER && !states_chord(heard)
        })
        .collect()
}

/// The intervals above a root, in semitones, that make a chord stated by the notes: the third and fifth of
/// each triad, and the major third and minor seventh of a dominant seventh, whose fifth is often left out.
const STATED_CHORDS: [[u8; 2]; 5] = [[4, 7], [3, 7], [3, 6], [4, 8], [4, 10]];

/// Reports whether the pitch classes hold every note of a triad, or a dominant seventh without its fifth.
pub fn states_chord(pitch_classes: u16) -> bool {
    stated_chord(pitch_classes).is_some()
}

/// Returns the notes of the chord that `states_chord` finds, as pitch classes.
pub fn stated_chord(pitch_classes: u16) -> Option<[u8; 3]> {
    let has = |pc: u8| pitch_classes & (1 << (pc % 12)) != 0;
    let on = |root: u8| STATED_CHORDS.map(|[a, b]| [root, (root + a) % 12, (root + b) % 12]);
    (0..12u8).filter(|&root| has(root)).flat_map(on).find(|chord| chord.iter().all(|&class| has(class)))
}
