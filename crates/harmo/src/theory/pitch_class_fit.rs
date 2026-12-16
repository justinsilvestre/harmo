//! Measures how well a set of pitch classes, such as a chord's, fits the notes sounding over a stretch of music.

/// The charge for each tone of a pitch-class set that does not sound,
/// as a share of the span's total sounding duration spread over the set's tones.
/// This and the constant below come from the advisory review of round 20.
pub const MISSING_TONE_CHARGE: f64 = 0.3;

/// The charge for a four-note set, as a share of the span's total sounding duration.
pub const FOUR_NOTE_CHARGE: f64 = 0.1;

/// The candidate chord shapes in semitones above the root: major, minor, diminished, augmented,
/// dominant seventh, major seventh, minor seventh, half-diminished seventh and diminished seventh.
pub const TEMPLATES: [&[u8]; 9] = [
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 3, 6],
    &[0, 4, 8],
    &[0, 4, 7, 10],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 3, 6, 10],
    &[0, 3, 6, 9],
];

/// A set of pitch classes, one bit per pitch class with C as bit 0.
pub type PcSet = u16;

/// How long each pitch class sounds within a span, in quarter notes, with C first.
pub type PcWeights = [f64; 12];

/// Returns how well a pitch-class set fits the sounding notes: the duration of sounding tones
/// in the set, less the duration of those outside it, less the charges for missing tones
/// and for a four-note set.
#[track_caller]
pub fn fit(set: PcSet, weights: &PcWeights) -> f64 {
    crate::engine::unscored::touched("pitch-class set fit");
    let total: f64 = weights.iter().sum();
    let (mut inside, mut missing) = (0.0, 0);
    for pc in members(set) {
        inside += weights[pc];
        missing += (weights[pc] <= 0.0) as usize;
    }
    let size = set.count_ones() as f64;
    let missing_charge = MISSING_TONE_CHARGE * total * missing as f64 / size;
    let four_note_charge = if size == 4.0 { FOUR_NOTE_CHARGE * total } else { 0.0 };
    2.0 * inside - total - missing_charge - four_note_charge
}

/// Returns the set of a template's pitch classes above a root.
pub fn transpose(template: &[u8], root: u8) -> PcSet {
    template.iter().fold(0, |set, interval| set | 1 << ((root + interval) % 12))
}

/// Returns the pitch classes of a set, from C up.
pub fn members(set: PcSet) -> impl Iterator<Item = usize> {
    (0..12).filter(move |pc| set & (1 << pc) != 0)
}
