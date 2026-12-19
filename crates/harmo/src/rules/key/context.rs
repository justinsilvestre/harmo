//! Scores how well the music heard up to a slice fits the key of a reading.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::pitch::pitch_class;
use crate::rules::key::modal_minor::is_modal_minor;
use crate::rules::sources::{
    BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::theory::key::Mode;
use crate::theory::key_profile::{natural_minor_logs, profile_logs};

pub const RULES: &[Rule] = &[Rule {
    id: "key.context_profile",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer keys that fit the music heard so far, not only the slice itself. Each slice \
              scores the key profile against the pitch memory (memory.pitch): the pitch classes \
              sounding in the slice and in its phrase before it, earlier music counting for less. \
              The fit is multiplied by the slice's duration. A chord that briefly sounds like a \
              tonic is then heard within what led up to it, and the music after a slice counts once \
              it is heard, in the fit of the slices that follow. A minor key is scored with a \
              natural minor profile, in which the subtonic and the raised leading tone exchange \
              values, once the key has been established, by its raised leading tone earlier in the \
              piece or by a piece that opens on its tonic triad over the tonic, and its raised \
              leading tone has not sounded in the last 64 quarter notes. A stretch in natural minor \
              is then not heard as the relative major.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 187–188 (a segment heard in context; key has inertia; KPR 1)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (time spent in the new key and consistent accidentals as evidence of modulation)",
        },
        Citation {
            source: SCHULTZ_ET_AL_2018,
            locator: "p. 69 (a phrase of a Bach chorale ends where the voices reach a fermata)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 300 (the raised seventh degree establishes a minor key; the subtonic can undermine it)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 65 (in minor, scale degrees 6 and 7 are variable)",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "p. 91 (the folk-song key profiles reflect the natural minor scale)",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "p. 121 (the lowered seventh degree is routinely used in minor, quasi-scalar)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 368 (pieces usually begin and end in the same key, the main key)",
        },
    ],
    principles: &[Principle {
        about: "music_so_far",
        text: "A key, once heard, tends to persist: each passage is heard in the light of the music before it.",
        citation: 0,
        pages: "pp. 187–188",
    }],
    explainers: &[Explainer::KeySlice(assess_context_fit)],
    default_weight: 0.5,
    params: &[MODAL_LOOK_BACK, NATURAL_MINOR],
    hooks: &[Hook::Key(KeyHook::Slice(context_fit))],
}];

/// How far back a minor key's raised leading tone must be absent for the natural minor profile to apply.
const MODAL_LOOK_BACK: Param = Param {
    index: 0,
    name: "modal_look_back",
    default: 64.0,
    unit: "quarter notes",
    provenance: "measured: 6083e2a, round 5 (32 / 48 / 64 / 96: tune full +0.03 / +0.04 / +0.03 / +0.03, both offered 21.02 / 21.07 / 21.10 / 21.09); measured: sweeps/round7-constants.json and round7-constants-refine.json, round 7 (8 / 16 / 24 / 32 / 48 / 96 / 128: tune full +0.07 / +0.07 / +0.05 / +0.03 / +0.01 / +0.01 / -0.00; 16 gives +0.07 [-0.03, +0.20] and tune both offered -0.15 [-0.29, -0.05]; kept)",
};

/// Whether a minor key is scored with the natural minor profile where `MODAL_LOOK_BACK` finds its leading tone
/// absent. Off: the raised seventh degree establishes a minor key (Burstein and Straus 2016, p. 300), and the natural
/// minor profiles describe folk songs (Temperley 2007, p. 91).
const NATURAL_MINOR: Param = Param {
    index: 1,
    name: "natural_minor",
    default: 0.0,
    unit: "switch",
    provenance: "trial: listener-core step 3 (docs/design/listener-state.md finds the switch against its own sources)",
};

fn context_fit(context: &KeySliceContext, params: &[f64]) -> f32 {
    assess_context_fit(context, params, &mut Silent)
}

/// Key names by tonic pitch class, as the finding names the key the music heard so far fits best.
const KEY_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// Scores a slice as `context_fit` does, and records the key that the music heard so far fits best
/// and whether the reading's key is scored as natural minor.
pub fn assess_context_fit<R: Recorder>(context: &KeySliceContext, params: &[f64], recorder: &mut R) -> f32 {
    let weights = context.pitch.weights;
    let total: f32 = weights.iter().sum();
    if total == 0.0 {
        return 0.0;
    }
    let key = context.reading.function.key;
    let tonic = pitch_class(key.tonic) as usize;
    let look_back = MODAL_LOOK_BACK.read(params);
    let is_modal = NATURAL_MINOR.read(params) != 0.0
        && key.mode == Mode::Minor
        && is_modal_minor(context.pitch, context.slice, tonic, look_back);
    let logs = if is_modal { natural_minor_logs() } else { profile_logs(key.mode) };
    let fit: f32 = (0..12).map(|pc| weights[pc] * logs[(pc + 12 - tonic) % 12]).sum();
    let score = fit / total * context.slice.duration as f32;
    if R::ON {
        let fit_in = |tonic: usize, mode: Mode| -> f32 {
            let logs = profile_logs(mode);
            (0..12).map(|pc| weights[pc] * logs[(pc + 12 - tonic) % 12]).sum()
        };
        let keys = [Mode::Major, Mode::Minor].into_iter().flat_map(|mode| (0..12).map(move |t| (t, mode)));
        let best = keys.max_by(|a, b| fit_in(a.0, a.1).total_cmp(&fit_in(b.0, b.1)));
        let name = best.map_or(String::new(), |(t, mode)| match mode {
            Mode::Major => KEY_NAMES[t].to_string(),
            Mode::Minor => KEY_NAMES[t].to_lowercase(),
        });
        let finding = Finding::new("music_so_far", score)
            .at(context.index)
            .value("best_key", name)
            .condition_if(is_modal, "natural_minor", Bears::Neither);
        recorder.record(finding);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Function, Reading};
    use crate::memory::MemoryParams;
    use crate::memory::pitch::{PITCH, PitchMemory};
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::Slice;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::Key;

    fn slice(start: f64, names: &[&str]) -> Slice {
        let notes = names
            .iter()
            .enumerate()
            .map(|(i, name)| SliceNote {
                tpc: tpc_from_name(name).unwrap(),
                midi: 60 + i as i32,
                attacked: true,
                onset_level: 0,
                part: 0,
                voice: 1,
                melody: false,
            })
            .collect();
        Slice {
            start,
            duration: 4.0,
            notes,
            measure: start as usize / 4,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// A C major passage, I–IV–V–I–IV–V–I, with an F major chord in the middle.
    fn passage() -> Vec<Slice> {
        let chords: [&[&str]; 7] = [
            &["C", "E", "G"],
            &["F", "A", "C"],
            &["G", "B", "D"],
            &["C", "E", "G"],
            &["F", "A", "C"],
            &["G", "B", "D"],
            &["C", "E", "G"],
        ];
        chords.iter().enumerate().map(|(i, names)| slice(4.0 * i as f64, names)).collect()
    }

    fn fit(slices: &[Slice], index: usize, tonic: &str) -> f32 {
        fit_in(slices, index, Key::new(tpc_from_name(tonic).unwrap(), Mode::Major))
    }

    fn fit_in(slices: &[Slice], index: usize, key: Key) -> f32 {
        fit_with(slices, index, key, &RULES[0].default_params())
    }

    fn fit_with(slices: &[Slice], index: usize, key: Key, params: &[f64]) -> f32 {
        let chord = Chord::new(tpc_from_name("F").unwrap(), Quality::Major);
        let reading = Reading { chord, function: Function::diatonic(key) };
        let pitch = PitchMemory::of_every_slice(slices, MemoryParams::default().of(&PITCH));
        let context = KeySliceContext::at((slices, &pitch), index, &reading, true);
        context_fit(&context, params)
    }

    #[test]
    fn subdominant_chord_in_context_fits_the_home_key_better_than_its_own() {
        let slices = passage();
        assert!(fit(&slices, 4, "C") > fit(&slices, 4, "F"));
    }

    /// A passage in A minor without G sharp, i–v–iv–i, opening on the given voicing of the tonic triad.
    fn natural_minor_passage(opening: &[&str]) -> Vec<Slice> {
        let chords: [&[&str]; 4] = [opening, &["E", "G", "B"], &["D", "F", "A"], &["A", "C", "E"]];
        chords.iter().enumerate().map(|(i, names)| slice(4.0 * i as f64, names)).collect()
    }

    /// With the natural minor profile switched on, the same pitch classes fit A minor better when the piece
    /// opened on its tonic triad over A, since that profile then applies.
    #[test]
    fn a_natural_minor_passage_fits_better_once_the_minor_key_is_established() {
        let a_minor = Key::new(tpc_from_name("A").unwrap(), Mode::Minor);
        let mut params = RULES[0].default_params();
        params[NATURAL_MINOR.index] = 1.0;
        let fit = |opening: &[&str]| fit_with(&natural_minor_passage(opening), 3, a_minor, &params);
        assert!(fit(&["A", "C", "E"]) > fit(&["C", "E", "A"]));
    }
}
