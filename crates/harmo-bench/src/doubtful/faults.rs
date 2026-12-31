//! What is wrong with a doubtful reading: with its key, with its chord, or with both. Each fault is named by the earliest thing
//! that would have had to go otherwise, as far as the expert's labels tell. The tests are made in order, and the first that holds
//! names the fault.

use super::Told;
use super::key_origin::Role;
use super::notes::HeardIn;
use harmo::offers::offer::{COMMON_CHORD_BEFORE_SIGN, LEADS_TO_CHORD, LEADS_TO_DOMINANT};
use serde::Serialize;

/// A fault, with what tells its cases apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Fault {
    pub name: &'static str,
    pub case: &'static str,
}

const fn fault(name: &'static str, case: &'static str) -> Fault {
    Fault { name, case }
}

const KEY_TO_COME: &str = "its chord is named in a key to come";
const OLD_KEY: &str = "an old key is kept";
const NEW_KEY: &str = "a new key is let in that no expert hears there";
const MAIN_KEY: &str = "the key held is one that no expert has heard since it came in";
const NEVER_WHOLE: &str = "its chord never sounds whole";
const NOTE_EXCUSED: &str = "a note that another reading holds is taken as a nonchord tone";

/// The metric level of a beat, the weakest at which a struck note is counted as struck on one.
const BEAT: u8 = 2;

/// Names what is wrong with a reading's key.
pub fn key_fault(told: &Told) -> Fault {
    let key = &told.key;
    match key.role {
        _ if told.rules.offered == COMMON_CHORD_BEFORE_SIGN && key.offered_soon => {
            fault(KEY_TO_COME, "that key is offered within two bars")
        }
        _ if told.rules.offered == COMMON_CHORD_BEFORE_SIGN => {
            fault(KEY_TO_COME, "that key is not offered within two bars")
        }
        _ if told.rules.offered == LEADS_TO_CHORD => {
            fault(KEY_TO_COME, "it is applied to a chord of that key")
        }
        _ if told.rules.offered == LEADS_TO_DOMINANT => fault(KEY_TO_COME, "it leads to that key's dominant"),
        _ if told.rules.offered != "held" => {
            fault("it is another name for its chord", "another open question")
        }
        _ if told.reading.key.tonic == told.expert.key.tonic => {
            fault("it is in the other mode of the expert's key", "")
        }
        _ if key.was_experts() && key.experts_key == Role::OutOfPlay => {
            fault(OLD_KEY, "the key the expert has gone to is not in play")
        }
        _ if key.was_experts() => fault(OLD_KEY, "the key the expert has gone to is in play beside it"),
        Role::Opening => fault("the opening key is not settled", ""),
        Role::Held => fault(MAIN_KEY, ""),
        _ if key.entered_on_acceptable_chord => fault(NEW_KEY, "at an acceptable chord"),
        _ => fault(NEW_KEY, "at a doubtful chord"),
    }
}

/// Names what is wrong with a reading's chord.
pub fn chord_fault(told: &Told) -> Fault {
    let chord = &told.chord;
    match () {
        _ if chord.heard_in == HeardIn::Span && !chord.sounds_whole && chord.another_holds_more => {
            fault(NEVER_WHOLE, "another reading holds more of the notes")
        }
        _ if chord.heard_in == HeardIn::Span && !chord.sounds_whole => {
            fault(NEVER_WHOLE, "no other reading holds more of the notes")
        }
        _ if chord.acceptable_before => fault("its chord goes on after it has ended", ""),
        _ if chord.acceptable_after => fault("its chord begins too early", ""),
        _ if chord.another_stated => fault("the notes state another chord in full", ""),
        _ if chord.another_holds_more && chord.outside_level >= BEAT => {
            fault(NOTE_EXCUSED, "struck on a beat")
        }
        _ if chord.another_holds_more => fault(NOTE_EXCUSED, "struck off the beat"),
        _ if is_seventh_apart(told) => fault("a seventh is added or left out", ""),
        _ if chord.outside_experts > 0 => {
            fault("it names a brief chord that the expert hears as nonchord tones", "")
        }
        _ => fault("its chord fits the notes as well as the expert's", ""),
    }
}

fn is_seventh_apart(told: &Told) -> bool {
    let (own, expert) = (told.reading.chord(), told.expert.chord());
    let is_triad_of = |a: harmo::theory::chord::Quality, b| a.triad() == Some(b);
    own.root == expert.root
        && (is_triad_of(own.quality, expert.quality) || is_triad_of(expert.quality, own.quality))
}
