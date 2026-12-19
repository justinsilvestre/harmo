//! Trial settings that each put back the alternative to one decision of docs/design/listener-state.md, try a
//! proposed revision of one, or turn on a change kept off because its blind sample did not support it, so
//! that the decision can be judged against it by a blind sample. All are off by default except the
//! trials that passed every check and were judged right where they act (`ALTERNATIVES_ON` in the search's
//! configuration). The rules that read them are reached without the search's configuration, so the search
//! sets them for the whole process as it starts (`set`); every piece of a run is analysed with the same
//! configuration.

use std::sync::atomic::{AtomicU64, Ordering};

/// The alternative to a decision, as a bit of `Config::listener_alternatives`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u128)]
pub enum Alternative {
    /// Decision 9: the chord before stays held through another chord the notes state wherever that chord shares
    /// two notes with it.
    ChangeShared = 1,
    /// Decision 10: the test by figure's grounds that the design names none for rule a chord out as well: a
    /// note outside the chord that follows another within its segment, and a chord the notes leave without
    /// support.
    FigureGrounds = 4,
    /// Decision 4: before any key is held, the first chord brings in the keys it is the tonic or dominant of,
    /// in place of the keys whose scale holds the notes.
    OpeningTonicDominant = 64,
    /// Decision 4, proposed revision ("The key of the first chord"): where the first chord is the tonic triad of the
    /// opening reading's key, that reading is held beside the other opening readings as a key held: no note outside
    /// its scale rules it out, and a sign that settles another opening reading leaves it held, the other key coming
    /// in beside it as a local tonic.
    FirstChordKey = 262144,
    /// The notes of a chord foreign to the key held count toward a sign only while the chord sounds: up to the
    /// first new harmony whose bass lies outside the chord, within the look-ahead (KPA pp. 256, 304).
    SignWithinChord = 1 << 52,
    /// With `SignWithinChord`: they count from where the chord's notes began as well, back to the new harmony
    /// that began them, within the look-ahead before the slice.
    SignFromChordStart = 1 << 53,
    /// Decision 9: a passing or neighbor chord over a bass struck by step that lasts longer than the chord before
    /// was heard before it rules that chord out: it is no embellishment of it.
    ChangeOutlasts = 17179869184,
    /// With `ChangeOutlasts`, the reading the design leaves open: the chord is ruled out only where the other chord
    /// has lasted more than twice as long as the chord before was heard before it.
    ChangeOutlastsTwice = 34359738368,
    /// Decision 9: a chord kept through another chord the notes state must see that change settle before its
    /// history opens a new chord: where a chord opens after a chord whose change is still in play, the history is
    /// ruled out, unless the chord opening has the chord before's root, the chord before returning, or the bass
    /// goes on by step in the direction it came to the other chord by, a passing chord between the two.
    ChangeUnsettled = 1 << 38,
    /// With `ChangeUnsettled`, the reading the sources leave open: a change over a held bass, a pedal point, need
    /// not settle before a new chord opens.
    ChangeUnsettledHeld = 1 << 39,
    /// With `ChangeUnsettled`: a change at the chord's first slice need not settle before a new chord opens.
    ChangeUnsettledStart = 1 << 40,
    /// With `ChangeUnsettled`: the history may open a new chord wherever the bass leaves the other chord's bass by
    /// step, in either direction, as a passing or neighbor tone is left (B&S pp. 128–129), not only on in the direction
    /// it came by.
    ChangeUnsettledStepAny = 1 << 41,
    /// Decision 24: where the notes bear out no reading of the moment, the readings over the bass heard whose root
    /// has sounded are held, the members not yet heard being what is open; only where none is does the moment
    /// leave every reading in play. Where the notes state no chord, every reading in play is left, as before.
    OfferByRoot = 1 << 36,
    /// Decision 9: a held bass that is the root of the chord the notes state over it is no pedal of the chord held,
    /// which leaves play as over a bass that moved: a pedal "contains the root of the prolonged harmony" (Caplin
    /// 1998, p. 25). It holds where another chord is first stated over the held bass and while that change is in
    /// play.
    PedalRoot = 1 << 57,
    /// With `PedalRoot`: it holds as well while a change in play from the chord's first slice goes on over the bass
    /// it began over, which then is the root of the chord stated, not of the chord held.
    PedalRootFromStart = 1 << 58,
    /// Decision 38: the note outside the chord held may have been struck earlier in the chord and still sound,
    /// where a note of the triad is struck at the slice that makes it whole (Burstein and Straus 2016, p. 125).
    ChangeStruckEarlier = 1 << 43,
    /// With `ChangeStruckEarlier`: not where the root of the chord held sounds beside the triad, outside it. The
    /// notes struck at the slice are then the chord's own over its root still heard, as G3–C4 struck under B♭4–D5
    /// held from C–E–B♭–D over C: a chord-span is "any continuous span of music with a single root" (Temperley 2001,
    /// p. 149) (`listener_change_struck_earlier` 2).
    ChangeStruckApart = 1 << 70,
    /// Decision 38: a seventh above the root of the chord held counts as no note outside it in the test of a
    /// change only where, with the chord's triad, it makes one of "the five most common seventh-chord qualities"
    /// (Kostka, Payne and Almén 2023, p. 218): a major seventh over a minor, diminished or augmented triad, or a
    /// second seventh over a seventh chord, is a note outside the chord like any other.
    ChangeSeventhQuality = 1 << 45,
    /// Decision 10: a note above the bass held as a pedal point from a chord it belonged to is a pedal of the chord
    /// that lacks it only once it ends as a chord tone, "when the harmony is once more in agreement with it"
    /// (Kostka, Payne and Almén 2023, p. 210): its kind is not yet shown until its line leaves its pitch class, and
    /// where the line leaves it under a chord that lacks it, or at the slice where that chord gives way to
    /// another, it fits no kind.
    UpperPedalEnds = 1 << 46,
    /// With `UpperPedalEnds`: a pedal whose line leaves it at the slice where a chord holding its pitch class
    /// begins ends in agreement with that chord.
    UpperPedalEndsAtChange = 1 << 47,
    /// With `UpperPedalEnds`: a pedal point above the bass is one above the bass only. A bass that merely sounded
    /// its pitch class in an earlier triad is no pedal of the chords that follow; a bass is a pedal only as the
    /// held bass of decision 9, which began as a member of the chord before.
    UpperPedalAboveBass = 1 << 63,
    /// Decision 10: a bass outside the chord, struck under other notes on a half-bar or downbeat while fewer than
    /// two members of the chord are held over it, is no neighbor tone, appoggiatura, escape tone or incomplete
    /// neighbor: the books give a nonchord tone in the bass only under upper voices that hold (Burstein and Straus
    /// 2016, p. 288), and a bass struck so begins a chord (Kostka, Payne and Almén 2023, pp. 198, 211).
    StruckBass = 1 << 60,
    /// With `StruckBass`: on any beat, not only a half-bar or downbeat.
    StruckBassBeat = 1 << 64,
    /// Decision 10: an anticipation, or a free anticipation, comes on a weaker beat or part of the beat than the
    /// note its line moves to, and not at the slice where the chord it lies outside begins (Kostka, Payne and Almén
    /// 2023, p. 208; Burstein and Straus 2016, p. 133; Aldwell, Schachter and Cadwallader 2019, p. 402).
    AnticipationTimed = 1 << 65,
    /// Decision 10: an anticipation awaits the next chord, as a free anticipation does: its line's next note must
    /// fall under a new chord, or the anticipation anticipated nothing (KPA p. 208).
    AnticipationAwaits = 1 << 66,
    /// Decision 10: a line that stops on a note outside the chord rules no chord out only where the note was held
    /// into the chord from before it began; a note struck under the chord whose line stops fits no kind.
    StopHeldOnly = 1 << 55,
    /// Decision 10: a chord gives way only once its suspensions, retardations, neighbor tones and appoggiaturas have
    /// resolved within it: the neighbor tone embellishes "a single tone, which is heard both before and after the
    /// neighbor" (Kostka, Payne and Almén 2023, p. 195), at a suspension the bass may move "to another chord tone at
    /// the same time as the suspension resolves" (p. 196), the chord going on, and an accented embellishment's
    /// harmony "might appear only when the embellishment resolves to the chord tone" (Burstein and Straus 2016,
    /// p. 285), an unaccented neighbor tone or appoggiatura resolving at the latest where the next chord begins
    /// (KPA p. 195; B&S p. 133). A chord whose note outside it owes such a resolution where the next chord begins
    /// cannot have given way there.
    ResolveInChord = 1 << 67,
    /// With `ResolveInChord`: a nonchord tone moves to another only in the figures the sources name, a passing tone
    /// going on as another (KPA p. 187), the neighbor group (p. 207) and an anticipation; an accented one resolves
    /// "to the chord tone" (B&S p. 285); and a run of passing tones reaches a member before the chord gives way.
    ResolveToMember = 1 << 68,
}

/// The alternatives switched on, one bit for each: the low 64 bits and the high 64 bits.
static ON: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Sets the alternatives switched on, one bit for each.
pub fn set(bits: u128) {
    ON[0].store(bits as u64, Ordering::Relaxed);
    ON[1].store((bits >> 64) as u64, Ordering::Relaxed);
}

/// The alternatives switched on, one bit for each.
pub fn bits() -> u128 {
    u128::from(ON[0].load(Ordering::Relaxed)) | u128::from(ON[1].load(Ordering::Relaxed)) << 64
}

/// Reports whether an alternative is switched on.
pub fn is_on(alternative: Alternative) -> bool {
    bits() & alternative as u128 != 0
}
