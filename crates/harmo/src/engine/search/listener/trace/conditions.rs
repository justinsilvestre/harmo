//! The conditions a trace names, each with the name of its rule, its basis in docs/design/listener-state.md (a
//! numbered decision or principle) and the source and page the design gives for it. A numbered rule has one name,
//! given by its number (`rule_name`), wherever it is cited. Where a test in the code has no decision or no page
//! in the design, the table says so (`Basis::None`, `source: None`) rather than lend it one.

use super::record::{Fate, Settle};
use crate::engine::search::audit::Outcome;
use crate::engine::search::listener::chord::NoEntry;
use crate::offers::evidence::notes::{BassHeard, Lacking};
use crate::offers::offer::common_chord::Pivot;
use crate::offers::offer::pool::reasons::{LeftOut, Offered};
use crate::offers::offered::reasons::{LetIn, NotOffered, Question};
use crate::rules::chord::condition::Ruled;
use crate::rules::chord::condition::stated::Missing;
use crate::rules::chord::condition::stray::Why;
use crate::rules::key::given_up::Left;
use crate::rules::key::in_play::Sign;
use crate::rules::key::sign::SignTest;

/// Where the design makes a test a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// A numbered decision of the design.
    Decision(u8),
    /// One of the design's five principles.
    Principle(u8),
    /// The design gives the test no decision or principle.
    None,
}

/// A condition as the trace names it.
#[derive(Clone, Copy, Debug)]
pub struct Condition {
    /// The rule's name in plain words: "the opening-key rule".
    pub name: &'static str,
    /// What the condition says, as a plain clause.
    pub says: &'static str,
    pub basis: Basis,
    /// The source and page the design cites for it, if any.
    pub source: Option<&'static str>,
    /// Where the code makes the test, for a developer.
    pub code: &'static str,
}

const fn condition(
    says: &'static str,
    basis: Basis,
    source: Option<&'static str>,
    code: &'static str,
) -> Condition {
    Condition { name: rule_name(basis), says, basis, source, code }
}

/// A condition the design gives no decision or principle, under its own name.
const fn unnumbered(
    name: &'static str,
    says: &'static str,
    source: Option<&'static str>,
    code: &'static str,
) -> Condition {
    Condition { name, says, basis: Basis::None, source, code }
}

/// The name of a numbered rule of the design, the same wherever it is cited.
pub const fn rule_name(basis: Basis) -> &'static str {
    match basis {
        Basis::Principle(1) => {
            "the rule that a new chord or key begins only where something in the notes shows it"
        }
        Basis::Principle(5) => {
            "the rule that interpretations that agree on everything from here on are combined into one"
        }
        Basis::Decision(1) => "the rule that an open question is one reading",
        Basis::Decision(2) => "the rule that interpretations agreeing from here on are combined",
        Basis::Decision(3) => "the rule that the current key stays until a sign points elsewhere",
        Basis::Decision(4) => {
            "the rule that at the start, every key whose scale holds the notes so far is possible"
        }
        Basis::Decision(5) => "the local-key rule",
        Basis::Decision(6) => "the pivot-chord rule",
        Basis::Decision(7) => "the rule that a cadence confirms a new key",
        Basis::Decision(8) => "the rule that a relative major enters only on its own dominant and tonic",
        Basis::Decision(9) => "the passing-chord rule",
        Basis::Decision(10) => "the nonchord-tone rule",
        Basis::Decision(13) => "the rule of a single line's harmony",
        Basis::Decision(17) => "the rule that an applied chord's key lasts only through the chord after it",
        Basis::Decision(18) => "the rule that a sign of a third key takes a local key's place",
        Basis::Decision(20) => "the rule that a chord still sounding does not begin again",
        Basis::Decision(22) => "the rule that a chord is named only in a key in force",
        Basis::Decision(23) => "the mixture rule",
        Basis::Decision(24) => {
            "the rule that a chord's bass and the notes that identify it must have sounded"
        }
        Basis::Decision(28) => "the altered-member rule",
        Basis::Decision(29) => "the augmented-sixth rule",
        Basis::Decision(30) => "the seventh-chord rule",
        Basis::Decision(31) => {
            "the rule that readings are offered from every interpretation that continues to the point of judgement"
        }
        Basis::Decision(49) => {
            "the rule that a chord may lack a member where no other accounts for the notes sounding"
        }
        Basis::Decision(50) => "the rule that three or more notes outside a chord are a harmony",
        Basis::Decision(51) => {
            "the rule that at the start, the possible keys are those whose scale holds the notes so far, and the key whose \
             tonic opened the music"
        }
        Basis::Decision(52) => "the rule that a broken chord keeps the bass that led it",
        Basis::Decision(53) => "the rule that a note of a broken chord makes no inversion",
        Basis::Decision(54) => "the rule that a leading chord is heard above a tonic pedal",
        Basis::Decision(58) => "the rule that notes no chord accounts for end no interpretation",
        Basis::Decision(57) => {
            "the rule that a reading may cost no more than a change of key above the cheapest"
        }
        Basis::Decision(56) => {
            "the rule that a key is given up once the music goes on in the key of a cadence"
        }
        Basis::Decision(59) => "the rule that a key left behind is no longer heard",
        Basis::Decision(60) => "the rule that notes left by step belong to no broken chord",
        Basis::Decision(61) => {
            "the rule that a dominant and its goal do not displace the key whose tonic opened the music"
        }
        Basis::Decision(62) => {
            "the rule that the key of a first dominant and its goal is given up once the key whose tonic opened the \
             music returns"
        }
        Basis::Decision(_) | Basis::Principle(_) => "a rule of the design",
        Basis::None => "no numbered rule",
    }
}

/// The name of the rule that a key is entered only where the music can enter it.
const KEY_ENTRY_NAME: &str = "the key-entry rule";
/// The name of the sign of the key's tonic six-four.
const TONIC_SIX_FOUR: &str = "the rule that a cadential six-four points to its key";
/// The name of the sign of the key's tonic after its dominant.
const TONIC_AFTER_DOMINANT: &str = "the rule that a key's tonic after its dominant points to that key";

/// The condition behind a fate.
pub fn of_fate(fate: Fate) -> Condition {
    use Basis::{Decision, Principle};
    match fate {
        Fate::Held => condition(
            "it is kept as one interpretation",
            Principle(5),
            Some("Temperley 2001, p. 189"),
            "listener::merge",
        ),
        Fate::Answer => condition(
            "it differs from another interpretation only in its answer to an open question, and is carried beside it",
            Decision(1),
            None,
            "listener::answers",
        ),
        Fate::Merged => condition(
            "it hears the same from here on as another interpretation, and the two are combined, its reading of \
             earlier moments kept as well",
            Decision(2),
            Some("Temperley 2001, p. 189"),
            "listener::merge",
        ),
        Fate::Ruled(ruled) => of_ruled(ruled),
        Fate::NoEntry(NoEntry::NothingPointsAway) => condition(
            "no note sounding points away from the chord before, so no new chord enters",
            Decision(20),
            Some("KPA p. 122"),
            "listener::chord::enters",
        ),
        Fate::NoEntry(NoEntry::LineStays) => condition(
            "where the notes state no chord, a new chord enters only where a note struck lies outside the chord before",
            Decision(13),
            Some("KPA p. 213"),
            "listener::chord::enters",
        ),
        Fate::NoEntry(NoEntry::LacksLine) => condition(
            "where the notes state no chord, a new chord enters only as one that holds the whole line",
            Decision(13),
            Some("KPA p. 213"),
            "listener::chord::enters",
        ),
        Fate::OpeningScale => condition(
            "while no sign has settled the key, a key is possible only while its scale holds every note so far, unless the \
             music opened on its tonic",
            Decision(51),
            Some("Temperley 2001, pp. 169, 181; Caplin p. 7"),
            "listener::opening",
        ),
        Fate::OpeningSettled => condition(
            "a sign settled the key on another of the possible keys, so the others are no longer possible",
            Decision(4),
            Some("Caplin p. 62"),
            "listener::opening",
        ),
        Fate::OpeningKeyLacks => condition(
            "while no sign has settled the key, a chord is named only in a key whose scale holds every note so far",
            Decision(4),
            Some("Temperley 2001, p. 169"),
            "listener::keys",
        ),
        Fate::KeyOutOfPlay => condition(
            "a chord is named only in a key in force, the current key or a local key, at every slice it sounds",
            Decision(22),
            Some("Temperley 2001, p. 217"),
            "listener::keys",
        ),
        Fate::PivotUnborne => condition(
            "a chord named in a key before that key's sign must be followed by the sign before a chord in \
             another key begins",
            Decision(6),
            Some("KPA p. 304"),
            "listener::keys::leaves_pivot_unborne",
        ),
    }
}

fn of_ruled(ruled: Ruled) -> Condition {
    use Basis::Decision;
    let code = "rules::chord::condition";
    match ruled {
        Ruled::Unstated(Missing::Root) => condition(
            "a seventh chord is not heard until its root has sounded while the chord itself is stated",
            Decision(30),
            Some("KPA p. 224"),
            code,
        ),
        Ruled::Unstated(Missing::Seventh) => condition(
            "a seventh chord is not heard until its seventh has sounded while the chord itself is stated",
            Decision(30),
            Some("KPA p. 224"),
            code,
        ),
        Ruled::Unstated(Missing::Fifth) => condition(
            "an augmented triad is not heard until its raised fifth has sounded while the chord itself is stated",
            Decision(30),
            Some("KPA pp. 82, 121"),
            code,
        ),
        Ruled::Unstated(Missing::Altered) => condition(
            "a member's letter sounds altered where the member itself does not sound, and takes its place",
            Decision(28),
            None,
            code,
        ),
        Ruled::NoKind => condition(
            "a note outside the chord is left in a way that fits no kind of nonchord tone, so it must be a chord \
             tone",
            Decision(10),
            Some("Condit-Schultz et al. 2018, p. 68"),
            code,
        ),
        Ruled::UnansweredAnticipation => condition(
            "a note taken as an anticipation moves on while the chord continues, so it anticipated nothing",
            Decision(10),
            Some("KPA pp. 186, 209"),
            code,
        ),
        Ruled::ChangeByLeap => condition(
            "the notes state another chord while this one continues, over a bass that comes or leaves by leap, so it is no passing or neighbor chord",
            Decision(9),
            Some("B&S p. 330"),
            code,
        ),
        Ruled::ChangeAfterRest => condition(
            "the notes state another chord while this one continues, over a bass that enters after a rest, so that no note leads to it, and it is no passing or neighbor chord",
            Decision(9),
            Some("B&S p. 129; KPA p. 211"),
            code,
        ),
        Ruled::ChangeNotReturned => condition(
            "the bass moves on from under another chord the notes state before this chord returns",
            Decision(9),
            Some("KPA pp. 137, 140"),
            code,
        ),
    }
}

/// The condition behind the test that kept a new reading from opening after a held interpretation.
pub fn of_outcome(outcome: Option<Outcome>) -> Condition {
    match outcome {
        None => {
            unnumbered("no test", "no test kept it from opening there", None, "parents::opens::opens_after")
        }
        Some(Outcome::NotAdmitted) => unnumbered(
            KEY_ENTRY_NAME,
            "the music does not enter the reading's key at this chord from the current key",
            Some("KPA pp. 302–304"),
            "key.entry",
        ),
        Some(Outcome::NoSign) => Condition {
            name: "the rule that a key changes only where a sign in the notes points to it",
            ..condition(
                "no sign in the notes brings in the reading's key from the current keys",
                Basis::Principle(1),
                Some("Temperley 2007, p. 83"),
                "parents::opens::key_let_in",
            )
        },
        Some(Outcome::Unresolved) => condition(
            "a note outside the chord heard before it owes a resolution within that chord, as a neighbor tone, \
             suspension, retardation or appoggiatura does, so that chord does not give way before it resolves",
            Basis::Decision(10),
            Some("KPA pp. 195–196; B&S pp. 129, 285"),
            "unresolved::owed",
        ),
        Some(Outcome::PedalLeft) => unnumbered(
            "the rule that a pedal point ends in agreement with a chord",
            "a pedal point under the chord heard before it moves on here, and the reading's chord does not agree with \
             it, though a pedal point ends as a chord tone",
            Some("KPA p. 210; ASC p. 407"),
            "unresolved::pedal_left",
        ),
        Some(Outcome::OutsideOpeningScale) => condition(
            "a first chord is heard only in a key whose scale holds every note sounding with it",
            Basis::Decision(4),
            Some("Temperley 2001, p. 169"),
            "parents::opens::key_let_in",
        ),
        Some(Outcome::Restated) => condition(
            "the chord already heard continues, and the reading would begin it again",
            Basis::Decision(20),
            Some("Temperley 2001, p. 149"),
            "exits::begins_again",
        ),
        Some(_) => unnumbered(
            "a test of the search",
            "a test of the score-based search kept it out",
            None,
            "audit::Outcome",
        ),
    }
}

/// The condition behind a sign that brings a key into play.
pub fn of_sign(sign: Sign) -> Condition {
    use Basis::Decision;
    let code = "rules::key::in_play";
    match sign {
        Sign::Applied => unnumbered(
            "the rule that an applied chord brings in the key it would lead to",
            "is an applied chord, its notes foreign to the current key, which brings in the key of the chord it \
             tonicizes",
            Some("KPA p. 256"),
            code,
        ),
        Sign::TonicSixFour => unnumbered(
            TONIC_SIX_FOUR,
            "is the key's tonic six-four going to its dominant, which brings in that key",
            Some("KPA pp. 299, 304"),
            code,
        ),
        Sign::TonicAfterDominant => unnumbered(
            TONIC_AFTER_DOMINANT,
            "is the key's tonic after its dominant, which brings in that key",
            Some("KPA pp. 298, 305"),
            code,
        ),
        Sign::Direct => unnumbered(
            "the direct-modulation sign",
            "is the key's tonic, with notes foreign to the current key, at the start of a phrase: a direct modulation",
            Some("KPA pp. 322–323"),
            code,
        ),
        Sign::Subtonic => unnumbered(
            "the subtonic sign",
            "uses the minor key's raised sixth as the leading tone of the key on its lowered seventh, which brings in \
             that key",
            Some("KPA pp. 55, 300"),
            code,
        ),
        Sign::AugmentedSixth => condition(
            "is an augmented sixth chord leading to the key's dominant, which brings in that key",
            Decision(29),
            Some("KPA pp. 382–383"),
            code,
        ),
        Sign::Return => condition(
            "belongs to a key given up before and not to the current key, which brings the earlier key back",
            Decision(56),
            Some("Caplin p. 121"),
            "memory::key::play::brought_back",
        ),
    }
}

/// The condition behind a test of a sign of a new key (`rules::key::sign::sign_found`), where `relative` says that the
/// new key is the relative major of the minor key held.
pub fn of_sign_test(test: SignTest, relative: bool) -> Condition {
    use Basis::Decision;
    let code = "rules::key::sign";
    let relative_major = condition(
        "a minor key's relative major is brought in only by its own dominant and tonic, or a cadence in it, since no accidental marks it",
        Decision(8),
        Some("B&S p. 380"),
        code,
    );
    match test {
        SignTest::Opening => unnumbered(
            "the opening-chord sign",
            "before any key is established, a chord brings in the keys of which it is the tonic or the dominant",
            Some("KPA p. 180"),
            code,
        ),
        SignTest::ForeignSounds => unnumbered(
            "the rule that a sign's foreign notes must sound",
            "a sign of a new key needs the chord's notes foreign to the current key to sound, heard and not only named",
            Some("KPA p. 304; B&S p. 380"),
            code,
        ),
        SignTest::PointOfModulation => unnumbered(
            "the rule that a chord already in the key marks no change of key",
            "a chord that functions more naturally in the new key than in the current key marks the point of modulation",
            Some("KPA p. 304"),
            code,
        ),
        SignTest::TonicSixFour => unnumbered(
            TONIC_SIX_FOUR,
            "the new key's tonic six-four, continuing over its bass to the dominant, brings in the key",
            Some("KPA pp. 299, 304"),
            code,
        ),
        SignTest::TonicAfterDominant | SignTest::CommonChordBeforeAccidental if relative => relative_major,
        SignTest::TonicAfterDominant => unnumbered(
            TONIC_AFTER_DOMINANT,
            "the new key's tonic after a dominant of it brings in the key",
            Some("KPA pp. 298, 305"),
            code,
        ),
        SignTest::AugmentedSixth => condition(
            "an augmented sixth chord brings in the key whose dominant it leads to",
            Basis::Decision(29),
            Some("KPA pp. 382–383"),
            code,
        ),
        SignTest::CommonChordBeforeAccidental => unnumbered(
            "the rule that a chord shared by both keys brings in the new key only with a note foreign to the current key",
            "a chord common to both keys brings in the new key where a note of the new key's scale foreign to the old sounds at it or within a half note after it",
            Some("KPA p. 304"),
            code,
        ),
    }
}

/// A chord is heard in a key not held only where the music can enter that key at it.
pub const KEY_ENTRY: Condition = unnumbered(
    KEY_ENTRY_NAME,
    "a chord is heard in a key other than the current one only where its notes all lie in that key's scale or it is a chord of the current key too, a common chord",
    Some("KPA pp. 302, 304"),
    "key.entry",
);

/// The condition behind a sign that settles the opening reading.
pub fn of_settle(way: Option<Settle>) -> Condition {
    if way == Some(Settle::OpeningTonic) {
        return OPENING_TONIC;
    }
    let (name, says) = match way {
        Some(Settle::TonicAfterDominant) => (
            "the rule that the tonic after its dominant confirms a key possible from the start",
            "the key's tonic triad after its dominant, stated in the notes",
        ),
        Some(Settle::CadenceInLocal | Settle::Cadence) => {
            ("the rule that a cadence confirms a key possible from the start", "a cadence in the key")
        }
        None | Some(Settle::OpeningTonic) => {
            ("the rule that a sign confirms a key possible from the start", "a sign of the key")
        }
    };
    Condition { name, ..condition(says, Basis::Decision(4), Some("Caplin p. 62"), "memory::key::play") }
}

/// The key whose tonic opened the music stays beside the key of the first sign.
pub const OPENING_TONIC: Condition = condition(
    "a dominant and its goal, both chords of the key whose tonic opened the music",
    Basis::Decision(61),
    Some("ASC pp. 119, 246"),
    "listener::opening",
);

/// Before any sign, the key is one of those whose scale holds the notes heard so far.
pub const OPENING_READING: Condition = condition(
    "until a sign settles the key, the possible keys are those whose scale holds every note so far, or whose tonic opened \
     the music",
    Basis::Decision(51),
    Some("Temperley 2001, pp. 169, 181; Caplin p. 7"),
    "listener::opening",
);

/// The start told of a chord is placed on a strong beat.
pub const START_TOLD: Condition = condition(
    "a note that the chord before shares, on a strong beat, goes with the chord that follows",
    Basis::None,
    Some("Temperley 2001, pp. 150–151"),
    "offers::told::chord_start",
);

/// The key held stays held with no further sign.
pub const KEY_HELD: Condition = condition(
    "the current key stays current until a sign points to another",
    Basis::Decision(3),
    Some("Temperley 2001, p. 188"),
    "memory::key::play",
);

/// A local key lapses after its applied chord and the chord after it, or gives way to another key's sign.
pub const LOCAL_LAPSED: Condition = condition(
    "a local key an applied chord brings in lasts through that chord and the chord after it, and lapses as the next \
     chord begins, unless a cadence in it is open or a further sign brings it in again; a sign of a third key \
     replaces it",
    Basis::Decision(17),
    Some("KPA p. 256; Caplin p. 121"),
    "memory::key::play::past_applied",
);

/// A sign of a third key takes a local key out of play and brings its own key in in its place.
pub const LOCAL_REPLACED: Condition = condition(
    "an interpretation holds one local key beside the key held, and a sign of a third key takes the local key out \
     and brings its own key in in its place",
    Basis::Decision(18),
    Some("KPA pp. 298–299"),
    "memory::key::play",
);

/// A local key ends where the music goes on in the key held.
pub const LOCAL_ENDED: Condition = unnumbered(
    "the rule that a local key ends where the music goes on in the key held",
    "a local key leaves play where the music goes on in the key held: a chord the key held has and the local key \
     lacks, notes foreign to the local key, the key held's tonic after its dominant, or a cadence in the key held",
    None,
    "rules::key::in_play::goes_on_in",
);

/// A history whose chord the notes rule out hears a new chord begin, in the keys it holds.
pub const REHEARD: Condition = unnumbered(
    "the rule that a chord heard wrong gives way where the notes rule it out",
    "where the notes rule out the chord an interpretation holds, that chord was heard wrong, but not its key, which \
     the listener keeps (\"key has inertia\", Temperley 2001, p. 188): a new chord begins there in the keys it holds, \
     whatever kept the chord from giving way while it could go on",
    Some("Temperley 2001, p. 188"),
    "listener::rehear",
);

/// Where the notes fit no chord, each interpretation goes on with the chord it holds.
pub const UNFITTED: Condition = condition(
    "the notes fit no chord that any interpretation holds or could begin here, so each goes on with the chord it held, \
     and the notes outside it are taken as ornaments",
    Basis::Decision(58),
    Some("Temperley 2001, pp. 153, 188"),
    "search::evidence::go_on",
);

/// A chord that sounds as a key comes into play is named in that key from where it began.
pub const NAMED_ANEW: Condition = condition(
    "a chord sounding as a key is brought in is named in that key as well, from where it began",
    Basis::Decision(5),
    Some("KPA p. 298"),
    "listener::answers::name_in_keys_brought_in",
);

/// A cadence confirms a key in play once a new group begins after it.
pub const CONFIRMED: Condition = condition(
    "a cadence in it, followed by a new group, confirmed it, and the key before was dropped",
    Basis::Decision(7),
    Some("Caplin p. 588"),
    "memory::key::play",
);

/// After a cadence, a chord that only the key of the cadence has gives the key before it up.
pub const GIVEN_UP: Condition = condition(
    "after a cadence in another key, the notes stated a chord that the other key has and this one lacks",
    Basis::Decision(56),
    Some("KPA p. 299"),
    "rules::key::given_up",
);

/// At the opening, a chord that only the key whose tonic opened the music has gives up the key of the first sign.
pub const GIVEN_UP_AT_OPENING: Condition = condition(
    "the notes stated a dominant of the key whose tonic opened the music, a chord that this key lacks",
    Basis::Decision(62),
    Some("ASC p. 252"),
    "rules::key::given_up",
);

/// The condition by which a key was given up.
pub fn of_given_up(why: Left) -> Condition {
    match why {
        Left::Cadence => GIVEN_UP,
        Left::OpeningTonic => GIVEN_UP_AT_OPENING,
    }
}

/// A chord enters only where notes it holds sound.
pub const CHORD_PROPOSED: Condition = Condition {
    name: "the rule that a chord is suggested where two of its notes sound together",
    ..condition(
        "a chord is suggested where at least two of its notes sound together, or its only note sounds alone",
        Basis::Principle(1),
        Some("KPA pp. 38–44"),
        "chord.propose_templates",
    )
};

/// A chord suggested on a beat by the notes its suspensions or appoggiaturas resolve into.
pub const CHORD_RESOLVED: Condition = Condition {
    name: "the rule that on a beat, the chord its suspensions or appoggiaturas resolve into is suggested",
    ..condition(
        "on a beat, the chord that the bass makes with the notes the upper voices move to by step is suggested",
        Basis::Principle(1),
        Some("KPA p. 195"),
        "chord.propose_resolution",
    )
};

/// A chord suggested by the one note sounding, which belongs to it.
pub const CHORD_ALONE: Condition =
    Condition { name: "the rule that a single note stands for a chord it belongs to", ..CHORD_PROPOSED };

/// The condition by which the proposing rules named suggested a chord: the resolution's where only it did.
pub fn of_proposers(by: &[&str]) -> Condition {
    match by {
        ["chord.propose_resolution"] => CHORD_RESOLVED,
        _ => CHORD_PROPOSED,
    }
}

/// The vocabulary names a chord in a key.
pub const VOCABULARY: Condition = unnumbered(
    "the chord vocabulary",
    "the vocabulary names each chord in a key only as the readings it lists",
    Some("KPA pp. 54–62, 256–260"),
    "function.vocabulary",
);

/// A reading of the moment is offered only where the notes bear it out.
pub const BORNE_OUT: Condition = condition(
    "a reading of the moment is offered only where its bass is the bass heard and the members that identify its \
     chord have sounded in the slice, its beat or its chord's span",
    Basis::Decision(24),
    Some("B&S p. 125"),
    "offer::pool::judge",
);

/// A reading is left out at a moment where a note sounds under its chord that is no kind of nonchord tone.
pub const STRAY: Condition = condition(
    "a note above the bass held from a chord it belonged to is a pedal point only if a chord agrees with it again before \
     its line leaves it; while one left sooner sounds, the chord that lacks it is not offered",
    Basis::Decision(45),
    Some("KPA pp. 210-211"),
    "condition::stray::stray_note",
);

/// A reading is left out at a moment where a note struck on a beat stays while its chord is hardly heard.
pub const CHORD_NOT_SUGGESTED: Condition = condition(
    "a note struck on a beat that stays for a beat, while fewer than two notes of a chord that lacks it sound, is a note of \
     another chord unless it resolves by step within the first one; while it sounds, the chord that lacks it is not offered",
    Basis::Decision(46),
    Some("KPA pp. 198, 207, 211; Temperley 2001, p. 153"),
    "condition::stray::stray_note",
);

/// A reading is left out at a moment where its chord goes on only through one voice of a compound melody and the notes
/// speak for another chord.
pub const BESIDE_IMPLIED_VOICE: Condition = condition(
    "a chord that goes on through a leaping line, because one voice the line implies moves by step, is not offered where \
     the notes sounding speak for another chord",
    Basis::Decision(47),
    Some("ASC p. 367"),
    "condition::stray::stray_note",
);

/// A reading is offered though a member that identifies its chord is silent, where no other accounts for the moment.
pub const LEFT_OPEN: Condition = condition(
    "where every reading that the notes bear out leaves a note of the moment outside its chord that does not resolve \
     within it, a chord that holds every note sounding is offered too, though its third or fifth is silent",
    Basis::Decision(49),
    Some("KPA p. 224; Condit-Schultz et al. 2018, p. 68; Temperley 2001, p. 153; B&S p. 285"),
    "offer::pool::judge::offer_left_open",
);

/// A reading is left out at a moment where three or more notes outside its chord make a harmony of their own.
pub const HARMONY_OF_THEIR_OWN: Condition = condition(
    "three or more notes outside a chord that do not resolve within it are heard as a harmony; the chord is not offered \
     where the notes state another",
    Basis::Decision(50),
    Some("Temperley 2001, p. 161; B&S p. 285"),
    "offer::pool::judge::add_harmonies_outside",
);

/// A reading is offered in the key of an interpretation whose own chord a note keeps out.
pub const NAMED_IN_KEY_HELD: Condition = condition(
    "where a note keeps an interpretation's chord from being offered, the interpretation goes on in its key, and the chord \
     that the notes state is offered in that key if it is diatonic there",
    Basis::Decision(47),
    None,
    "offer::pool::judge::named_in_keys_held",
);

/// A reading is offered over the bass that led its chord, though another member of the chord sounds lowest at the moment.
pub const LED_BY_BASS: Condition = condition(
    "while a chord lasts it is heard over its lowest bass, if that was struck on as strong a beat as any of its basses, though \
     its other notes sound lowest later, unless the notes sounding then state a whole chord",
    Basis::Decision(52),
    Some("KPA pp. 115, 134"),
    "offer::pool::chord_bass",
);

/// A reading is offered above a tonic pedal, none of its chord's notes being the bass.
pub const TONIC_PEDAL: Condition = condition(
    "a dominant seventh or leading-tone chord that the notes above a bass staying on the tonic state whole is heard above that \
     pedal point, beside the tonic chord that the pedal stands for, and written without inversion",
    Basis::Decision(54),
    Some("KPA p. 210; ASC pp. 407, 419"),
    "offer::pool::tonic_pedal",
);

/// A reading is left out as an inversion that only a note of a broken chord makes.
pub const FIGURE_NOTE: Condition = condition(
    "a note of a broken chord struck alone and off the beat is no part of the bass line, so it makes no inversion of a chord \
     that is offered over its lowest bass",
    Basis::Decision(53),
    Some("KPA p. 115"),
    "offer::pool::judge::over_figure_notes",
);

/// Where the notes bear out no reading of the moment, every reading whose key is in play is offered.
pub const NONE_BORNE_OUT: Condition = condition(
    "where the notes bear out no reading of the moment at all, they tell none apart, and every reading of an \
     interpretation that continues to the point of judgement is offered where its key is in force",
    Basis::Decision(24),
    None,
    "offer::pool::judge",
);

/// A reading names its bass: it is held over the bass heard, or the member heard under a nonchord tone in the bass.
pub const BASS_HEARD: Condition = condition(
    "the bass names the inversion: a reading of the moment is named over the bass heard there, or over its chord's member last heard lowest under a nonchord tone in the bass",
    Basis::Decision(20),
    Some("KPA p. 43"),
    "listener::bass",
);

/// A reading is offered only where its key is in play by the report point.
pub const KEY_HEARD: Condition = condition(
    "a reading is offered only where its key is in force by the point of judgement, in some interpretation that continues there",
    Basis::Decision(6),
    Some("KPA p. 304"),
    "offer::pool::key_in_play",
);

/// A seventh chord is offered only once its root and seventh have sounded.
pub const IDENTIFYING_MEMBER: Condition = condition(
    "a seventh chord is offered only once its root and seventh have sounded",
    Basis::Decision(30),
    Some("KPA p. 224"),
    "offer::filter::lacks_identifying_member",
);

/// A reading that costs more to believe than the cheapest by more than a change of key is not offered.
pub const GATHERED: Condition = condition(
    "notes that sound one after another make a chord where each is still heard as the next comes in",
    Basis::Decision(60),
    Some("B&S p. 125; Temperley 2001, p. 152"),
    "rules::chord::gathered",
);

pub const TOO_COSTLY: Condition = condition(
    "a reading is offered only if believing it asks for no more than the cheapest reading and one change of key",
    Basis::Decision(57),
    Some("Temperley 2001, pp. 207–208, 219; 2007, pp. 83–90"),
    "offers::order::cost",
);

/// A reading is not offered in a key that the music has left behind for the key of a cadence.
pub const LEFT_BEHIND: Condition = condition(
    "a key is left behind once the key of a cadence is confirmed again by its own dominant and tonic, until its own dominant or its tonic shows it \
     again",
    Basis::Decision(59),
    Some("ASC pp. 248, 252"),
    "offered::left_behind",
);

/// The readings of a moment are offered from each state held at its slice that leads on to the report point.
pub const OFFERED_FROM_STATES: Condition = condition(
    "the readings of a moment are offered from each interpretation at the moment that continues to the point of judgement",
    Basis::Decision(31),
    Some("Temperley 2001, p. 189"),
    "offered::by_states",
);

/// The condition by which the offering offers a reading.
pub fn of_let_in(why: &LetIn) -> Condition {
    match why {
        LetIn::Held(offered) => of_offered(offered),
        LetIn::Answer { question, .. } => of_question(*question),
    }
}

/// The condition by which the pool of the moment offers a reading.
fn of_offered(offered: &Offered) -> Condition {
    match offered {
        Offered::BorneOut { bass: BassHeard::TonicPedal, .. } => TONIC_PEDAL,
        Offered::BorneOut { bass: BassHeard::LedChord, .. } => LED_BY_BASS,
        Offered::BorneOut { .. } => BORNE_OUT,
        Offered::LeftOpen => LEFT_OPEN,
        Offered::NoneBorneOut => NONE_BORNE_OUT,
        Offered::InKeyHeld(_) => NAMED_IN_KEY_HELD,
    }
}

/// The condition by which the offering leaves a reading out.
pub fn of_not_offered(why: &NotOffered) -> Condition {
    match why {
        NotOffered::Pool(LeftOut::KeyNotInPlay) => KEY_HEARD,
        NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Gathering, .. }) => GATHERED,
        NotOffered::Pool(LeftOut::NotBorneOut { .. }) => BORNE_OUT,
        NotOffered::Pool(LeftOut::KeptOut(stray)) => match stray.why {
            Why::PedalLeft => STRAY,
            Why::ChordNotSuggested => CHORD_NOT_SUGGESTED,
            Why::BesideImpliedVoice => BESIDE_IMPLIED_VOICE,
            Why::HarmonyOfTheirOwn => HARMONY_OF_THEIR_OWN,
            Why::FigureNote => FIGURE_NOTE,
        },
        NotOffered::LacksMember(_) => IDENTIFYING_MEMBER,
        NotOffered::TooCostly(_) => TOO_COSTLY,
        NotOffered::LeftBehind(_) => LEFT_BEHIND,
    }
}

pub const PARALLEL_MODE: Condition = condition(
    "a chord borrowed from the parallel minor is named in that key where the minor mode has taken over",
    Basis::Decision(23),
    Some("KPA p. 300"),
    "offered::by_states",
);

/// The condition by which a reading is offered as the other answer to a question left open.
fn of_question(question: Question) -> Condition {
    let code = "offered::by_states";
    match question {
        Question::LocalTonic => condition(
            "a chord in a span with a local tonic is named both in the current key and in the local key",
            Basis::Decision(5),
            Some("KPA p. 298"),
            code,
        ),
        Question::Dominant => unnumbered(
            "the rule that a dominant with a silent root is both V and vii°",
            "a dominant whose root is silent is named both as V and as vii°",
            Some("Condit-Schultz et al. 2018, p. 67"),
            code,
        ),
        Question::ParallelMode => PARALLEL_MODE,
        Question::CommonChord(Pivot::ToKeyArea) => condition(
            "a chord of both keys is named in the new key too where the music turns to that key and stays in it, and nothing \
             before the turn tells the old key from the new one",
            Basis::Decision(6),
            Some("KPA p. 304"),
            code,
        ),
        Question::CommonChord(Pivot::BeforeSign) => condition(
            "a chord of both keys that is the other key's tonic, ii or IV is named in that key too where the next chord turns \
             to that key and its tonic follows",
            Basis::Decision(6),
            Some("ASC p. 250"),
            code,
        ),
        Question::CommonChord(Pivot::AfterTonic) => condition(
            "a chord of both keys is named in the other key too after that key's tonic has been heard, as long as no chord or \
             note has shown a return to the key held",
            Basis::Decision(6),
            Some("B&S p. 386"),
            code,
        ),
    }
}
