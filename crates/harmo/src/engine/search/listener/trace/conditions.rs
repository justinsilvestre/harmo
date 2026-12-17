//! The conditions a trace names, each with its basis in docs/design/listener-state.md (a numbered decision or
//! principle) and the source and page the design gives for it. Where a test in the code has no decision or no page
//! in the design, the table says so (`Basis::None`, `source: None`) rather than lend it one.

use super::record::{Fate, Settle};
use crate::engine::search::audit::Outcome;
use crate::rules::chord::condition::Ruled;
use crate::rules::chord::condition::stated::Missing;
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
    Condition { says, basis, source, code }
}

/// The condition behind a fate.
pub fn of_fate(fate: Fate) -> Condition {
    use Basis::{Decision, Principle};
    match fate {
        Fate::Held => condition(
            "it is held for its listener state",
            Principle(5),
            Some("Temperley 2001, p. 189"),
            "listener::merge",
        ),
        Fate::Answer => condition(
            "it differs from the interpretation held for its state only in its answer to an open question, and is \
             carried beside it",
            Decision(1),
            None,
            "listener::answers",
        ),
        Fate::Merged => condition(
            "it hears the same from here on as another interpretation held, and is merged into that one (kept as one \
             of its pasts)",
            Decision(2),
            Some("Temperley 2001, p. 189"),
            "listener::merge",
        ),
        Fate::Ruled(ruled) => of_ruled(ruled),
        Fate::NoEntry { line: false } => condition(
            "no note sounding points away from the chord before, so no new chord enters",
            Decision(20),
            Some("KPA p. 122"),
            "listener::chord::enters",
        ),
        Fate::NoEntry { line: true } => condition(
            "where the notes state no chord, a new chord enters only where a note struck lies outside the chord \
             before, and only as one that holds the whole line",
            Decision(13),
            Some("KPA p. 213"),
            "listener::chord::enters",
        ),
        Fate::OpeningScale => condition(
            "while no sign has settled the key, a key is possible only while its scale holds every note so far",
            Decision(4),
            Some("Temperley 2001, pp. 169, 181"),
            "listener::opening",
        ),
        Fate::OpeningSettled => condition(
            "a sign settled the key on another of the keys still possible, so the others are no longer possible",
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
            "a chord is named only in a key in play, the key held or a local tonic, at every slice it sounds",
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
            "a note taken as an anticipation moves on while the chord goes on, so it anticipated nothing",
            Decision(10),
            Some("KPA pp. 186, 209"),
            code,
        ),
        Ruled::ChangeByLeap => condition(
            "the notes state another chord while this one goes on, over a bass that comes or leaves by leap, so \
             it is no passing or neighbor chord",
            Decision(9),
            Some("B&S p. 330"),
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
        None => condition("no test kept it from opening there", Basis::None, None, "exits::parents_by_state"),
        Some(Outcome::NotAdmitted) => condition(
            "the key that interpretation holds does not let the music enter the reading's key at this chord",
            Basis::None,
            Some("KPA pp. 302–304"),
            "key.entry",
        ),
        Some(Outcome::NoSign) => condition(
            "no sign in the notes puts the reading's key in play after that interpretation",
            Basis::Principle(1),
            Some("Temperley 2007, p. 83"),
            "exits::has_sign",
        ),
        Some(Outcome::Restated) => condition(
            "the chord that interpretation holds goes on, and the reading would begin it again",
            Basis::Decision(20),
            Some("Temperley 2001, p. 149"),
            "exits::begins_again",
        ),
        Some(_) => {
            condition("a test of the score-based search kept it out", Basis::None, None, "audit::Outcome")
        }
    }
}

/// The condition behind a sign that brings a key into play.
pub fn of_sign(sign: Sign) -> Condition {
    use Basis::Decision;
    let code = "rules::key::in_play";
    match sign {
        Sign::Applied => condition(
            "is an applied chord, its notes foreign to the key held, which puts the key of the chord it tonicizes in \
             play",
            Basis::None,
            Some("KPA p. 256"),
            code,
        ),
        Sign::TonicSixFour => condition(
            "is the key's tonic six-four going to its dominant, which puts that key in play",
            Basis::None,
            Some("KPA pp. 299, 304"),
            code,
        ),
        Sign::TonicAfterDominant => condition(
            "is the key's tonic after its dominant, which puts that key in play",
            Basis::None,
            Some("KPA pp. 298, 305"),
            code,
        ),
        Sign::Direct => condition(
            "is the key's tonic, with notes foreign to the key held, at the start of a phrase: a direct modulation",
            Basis::None,
            Some("KPA pp. 322–323"),
            code,
        ),
        Sign::RelativeDominant => condition(
            "is the relative major's dominant, which puts that key in play",
            Decision(8),
            Some("B&S p. 380"),
            code,
        ),
        Sign::Subtonic => condition(
            "uses the minor key's raised sixth as the leading tone of the key on its lowered seventh, which puts that \
             key in play",
            Basis::None,
            Some("KPA pp. 55, 300"),
            code,
        ),
        Sign::AugmentedSixth => condition(
            "is an augmented sixth chord leading to the key's dominant, which puts that key in play",
            Decision(29),
            Some("KPA pp. 382–383"),
            code,
        ),
    }
}

/// The condition behind a test of a sign of a new key (`rules::key::sign::sign_found`), where `relative` says that the
/// new key is the relative major of the minor key held.
pub fn of_sign_test(test: SignTest, relative: bool) -> Condition {
    use Basis::Decision;
    let code = "rules::key::sign";
    let relative_major = condition(
        "a minor key's relative major is put in play only by its own dominant and tonic, or a cadence in it, since \
         no accidental marks it",
        Decision(8),
        Some("B&S p. 380"),
        code,
    );
    match test {
        SignTest::Opening => condition(
            "before any key is held, a chord brings in the keys of which it is the tonic or the dominant",
            Basis::None,
            Some("KPA p. 180"),
            code,
        ),
        SignTest::ForeignSounds => condition(
            "a sign of a new key needs the chord's notes foreign to the key held to sound, heard and not only \
             named",
            Basis::None,
            Some("KPA p. 304; B&S p. 380"),
            code,
        ),
        SignTest::PointOfModulation => condition(
            "a chord that functions more naturally in the new key than in the key held marks the point of \
             modulation",
            Basis::None,
            Some("KPA p. 304"),
            code,
        ),
        SignTest::AugmentedSixth => of_sign(Sign::AugmentedSixth),
        SignTest::TonicSixFour => condition(
            "the new key's tonic six-four, going on over its bass to the dominant, puts the key in play",
            Basis::None,
            Some("KPA pp. 299, 304"),
            code,
        ),
        SignTest::TonicAfterDominant | SignTest::CommonChordBeforeAccidental if relative => relative_major,
        SignTest::TonicAfterDominant => condition(
            "the new key's tonic after a dominant of it puts the key in play",
            Basis::None,
            Some("KPA pp. 298, 305"),
            code,
        ),
        SignTest::CommonChordBeforeAccidental => condition(
            "a chord common to both keys puts the new key in play where a note of the new key's scale foreign to \
             the old sounds at it or in the two quarter notes after it",
            Basis::None,
            Some("KPA p. 304"),
            code,
        ),
    }
}

/// A chord is heard in a key not held only where the music can enter that key at it.
pub const KEY_ENTRY: Condition = condition(
    "a chord is heard in a key other than the one held only where its notes all lie in that key's scale or it is a \
     chord of the key held too, a common chord",
    Basis::None,
    Some("KPA pp. 302, 304"),
    "key.entry",
);

/// The condition behind a sign that settles the opening reading.
pub fn of_settle(way: Option<Settle>) -> Condition {
    let says = match way {
        Some(Settle::TonicAfterDominant) => {
            "its tonic triad after its dominant, stated in the notes, settled it"
        }
        Some(Settle::CadenceInLocal) => "a cadence in it, heard beside the opening reading, settled it",
        Some(Settle::Cadence) => "a cadence in it settled it",
        None => "a sign of it settled it",
    };
    condition(says, Basis::Decision(4), Some("Caplin p. 62"), "memory::key::play")
}

/// Before any sign, the key is one of those whose scale holds the notes heard so far.
pub const OPENING_READING: Condition = condition(
    "until a sign settles the key, the keys still possible are those whose scale holds every note so far",
    Basis::Decision(4),
    Some("Temperley 2001, pp. 169, 181"),
    "listener::opening",
);

/// The key held stays held with no further sign.
pub const KEY_HELD: Condition = condition(
    "the key held stays held with no further sign",
    Basis::Decision(3),
    Some("Temperley 2001, p. 188"),
    "memory::key::play",
);

/// A chord that sounds as a key comes into play is named in that key from where it began.
pub const NAMED_ANEW: Condition = condition(
    "a chord sounding as a key is put in play is named in that key as well, from where it began",
    Basis::Decision(5),
    Some("KPA p. 298"),
    "listener::answers::name_in_keys_brought_in",
);

/// A cadence confirms a key in play once a new group begins after it.
pub const CONFIRMED: Condition = condition(
    "a cadence in it, followed by a new group, confirmed it, and the key before was no longer held",
    Basis::Decision(7),
    Some("Caplin p. 588"),
    "memory::key::play",
);

/// A chord enters only where notes it holds sound.
pub const CHORD_PROPOSED: Condition = condition(
    "a chord enters only where notes it holds sound",
    Basis::Principle(1),
    Some("B&S p. 125"),
    "chord.propose_templates",
);

/// The vocabulary names a chord in a key.
pub const VOCABULARY: Condition = condition(
    "the vocabulary names each chord in a key only as the readings it lists",
    Basis::None,
    Some("KPA pp. 54–62, 256–260"),
    "function.vocabulary",
);

/// A reading of the moment is offered only where the notes bear it out.
pub const BORNE_OUT: Condition = condition(
    "a reading of the moment is offered only where its bass is the bass heard and the members that identify its \
     chord have sounded in the slice, its beat or its chord's span",
    Basis::Decision(24),
    Some("B&S p. 125"),
    "offer::pool::leave_out_pasts_sharpened",
);

/// A reading names its bass: it is held over the bass heard, or the member heard under a nonchord tone in the bass.
pub const BASS_HEARD: Condition = condition(
    "the bass names the inversion: a reading of the moment is held over the bass heard there, or over its chord's \
     member last heard lowest under a nonchord tone in the bass",
    Basis::Decision(20),
    Some("KPA p. 43"),
    "listener::bass",
);

/// A reading is offered only where its key is in play by the report point.
pub const KEY_HEARD: Condition = condition(
    "a reading is offered only where its key is in play by the report point on a way the music went on",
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

/// The readings of a moment are offered from each state held at its slice that leads on to the report point.
pub const OFFERED_FROM_STATES: Condition = condition(
    "the readings of a moment are offered from each state held at its slice that leads on to the report point",
    Basis::Decision(31),
    Some("Temperley 2001, p. 189"),
    "offered::by_states",
);

/// The condition behind the step of the offering that added a reading, by the step's name.
pub fn of_offer_step(step: &str) -> Condition {
    let code = "offered::by_states";
    match step {
        "open.local_tonic" => condition(
            "a chord in a span with a local tonic is named both in the key held and in the local key",
            Basis::Decision(5),
            Some("KPA p. 298"),
            code,
        ),
        "open.dominant" => condition(
            "a dominant whose root is silent is named both as V and as vii°",
            Basis::None,
            Some("Condit-Schultz et al. 2018, p. 67"),
            code,
        ),
        "open.parallel_mode" => condition(
            "a chord borrowed from the parallel minor is named in that key where the minor mode has taken over",
            Basis::Decision(23),
            Some("KPA p. 300"),
            code,
        ),
        "offer.common_chord_before_sign" => condition(
            "a common chord is named in the new key once that key's sign is heard within the look-ahead",
            Basis::Decision(6),
            Some("KPA p. 304"),
            code,
        ),
        _ => OFFERED_FROM_STATES,
    }
}
