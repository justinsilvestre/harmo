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
    /// Decision 10: a note whose leaving fits no kind rules no chord out.
    NoKindRulesNothing = 2,
    /// Decision 10: the test by figure's grounds that the design names none for rule a chord out as well: a
    /// note outside the chord that follows another within its segment, and a chord the notes leave without
    /// support.
    FigureGrounds = 4,
    /// Decision 11: the leading-tone triad stated over the dominant is another chord.
    DominantChange = 8,
    /// Decision 13: where the notes state no chord, a new chord enters only where the notes over the next two
    /// quarter notes fit it better than the chord before.
    ImpliedBefore = 16,
    /// Decision 14: a tonic six-four is cadential only on a stronger beat, or a stronger part of the beat, than
    /// the dominant it resolves to.
    SixFourMetre = 32,
    /// Decision 4: before any key is held, the first chord brings in the keys it is the tonic or dominant of,
    /// in place of the keys whose scale holds the notes.
    OpeningTonicDominant = 64,
    /// Decision 5: a chord is named in the key in play beside the key held, as a modulation, only where a sign
    /// of that key brings it in for the history, as for a key out of play.
    LocalNeedsSign = 128,
    /// Decision 7: a cadence that confirms the key in play leaves the key before held until the key in play's
    /// span ends.
    KeepKeyBefore = 256,
    /// Decision 8: the relative major of a minor key enters at the signs of any other key, its notes foreign to
    /// the key held not required: a tonic six-four resolving to its dominant, its dominant, or its tonic at the
    /// start of a phrase.
    RelativeAnySign = 512,
    /// Decision 15: a cadence in the key in play confirms it at its arrival.
    ConfirmAtArrival = 1024,
    /// Decision 15: the onset after a fermata begins a group only where the gap rule finds one.
    FermataNoGap = 2048,
    /// Decision 17: a local tonic brought in by an applied chord stays in play, as any key in play does, until the
    /// music goes on in the key held, in place of lapsing once the chord after the applied chord has passed.
    LocalUntilReturn = 4096,
    /// Decision 17: a key's tonic after its dominant brings the key into play wherever the dominant's root is the
    /// tonic of neither key in play, the dominant diatonic in the key held or not.
    DiatonicDominantSign = 8192,
    /// The chord that ends a local tonic's span, the music going on in the key held, may still be named in the
    /// local tonic, as a key in play before it.
    NameInKeyEnded = 16384,
    /// The dominant awaited keeps its quality and whether it is a major triad, as the chord before was heard.
    AwaitedWhole = 32768,
    /// Decision 18: the local tonic a tonic six-four brings in stays in play until the music goes on in the key held,
    /// a cadence in it, or a sign of a third key, as before decision 18.
    SixFourLasts = 65536,
    /// Decision 17: the dominant's key, brought in by an applied chord, lapses as any local tonic does, in place of
    /// staying in play while the last form of the key held's fourth degree heard is the raised one; and an applied
    /// chord to its own dominant brings that dominant's key in, not the dominant's key again.
    DominantKeyLapses = 131072,
    /// Decision 4, proposed revision ("The key of the first chord"): where the first chord is the tonic triad of the
    /// opening reading's key, that reading is held beside the other opening readings as a key held: no note outside
    /// its scale rules it out, and a sign that settles another opening reading leaves it held, the other key coming
    /// in beside it as a local tonic.
    FirstChordKey = 262144,
    /// Decision 5: a chord is not named anew in a key that comes into play while it sounds; it is named in that key
    /// only where it begins again.
    NoNameAnew = 524288,
    /// A chord named in a key is judged only where it opens, so that it may go on named in that key after the
    /// key has left play.
    KeyJudgedAtOpening = 1048576,
    /// A key in play names chords in either mode, whichever mode's third was heard last.
    ModeByTonic = 2097152,
    /// Decision 10: where the notes state no chord, a note outside the chord that enters from a rest of every
    /// voice, or stops at one, is a line that starts or stops, as one is while other voices sound on.
    LineRests = 4194304,
    /// Decision 6: a history that named a chord in a key out of play, as a common chord before the sign of that
    /// key, may begin its next chord in another key with that key still out of play, and its past is offered
    /// whether or not its history heard that key in play by the report point.
    PivotUnborne = 8388608,
    /// The major tonic triad of a minor key in play settles that key's mode as major, and its third, heard there,
    /// lets the major mode take over, rather than being the Picardy third, mixture in the minor key.
    PicardyMajor = 16777216,
    /// Decision 10: a note entering after silence and left by leap is the first tone of a neighbor group about a
    /// chord tone sounding in another voice as it enters; off, only about the line's last note before the silence.
    GroupAfterRest = 33554432,
    /// Decision 29: an augmented sixth chord whose sign is heard opens in its own key, in either mode, whatever key
    /// is held.
    AugmentedSixthOpens = 67108864,
    /// Decision 9, where the bass's line rests just before the bass struck under another chord: no note
    /// approaches the bass, so it is no passing or neighbor tone. Off, the bass before is the lowest note of the
    /// slice before, whatever line sounds it.
    BassAfterRest = 536870912,
    /// Decision 9, the reading the design leaves open beside `BassAfterRest`: a bass struck again after a rest at
    /// the pitch its line rested on is held, as a pedal point may contain rests.
    BassPedalRest = 1073741824,
    /// Proposed rule: the bass leaving the root of a major triad or dominant seventh chord for the note a fifth
    /// below it, the tonic of a cadence, rules the chord out there (Kostka, Payne and Almén 2023, pp. 198, 211).
    TonicBass = 134217728,
    /// With `TonicBass`: the dominant is ruled out over the tonic bass where it begins there as well as where it is
    /// held, and a leading-tone chord of the same tonic with it (KPA p. 198).
    TonicBassEntry = 268435456,
    /// The point of modulation: a chord that a major key held reads only as borrowed by way of its lowered seventh
    /// degree (♭VII, ♭III, v), and that is diatonic in a closely related key, functions more naturally in that key.
    LoweredSeventhPoints = 2147483648,
    /// The notes of a chord foreign to the key held count toward a sign only while the chord sounds: up to the
    /// first new harmony whose bass lies outside the chord, within the look-ahead (KPA pp. 256, 304).
    SignWithinChord = 1 << 52,
    /// With `SignWithinChord`: they count from where the chord's notes began as well, back to the new harmony
    /// that began them, within the look-ahead before the slice.
    SignFromChordStart = 1 << 53,
    /// A chord's note foreign to the key held counts toward a sign only where it sounds otherwise than as a chromatic
    /// passing or neighbor tone with no other member of the chord sounding beside it (KPA pp. 187, 255–256).
    SignChromaticTone = 1 << 54,
    /// Decision 4: at the opening, a note outside a key's scale, heard after that key's tonic triad has sounded
    /// with its root in the bass, is a chromatic tone in the key and rules it out only where its line goes on for
    /// three notes without reaching the note of the scale a half step from it, or where it sounds in a whole triad
    /// that is no chromatic chord of the key.
    OpeningChromaticTone = 1 << 48,
    /// Decision 4, with `OpeningChromaticTone`: a key's tonic after its dominant, where the dominant's leading tone
    /// lies outside the scale of the opening reading whose tonic triad sounded first and that reading holds the key's
    /// tonic triad as a diatonic chord, is a tonicization in that reading and settles no opening reading.
    OpeningTonicization = 1 << 49,
    /// Decision 4: a cadence in a local tonic at the opening settles nothing where its dominant is a major triad
    /// whose own key's scale holds the notes so far, as a cadence in the opening reading's own key does not.
    OpeningLocalAmbiguous = 1 << 50,
    /// With `BassAfterRest`: where the bass's line rests just before the bass, the bass before is the bass as heard,
    /// the lowest note of the slice before where it stops as the bass is struck and sounds in another line of the
    /// bass's part, as another voice of the same keyboard part.
    BassHeardSamePart = 4294967296,
    /// With `BassAfterRest`, as `BassHeardSamePart` with the lowest note before in a line of any part.
    BassHeardAnyPart = 8589934592,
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
    /// The tonic is proposed where the bass leaves a dominant's root for the note a fifth below it, under the
    /// dominant's notes held over as suspensions (Kostka, Payne and Almén 2023, pp. 198, 211).
    TonicArrivalProposed = 1 << 37,
    /// On a beat, the chord the voices move to is proposed only from the notes the sources name as resolving there:
    /// a suspension, held or struck again at its own pitch from the slice before (KPA pp. 195-196), or an
    /// appoggiatura, leapt to (KPA p. 205), not a passing or neighbor note reached by step.
    ResolutionApproached = 1 << 71,
    /// On a beat whose notes state a whole major or minor triad over its root, and nothing else, no note resolves into
    /// the next chord (B&S p. 290); alone or with `ResolutionApproached`.
    ResolutionOverTriad = 1 << 72,
    /// With `BassPedalRest`: a bass struck again after a rest at the pitch its line rested on is held only under a
    /// chord it sounded under before the rest, since a pedal point starts out as a chord tone (KPA pp. 198, 210).
    /// Under a chord begun while it rested, the bass enters after a rest, as `BassAfterRest` reads it.
    PedalRestSounded = 1 << 56,
    /// With `PedalRestSounded`: the bass struck again is held only under a chord whose root it is, the pedal's own
    /// chord (Aldwell, Schachter and Cadwallader 2019, p. 407; Caplin 1998, p. 25).
    PedalRestRoot = 1 << 59,
    /// Decision 9: a held bass that is the root of the chord the notes state over it is no pedal of the chord held,
    /// which leaves play as over a bass that moved: a pedal "contains the root of the prolonged harmony" (Caplin
    /// 1998, p. 25). It holds where another chord is first stated over the held bass and while that change is in
    /// play.
    PedalRoot = 1 << 57,
    /// With `PedalRoot`: it holds as well while a change in play from the chord's first slice goes on over the bass
    /// it began over, which then is the root of the chord stated, not of the chord held.
    PedalRootFromStart = 1 << 58,
    /// Decision 38: a whole triad of the held seventh chord's members that lacks its root, sounding while the
    /// root is silent, states another chord, as a triad with a note outside the chord does: neither root nor
    /// seventh "can be omitted without losing the flavor of the seventh chord" (Kostka, Payne and Almén 2023,
    /// p. 224). The leading-tone triad on a chord's third stays no change (decision 11).
    ChangeRootless = 1 << 42,
    /// Decision 38: the note outside the chord held may have been struck earlier in the chord and still sound,
    /// where a note of the triad is struck at the slice that makes it whole (Burstein and Straus 2016, p. 125).
    ChangeStruckEarlier = 1 << 43,
    /// With `ChangeStruckEarlier`: not where the root of the chord held sounds beside the triad, outside it. The
    /// notes struck at the slice are then the chord's own over its root still heard, as G3–C4 struck under B♭4–D5
    /// held from C–E–B♭–D over C: a chord-span is "any continuous span of music with a single root" (Temperley 2001,
    /// p. 149) (`listener_change_struck_earlier` 2).
    ChangeStruckApart = 1 << 70,
    /// With `ChangeRootless`: where no note of the held chord's root sounds, a seventh above the root counts as a
    /// note outside the chord in the test of a change, whatever the chord's quality (KPA pp. 219, 224).
    ChangeSeventhRootless = 1 << 44,
    /// Decision 38: a seventh above the root of the chord held counts as no note outside it in the test of a
    /// change only where, with the chord's triad, it makes one of "the five most common seventh-chord qualities"
    /// (Kostka, Payne and Almén 2023, p. 218): a major seventh over a minor, diminished or augmented triad, or a
    /// second seventh over a seventh chord, is a note outside the chord like any other.
    ChangeSeventhQuality = 1 << 45,
    /// Decision 20, with `ChangeRootless`: a whole triad of the held seventh chord's members that lacks its root,
    /// sounding while the root is silent, states another chord, and so lets a new chord enter as a note outside
    /// the chord held does: a history that the test of a change ends there may go on to the chord the triad states.
    RootlessEntry = 1 << 69,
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
    /// Decision 9: the held bass is a pedal of the chord over it only once it ends as a chord tone, "when the
    /// harmony is once more in agreement with it" (Kostka, Payne and Almén 2023, p. 210): its kind is not yet
    /// shown until its line leaves its pitch class, and where the line leaves it under the chord that lacks it,
    /// it is judged as any other note. Left at the slice where a chord holding its pitch class begins, it ends in
    /// agreement with that chord.
    BassPedalEnds = 1 << 62,
    /// Decision 10: a seventh chord's ninth is heard as a member only above the bass, and only where its line
    /// leaves it down by step or by leap to another member (Kostka, Payne and Almén 2023, pp. 426–427);
    /// otherwise it is judged as any other note outside the chord.
    NinthLeft = 1 << 61,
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
