//! The rule that keeps a bass struck on every strong beat over a lower chord tone between the beats.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.bass_restruck",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "When the same chord tone has been struck as the lowest note on every strong beat of a \
              segment, at least twice, a lower chord tone that is never an accented bass note and is \
              struck less often does not replace it as the bass: touched between the beats, within an \
              octave below, it embellishes the bass that the strong beats restate. Tried in round 24, on since round 31.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (the real bass note depends on metric placement, duration and register)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (the bass note struck with the chord is the primary one; later arpeggiated \
                      bass notes give variety)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 60 (a lower root heard at the end of a bar is an arpeggiated embellishment of the \
                      real bass, struck on the beat before it)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[STRONG_LEVEL, STRIKES],
    hooks: &[Hook::Chord(ChordHook::Bass(hear))],
}];

/// The weakest metric level that counts as a strong beat.
const STRONG_LEVEL: Param = Param {
    index: 0,
    name: "strong_level",
    default: 3.0,
    unit: "metric level",
    provenance: "chosen: round 24 (a downbeat, or the middle of a bar of four beats; Kostka, Payne and Almén \
                 2023, p. 134: the real bass depends on metric placement)",
};
/// The fewest strong beats on which the bass must be struck.
const STRIKES: Param = Param {
    index: 1,
    name: "strikes",
    default: 2.0,
    unit: "strong beats",
    provenance: "chosen: round 24 (struck again, not only once)",
};
/// The largest distance, in semitones, by which the lower chord tone may lie below the restruck bass.
const REGISTER: i32 = 12;

/// Counts the strikes of the bass on strong beats, and keeps it over a lower tone between them.
fn hear(mut bass: Bass, note: &BassNote, params: &[f64]) -> Bass {
    if note.is_slice_bass && note.metric_level >= STRONG_LEVEL.read(params) as u8 {
        bass = count_strike(bass, note);
    }
    bass = count_lower_attack(bass, note);
    if let Some(restruck) = kept_bass(&bass, STRIKES.read(params) as u8) {
        bass.note = Some(restruck);
    }
    bass
}

/// Records the lowest note of a strong beat: a strike of the same note adds to the count,
/// the same note held over the beat leaves it, another note struck starts it again,
/// and another note held over the beat ends it.
fn count_strike(mut bass: Bass, note: &BassNote) -> Bass {
    let is_same = bass.restruck.is_some_and(|(midi, _)| midi == note.midi);
    (bass.restruck, bass.strikes) = match (note.attacked, is_same) {
        (true, true) => (bass.restruck, bass.strikes.saturating_add(1)),
        (false, true) => (bass.restruck, bass.strikes),
        (true, false) => (Some((note.midi, note.tpc)), 1),
        (false, false) => (None, 0),
    };
    bass
}

/// Counts the attacks of the lowest chord tone below the restruck bass, from when it became the lowest.
fn count_lower_attack(mut bass: Bass, note: &BassNote) -> Bass {
    let Some((low, _)) = bass.lowest else { return bass };
    if bass.lower != Some(low) {
        (bass.lower, bass.lower_attacks) = (Some(low), 0);
    }
    if note.attacked && note.midi == low {
        bass.lower_attacks = bass.lower_attacks.saturating_add(1);
    }
    bass
}

/// Returns the restruck bass when the lowest chord tone lies below it, within an octave,
/// has never been an accented bass note, and has been struck less often than the bass.
fn kept_bass(bass: &Bass, strikes: u8) -> Option<(i32, Tpc)> {
    let (restruck, (low, _)) = (bass.restruck?, bass.lowest?);
    let is_between_beats = low < restruck.0 && !bass.lowest_accented;
    let is_occasional = bass.lower_attacks < bass.strikes;
    let is_restruck = bass.strikes >= strikes && is_occasional;
    (is_restruck && is_between_beats && restruck.0 - low <= REGISTER).then_some(restruck)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    /// A chord tone that is its slice's lowest note, struck with the slice.
    fn note(midi: i32, name: &str, metric_level: u8) -> BassNote {
        BassNote {
            midi,
            tpc: tpc_from_name(name).unwrap(),
            member: 0,
            is_slice_bass: true,
            attacked: true,
            is_bass_part: true,
            metric_level,
            opens_segment: false,
        }
    }

    /// Hears the notes with `chord.bass_note` and then this rule, and returns the bass.
    fn bass_of(notes: &[BassNote]) -> Option<i32> {
        let bass_note_rule = &crate::rules::chord::bass::note::RULES[0];
        let &Hook::Chord(ChordHook::Bass(bass_note)) = &bass_note_rule.hooks[0] else {
            panic!("chord.bass_note hears the bass")
        };
        let (lowest, own) = (bass_note_rule.default_params(), RULES[0].default_params());
        let heard = notes.iter().fold(Bass::default(), |b, n| hear(bass_note(b, n, &lowest), n, &own));
        heard.note.map(|(midi, _)| midi)
    }

    #[test]
    fn a_bass_restruck_on_two_downbeats_stays_over_a_lower_offbeat_tone() {
        assert_eq!(bass_of(&[note(38, "D", 4), note(38, "D", 4), note(29, "F", 1)]), Some(38));
    }

    #[test]
    fn a_bass_held_into_a_strong_beat_keeps_its_strikes() {
        let held = BassNote { attacked: false, ..note(38, "D", 4) };
        assert_eq!(bass_of(&[note(38, "D", 4), note(38, "D", 4), held, note(29, "F", 1)]), Some(38));
    }

    #[test]
    fn a_lower_tone_struck_as_often_is_the_bass() {
        let (high, low) = (|| note(38, "D", 4), || note(29, "F", 1));
        assert_eq!(bass_of(&[high(), low(), high(), low()]), Some(29));
    }

    #[test]
    fn a_bass_struck_once_gives_way() {
        assert_eq!(bass_of(&[note(38, "D", 4), note(29, "F", 1)]), Some(29));
    }

    #[test]
    fn a_lower_tone_on_a_strong_beat_is_the_bass() {
        assert_eq!(bass_of(&[note(38, "D", 4), note(38, "D", 4), note(29, "F", 4)]), Some(29));
    }

    #[test]
    fn another_bass_held_over_a_strong_beat_ends_the_strikes() {
        let held = BassNote { attacked: false, ..note(41, "F", 4) };
        assert_eq!(bass_of(&[note(38, "D", 4), note(38, "D", 4), held, note(29, "F", 1)]), Some(29));
    }

    #[test]
    fn a_tone_more_than_an_octave_below_is_the_bass() {
        assert_eq!(bass_of(&[note(50, "D", 4), note(50, "D", 4), note(29, "F", 1)]), Some(29));
    }
}
