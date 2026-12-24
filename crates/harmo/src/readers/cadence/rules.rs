//! The judgments of the cadence detector, each with its sources.
//!
//! These rules read the key layer's hypotheses after the search and add nothing to any score.

use crate::engine::rule::Citation;
use crate::readers::ReaderRule;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018, TEMPERLEY_2001};

pub const CADENTIAL_DOMINANT: ReaderRule = ReaderRule {
    id: "cadence.cadential_dominant",
    summary: "An authentic or deceptive cadence needs a penultimate dominant: a major triad or dominant \
              seventh chord on the fifth degree of the key, in root position and not heard as an applied \
              chord. An inverted dominant gives a prolongation, not a cadence. The position is that of \
              the bass on which the dominant settles before the next chord, the last of its notes to sound \
              in the bass, leaving out the notes of the melody alone and a seventh that the bass passes \
              through after the root. Where the dominant, with its third, first sounds in inversion, a later \
              root may only embellish it, and where later bass notes lie only above a root struck before, \
              they may fill in a broken chord over it; there the bass that the chord is heard over decides. \
              The dominant of the old key's dominant (V/V) also counts, as the dominant of the major key in \
              which the music arrives, where its arrival could end a phrase as a half cadence of the old \
              key: a major triad in root position, with no seventh sounding as it arrives, on a strong \
              enough beat, which within what is heard neither gains a seventh nor goes on to the old tonic. \
              The one arrival is then heard in both ways.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 59–60 (a passing seventh in the bass leaves the dominant cadential)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 179–180 (where the dominant begins inverted, a later root embellishes it and makes no cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 121–122 (the reinterpreted half cadence: a perfect cadence in the dominant key, whose dominant is in root position, heard afterwards as a kind of half cadence in the old key)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (accompaniment notes that fill in the chord make no inversions); p. 134 (metric placement, duration and register show the structural bass)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the root-position dominant is the linchpin of the cadential progression; an inverted penultimate dominant projects no cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (genuine cadences must engage a root-position dominant)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 145 (the PAC is V–I or V7–I with both chords in root position)",
        },
    ],
};

pub const AUTHENTIC_ARRIVAL: ReaderRule = ReaderRule {
    id: "cadence.authentic_arrival",
    summary: "A cadential dominant that moves to the tonic triad of its key in root position makes an \
              authentic cadence, which arrives where the tonic first sounds and confirms that key.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (the cadential arrival is where the final harmony of the cadential progression first appears)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 60 (the final tonic of an authentic cadence is a consonant triad in root position)",
        },
        Citation { source: CAPLIN_2024, locator: "p. 23 (a cadential progression confirms a tonal center)" },
    ],
};

pub const SUSPENDED_ARRIVAL: ReaderRule = ReaderRule {
    id: "cadence.suspended_arrival",
    summary: "A cadential dominant that moves to the tonic in the bass under other tones, which resolve to \
              the root-position tonic triad within what the listener has heard ahead, makes an authentic \
              cadence. It arrives with the bass, where the final harmony first appears, and the \
              suspensions or appoggiaturas above it delay only the melody's closure.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (the cadential arrival is where the final harmony first appears; melodic closure often comes later, through suspension resolutions or Koch's overhang)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 59 (the six-four intervals above the bass are suspensions or appoggiaturas within a harmony)",
        },
    ],
};

pub const MELODIC_CLOSURE: ReaderRule = ReaderRule {
    id: "cadence.melodic_closure",
    summary: "An authentic cadence is perfect when the highest note sounding as the tonic arrives is the \
              tonic degree, and imperfect otherwise. The first pitch of the upper voice over the final \
              harmony decides when it belongs to the tonic triad. When it does not, as with an appoggiatura \
              or suspension in the melody, or when the upper voices arrive as suspensions over the tonic \
              bass, the pitch on which they resolve within what the listener has heard ahead decides. \
              Where the melody rests as the tonic arrives and enters within what the listener has heard \
              ahead, the notes above it accompany it, and the melody's pitches decide in the same way. \
              Where the final chord is broken upward from its bass alone, the top of the rise decides.",
    citations: &[
        Citation { source: CAPLIN_2024, locator: "p. 56 (the PAC is complete when the soprano reaches 1̂)" },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 92 (the actual melodic line closes on 1̂ in an inner part to make a PAC; the notes lying above this melodic closure are accompanimental voices)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (melodic closure frequently occurs somewhat after the final cadential harmony appears, usually as a result of suspension resolutions)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 390 (Bach, Prelude in C, WTC I, m. 11, whose chord is broken upward: a Prinner cadence, a kind of IAC)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 82 (the IAC fails to conclude on the tonic degree in the soprano)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31, n. 100 (Koch: the first pitch in the soprano when the final harmony arrives is decisive)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 145–146 (PAC with 1̂ in the melody; root-position IAC with 3̂ or 5̂)",
        },
    ],
};

pub const DECEPTIVE_ARRIVAL: ReaderRule = ReaderRule {
    id: "cadence.deceptive_arrival",
    summary: "A cadential dominant that moves to the triad on the sixth degree of its key, in root \
              position, in place of the tonic makes a deceptive cadence.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 60 (in a deceptive cadential progression the final tonic is replaced, most typically by the submediant)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 147 (a deceptive cadence is V–? where V–I is expected, usually a submediant triad)",
        },
    ],
};

pub const PROLONGED_TONIC: ReaderRule = ReaderRule {
    id: "cadence.prolonged_tonic",
    summary: "A cadential dominant that follows the root-position tonic triad of its key is a neighboring \
              chord within a prolonged tonic, not part of a cadence, so I–V–I with both tonics in root \
              position makes no cadence. A cadential progression usually opens with the tonic in first \
              inversion, or with a pre-dominant. Where a fermata ends within what is heard of the arrival, \
              the arrival is heard as the end of a unit, and I–V–I at the end of a unit is heard as a cadence.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 24 (I–V–I may be an incomplete cadential progression or a prolongation, with the root-position dominant as a neighboring harmony to the prolonged tonic)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the initial cadential tonic usually appears in first inversion; a root-position tonic is normally prolonged from the beginning of a thematic unit)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 24 (I–V–I at the end of a thematic unit, with a closing melody, is likely heard as cadential; at its beginning, as prolongational)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 191 (a fermata on an arrival enforces hearing it as a genuine end)",
        },
        Citation {
            source: SCHULTZ_ET_AL_2018,
            locator: "p. 69 (in the Bach chorales, a phrase ends where the voices reach a fermata)",
        },
    ],
};

pub const APPROACH_IN_KEY: ReaderRule = ReaderRule {
    id: "cadence.approach_in_key",
    summary: "A cadential progression lies in the key it confirms, so the chord heard before its dominant \
              (and before the dominant's cadential six-four) belongs to the dominant's key. A dominant \
              reached straight from a chord of another key is where the reading changes key, not the \
              penultimate chord of a cadence. Where the reading changes key only as the dominant's tonic \
              arrives, the chord before the dominant belongs to the new key if all its notes lie in its scale.",
    citations: &[Citation {
        source: CAPLIN_2024,
        locator: "pp. 22–23 (a cadential progression makes a tonality certain by its harmonic functions in that key; its dominant is often introduced by an initial tonic and a pre-dominant)",
    }],
};

pub const HALF_ARRIVAL: ReaderRule = ReaderRule {
    id: "cadence.half_arrival",
    summary: "A major triad on the fifth degree of the key, in root position and not heard as an applied \
              chord, makes a half cadence unless, within what the listener has heard ahead, it resolves to \
              the tonic or the submediant of the key in root position or gains a seventh. A dominant that \
              resolves is penultimate, not final, and one that gains a seventh is a dominant arrival rather \
              than a half cadence. Which of these the music makes depends on its grouping, which the \
              listener cannot yet hear: the dominant may end a phrase, with a new phrase beginning on the \
              tonic, and a seventh added after the dominant arrives does not undo a half cadence. So when \
              a root-position dominant triad, arriving as this rule asks, goes on to an authentic \
              cadence, with or without a seventh added on the way, the half cadence on that triad is held \
              as an alternative of the same reading, ranked below the authentic cadence. A tonic that \
              arrives on a weaker beat than the dominant, and not on a strong beat, cannot be the last \
              chord of a cadence, so it begins the next group and leaves the half cadence standing, unless \
              the dominant came straight from the root-position tonic, which it then only prolongs as a \
              neighbor. A half cadence arrives where the dominant first sounds, so a dominant that the \
              chord before it already sounds, in any position, makes none. A dominant heard only as a \
              single voice, one note at a time from its arrival for as far as the listener hears ahead, \
              makes none either: a lone voice states no harmony, and it cannot show itself to be a bass \
              rather than a melody, so a cadence cannot be told from a prolongation. A half cadence in \
              unison or octaves, where the voices double one line, remains possible.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 102 (the dominant of a half cadence is a root-position consonant triad, heard as the final event of a group; the penultimate dominant of an authentic cadence typically has a seventh)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 187 (a half-cadential dominant rendered unstable by an added seventh gives a dominant arrival)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23, n. 70 (the dominant of a half cadence may acquire a seventh after the cadential arrival without weakening the cadence); p. 191 (a passing seventh often follows the dominant triad of a half cadence)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 147 (the half cadence ends with a V chord)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 149 (the last chord of a cadence usually falls on a stronger beat than the chord before it)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 24 (in I–V–I the root-position dominant may be a neighboring harmony to the prolonged tonic)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (the cadential arrival is where the final harmony of the cadential progression first appears)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 114–115 (a cadence in a single voice needs that voice to be a bass, or a prolongation cannot be told from a cadence; the unison, or doubled monophony, can make a half cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 139 (a cadence on a lone pitch needs its harmonic and melodic content present or clearly implied)",
        },
    ],
};

pub const LONE_ARRIVAL: ReaderRule = ReaderRule {
    id: "cadence.lone_arrival",
    summary: "A tonic or submediant that follows a dominant triad and sounds only as a single voice, one note \
              at a time from its arrival for as far as the listener hears ahead, completes no authentic or \
              deceptive cadence. A lone voice cannot show itself to be a bass rather than a melody, so it \
              cannot show a cadential progression, and a lone line after the dominant more often begins the \
              next group, as a new phrase or a lead-in to one, than closes this one. The dominant triad may \
              then make a half cadence. After a dominant seventh, which asks to be resolved, a lone tonic \
              still completes the cadence.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 114–115 (a cadence in a single voice needs that voice to be a bass, or a prolongation cannot be told from a cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 139 (monophonic passages tend to express the local sense of initiation; a cadence on a lone pitch needs its harmonic and melodic content present or clearly implied)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 102 (the dominant of a half cadence is a root-position consonant triad, heard as the final event of a group; the penultimate dominant of an authentic cadence typically has a seventh)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 213 (the harmonies implied by an unaccompanied melody allow more than one interpretation)",
        },
    ],
};

pub const ARRIVAL_METER: ReaderRule = ReaderRule {
    id: "cadence.arrival_meter",
    summary: "The final chord of a cadence falls on a strong beat (a downbeat, or the middle of a bar in \
              duple meter) or on a stronger beat than the chord before it. The tonic or submediant of an \
              authentic or deceptive cadence may also fall on a beat as strong as its dominant's, as in a \
              cadence closing on a weak beat after a six-four on the downbeat, or on any beat when a \
              fermata ends within what the listener hears ahead of it, since the fermata takes it out of \
              the meter and marks it as an end. A half cadence whose dominant a cadential six-four delays \
              arrives with the six-four. The tonic or submediant of an authentic or deceptive cadence is \
              compared with the dominant itself, from where the six-four resolves, since it can follow only \
              from there.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 130 (a cadence may occur on a weak beat, as in the so-called feminine cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 134, n. 229 (the final tonic is expected only once the six-four has resolved to the dominant)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 67, Ex. 3.24 (Mozart, K. 331/i, m. 8, six-four on the downbeat, V7 and I on weaker beats, among the perfect authentic cadences)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 191 (a fermata pulls the arrival out of the ongoing stream of pulses and enforces hearing it as a genuine end)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 336 (the V of a perfect cadence usually begins on a weaker beat than the I, though it need not)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 149 (the last chord of a cadence usually falls on a stronger beat than the chord before it)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential I64 delays the V and falls on a stronger beat)",
        },
    ],
};

pub const RESTATED_BEGINNING: ReaderRule = ReaderRule {
    id: "cadence.restated_beginning",
    summary: "A tonic on which the beginning of a phrase returns, after a root-position dominant triad, \
              begins a phrase and does not end one: the triad ends the phrase before with a half cadence \
              and is not penultimate, and no authentic cadence arrives on the tonic. A beginning returns \
              where the music from the tonic's arrival restates, for as far as the listener has heard it \
              (at most two quarter notes), music that began 2, 4, 8 or 16 bars earlier at the same point \
              in the bar, or that opened the piece: the same pitches at the same times in most of the \
              notes of both, and at least three notes of three pitches. The earlier music must itself \
              have begun a phrase, at the start of the piece or within four quarter notes after a \
              cadence's arrival, and not within a quarter note of one, counting the cadences heard by \
              then; and the music before the tonic must not restate what came before it, as it does when \
              a whole passage is repeated with its cadence. A tonic under a fermata begins nothing. A \
              dominant seventh before the returning tonic still resolves into it, as where a cadence ends \
              one phrase and the next begins at once, so the authentic cadence stands. The restatement \
              is heard after the tonic, later than the dominant's own moment, so the half cadence is \
              heard by revision: the reading held at the moment has it only where the restatement has \
              sounded two quarter notes after the dominant, and the reading ranked first at the end once two quarter notes \
              of the restatement have sounded.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 29 (a half cadence closes the antecedent, and the opening of the consequent brings back the same basic pitches of the antecedent)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 119 (the main theme concluded with the half cadence, and the return of the basic idea marks the start of the transition; a final dominant triad is characteristic of a half cadence rather than an imperfect authentic cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 102 (a half cadence needs a root-position dominant and traditionally a triad; an authentic cadence's dominant can be a consonant triad, though not typically)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 155 (a parallel period's two phrases begin with similar or identical material)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 70 (PSPR 3, metrical parallelism: prefer to begin successive groups at parallel points in the metrical structure)",
        },
    ],
};

pub const STANDING_ON_DOMINANT: ReaderRule = ReaderRule {
    id: "cadence.standing_on_dominant",
    summary: "After a half cadence, while the music only prolongs its dominant, with the dominant in any \
              position or chords standing over it in the bass, the passage is a standing on the dominant, \
              which follows the cadence and closes nothing: a return of the dominant there is no new half \
              cadence, and the tonic or submediant that the dominant then goes to makes no authentic or \
              deceptive cadence, since the dominant that ended the half cadence cannot become the \
              penultimate chord of another. A chord that leaves the dominant ends the standing, so a \
              cadential progression that follows may close a cadence. The half cadence must have been \
              heard by the time the later chord arrives, and only the chords before that chord are read.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 38 (following a half cadence, a standing on the dominant prolongs dominant harmony and is postcadential, not cadential, in function)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 52 (a dominant that was the final harmony of a half cadence and prolonged in a standing on the dominant does not become the penultimate harmony of an authentic cadence when it resolves; a standing on the dominant normally progresses to a tonic that begins a new formal process)",
        },
    ],
};

pub const GOAL_OF_PASSAGE: ReaderRule = ReaderRule {
    id: "cadence.goal_of_passage",
    summary: "A cadence is the goal of a passage of some length, so none is heard in the first two bars \
              of a piece or within two bars of the last cadence heard. Dominant–tonic progressions that \
              follow a cadence at once prolong its tonic as codettas. But where an imperfect authentic or \
              deceptive cadence is followed within those bars by one that closes more fully (a perfect \
              authentic cadence, or an authentic cadence after a deceptive one), the passage reaches its \
              goal only with the later cadence, which replaces the earlier one.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 147 (not every V–I is a cadence: only when the I is the goal of a longer passage, usually at least a few measures)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 38 (after an authentic cadence, codettas prolong its tonic)",
        },
        Citation { source: CAPLIN_2024, locator: "p. 93 (an IAC is followed by a more conclusive PAC)" },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 36 (a close first denied by a deceptive cadence is then realized by a PAC)",
        },
    ],
};

pub const LATER_ENDING: ReaderRule = ReaderRule {
    id: "cadence.later_ending",
    summary: "A second or later ending of a repeat follows, in performance, the repeated music in place of \
              the first ending, which led back to the repeat. At a later ending the detector reads the chords \
              heard before the first ending as the chords before it, so that a chord the reading holds from \
              the first ending into the later one arrives anew where the later ending begins, as the first \
              ending's chord arrived after the same music. `cadence.goal_of_passage` then counts the bars and \
              the cadences before the later ending without the first ending.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 331 (repetition does not usually change the formal analysis: a form is the same whether both, one or no repeats are taken)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 408 (the first ending of a repeated exposition leads back to the key of the repeat)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (the cadential arrival is where the final harmony of the cadential progression first appears)",
        },
    ],
};

/// The conditions under which the notes bear out an authentic cadence that a history hears (`borne_out`).
pub const BASS_FIFTH_TO_FIRST: ReaderRule = ReaderRule {
    id: "cadence.bass_fifth_to_first",
    summary: "The notes bear out an authentic cadence only where the bass goes from the root of the dominant to the \
              tonic. The bass is the voice that sounds lowest under others. A note that only returns above lower notes \
              is no bass note, and neither is a root that a figure reaches between beats by leaping up from another note \
              of the dominant, whose bass is then the note on which the figure began. After its root the bass may touch the seventh beside it, or higher notes that fill in the \
              chord, but no other note. The cadence arrives with the tonic's bass, even where the rest of the chord \
              comes up to two quarter notes later. A note of the melody that sounds alone before the bass is not the bass.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the dominant must \"occur exclusively in root position prior to the moment of cadential arrival\"; one that \"first appears inverted\" makes no cadence)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (in a broken chord, the notes above the real bass are \"inner voices that are simply filling in the chords\")",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (the arrival is where the final harmony \"first appears\")",
        },
    ],
};

pub const MODE_HEARD: ReaderRule = ReaderRule {
    id: "cadence.mode_heard",
    summary: "The notes bear out an authentic cadence only in the mode they show: the last third of the key heard within \
              eight quarter notes before the arrival is its own, or its own is the first heard after it, and in major the \
              first heard after it is not the minor third. A minor piece may still end on a major chord.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 357 (the Picardy third: \"a major tonic triad\" ends compositions in minor)",
    }],
};

pub const MELODY_SETTLES: ReaderRule = ReaderRule {
    id: "cadence.melody_settles",
    summary: "The first note of the tonic triad that the melody reaches within two quarter notes of the arrival tells \
              whether the cadence is perfect, on the tonic, or imperfect, on the third. A bass note that sounds alone first \
              is not the melody. An ending on the fifth is not offered as a cadence.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 31 (melodic closure often comes \"somewhat after\" the final harmony, as suspensions resolve)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 93 (an imperfect cadence ends on the third; an ending on the fifth is \"a highly exceptional situation\")",
        },
    ],
};

pub const PHRASE_BEGUN: ReaderRule = ReaderRule {
    id: "cadence.phrase_begun",
    summary: "An imperfect cadence needs a phrase to close: at least four quarter notes have passed since the last fermata \
              or silence, and the tonic does not itself begin a group, after a gap or as earlier music returns.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 16 (without \"an initiating formal unit that precedes a potential cadence\" there is no true cadence)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 103 (where the tonic begins the next group, the dominant ended the one before)",
        },
    ],
};

/// The detector's rules, in the order it applies them, then the conditions on the cadences offered.
pub const CADENCE_RULES: &[ReaderRule] = &[
    LATER_ENDING,
    CADENTIAL_DOMINANT,
    PROLONGED_TONIC,
    APPROACH_IN_KEY,
    AUTHENTIC_ARRIVAL,
    SUSPENDED_ARRIVAL,
    MELODIC_CLOSURE,
    DECEPTIVE_ARRIVAL,
    HALF_ARRIVAL,
    ARRIVAL_METER,
    RESTATED_BEGINNING,
    LONE_ARRIVAL,
    STANDING_ON_DOMINANT,
    GOAL_OF_PASSAGE,
    BASS_FIFTH_TO_FIRST,
    MODE_HEARD,
    MELODY_SETTLES,
    PHRASE_BEGUN,
];
