//! A rule about leaving a key area that never sounded a chord of its key's own scale.

use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::hooks::{KeyAdmitContext, KeyHook};
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};

pub const RULES: &[Rule] = &[Rule {
    id: "key.unentered_area",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Do not leave a key area for another key before a chord whose notes all lie in the area's \
              scale has sounded in it: an area left so was never entered, and its chords belong to the \
              key around it, as applied or borrowed chords.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 256 (V of vi is heard as a modulation only if the music continues in the new key)",
    }],
    principles: &[Principle {
        about: "unentered",
        text: "Music that touches another key and moves on before it has sounded any chord of that key's own scale has not modulated there; the chords it heard belong to the key around them.",
        citation: 0,
        pages: "p. 256",
    }],
    explainers: &[Explainer::KeyAdmit(assess)],
    default_weight: 1.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Admit(admits))],
}];

fn admits(context: &KeyAdmitContext, params: &[f64]) -> bool {
    assess(context, params, &mut Silent)
}

/// Admits a reading in the key held, or in another key once the area held has sounded a chord of its own scale.
/// Records a change of key that it does not admit, with the area left and the key entered.
pub fn assess<R: Recorder>(context: &KeyAdmitContext, _: &[f64], recorder: &mut R) -> bool {
    let Some(held) = context.held else { return true };
    let key = context.next.function.key;
    if key == held.key || held.diatonic_heard {
        return true;
    }
    if R::ON {
        let finding = Finding::new("unentered", 0.0)
            .value("held", held.key.name())
            .value("key", key.name())
            .condition("no_diatonic_chord_in_area", Bears::Against);
        recorder.record(finding);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::key::hooks::HeldKey;
    use crate::engine::model::{Function, Reading};
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::Key;

    fn admitted(diatonic_heard: bool, tonic: &str) -> bool {
        let held = Some(HeldKey { key: Key::parse("C", "major").unwrap(), diatonic_heard });
        let key = Key::parse(tonic, "major").unwrap();
        let next = Reading {
            chord: Chord::new(tpc_from_name(tonic).unwrap(), Quality::Major),
            function: Function::diatonic(key),
        };
        admits(&KeyAdmitContext { held, next: &next }, &[])
    }

    #[test]
    fn an_area_without_a_chord_of_its_scale_is_not_left_for_another_key() {
        assert!(!admitted(false, "G"));
    }

    #[test]
    fn an_area_that_sounded_a_chord_of_its_scale_may_be_left() {
        assert!(admitted(true, "G"));
    }

    #[test]
    fn such_an_area_may_go_on() {
        assert!(admitted(false, "C"));
    }
}
