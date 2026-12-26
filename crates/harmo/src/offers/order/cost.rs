//! What a reading costs to believe, by which the readings chosen for a moment are shortened to those that can compete
//! with the best (docs/design/listener-state.md, "The readings too costly to offer").
//!
//! The cost adds up what a reading asks the listener to accept without support from the notes: notes its chord does not
//! explain, a key that makes the music heard less likely, and a chord far from the tonic of its key. Each amount is the
//! natural logarithm of a probability, so that adding them multiplies the probabilities. A reading that costs more than
//! the cheapest one by more than a change of key is not offered. The cheapest always is.
//!
//! The costs are computed only once the search is over and its readings are chosen and put in order. They have no part in
//! what the search holds: a reading removed at one moment can still be the past of a reading offered later.

use super::chords::{self, STEP};
use super::{KEYS, KeyFits, KeyTerms, Moment, Standing, chord_tones, chord_window, key_index};
use crate::engine::decision::{Decided, Reason, fails};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::beat::unit;
use crate::pitch::{pitch_class, tpc_from_name};
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023,
    KRUMHANSL_1990, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::score::slicing::Slice;
use crate::theory::key::Mode;
use crate::theory::label::Label;

/// The test that removes a reading, with its sources.
pub struct Removal {
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// What measured its worth.
    pub provenance: &'static str,
}

pub const TOO_COSTLY: Removal = Removal {
    id: "offers.too_costly",
    summary: "Leaves out a reading that costs more to believe than the cheapest one of the moment by more than one change of \
              key. The cost adds up three things. Notes: ln 12 for each note of the moment's beat that counts as outside the \
              chord (order.chord_tones), and again for each note struck outside the chord and each member not heard, beyond \
              those of the best chord offered, over whichever of the part of the beat, the beat, the half bar and the bar \
              suits the chord best. Key: how much less likely the reading's key makes the music than the best key offered, \
              over the passage heard (order.key_fit) or over the moment's segment and its two neighbours, whichever suits \
              the key better; nothing where a reading names the chord of the cheapest reading in another key that stays open: \
              the main key, which best accounts for how the piece opens, the key the music last closed in, or the parallel \
              major where the passage's best key is minor. Role: ln 3 for each step the chord lies from the tonic of its key (order.key_fit). A \
              change of key costs ln(.998 / (.002/23)) = 9.35. The cheapest reading always stays.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 207–208 (Jackendoff's listener keeps several analyses and drops those that fall below a \"threshold \
                      of plausibility\"); p. 219 (a moment is ambiguous where \"one or more analyses may be roughly equal in \
                      score\"); p. 328 (\"a search for a parsimonious encoding\")",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "pp. 83–90 (the key model and the price of a change of key); pp. 97–98 (\"there is generally one main or \
                      'top-level' key, with secondary key sections within it\", and smaller ones within those, often \
                      \"labeled only as tonicizations\", which the model leaves out); p. 90 (\"what is considered a \
                      modulation by one analyst might be considered a mere 'tonicization' by another\")",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 591 (\"A tonicized region does not receive cadential confirmation\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 246 (tonicization and modulation \"overlap to a considerable extent; we cannot precisely determine \
                      where one stops and the other begins\"); p. 252 (\"If V has not been tonicized for long, the listener \
                      still feels the strong pull of the main tonic\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 300 (\"Because parallel keys share the same tonic, we do not use the term modulation when talking \
                      about movement from one key to its parallel\"); p. 362 (the minor tonic triad \"more often in longer \
                      passages in the parallel minor\")",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 331 (a passing chord labelled or left inside the chord around it, so that no one span decides); \
                      p. 400 (mixture may last \"as much as an entire section\")",
        },
        Citation {
            source: KRUMHANSL_1990,
            locator: "p. 56 (the dominant's root as the third overtone of the tonic); p. 105 (a key judged over a measure \
                      with those before and after it)",
        },
    ],
    provenance: "measured by the bench against main dc38b350 on tune, 975 pieces: 3.39 doubtful readings a moment against 7.65, an \
                 acceptable whole reading at 91.47% of the music against 92.12%, the reading two experts share at 83.80% \
                 against 84.14%, and both keys where two experts differ at 80.4% against 84.3%; in a blind sample of 20 places, \
                 two judges each, the readings left out were wrong in 34 of 40 verdicts and less usual in 6, and those kept \
                 beside them wrong in 14",
};

/// What an unexplained note costs: it has to be named by itself, as one of the twelve pitch classes.
const NOTE: f64 = 12.0;

/// The metrical units over which a chord is judged, by level: the part of the beat, the beat, the half bar and the bar.
const SPANS: [u8; 4] = [1, 2, 3, 4];

/// What a reading costs to believe. Differences are taken from the best of the readings compared.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    /// The notes of the moment's beat that count as outside the chord (`chord_tones`).
    pub on_beat: usize,
    /// Those of them that sound outside the chord and stand for no member of it.
    pub outside: Vec<String>,
    /// How many more notes the chord leaves unexplained than the best chord, over the span that suits it best.
    pub over_span: usize,
    /// That span.
    pub span: &'static str,
    /// How much less likely the key makes the music than the best key, as a difference of natural logarithms.
    pub key: f64,
    /// How many steps the chord lies from the tonic of its key.
    pub steps: u32,
}

impl Cost {
    /// How many notes the chord leaves unexplained, on the beat and over the span that suits it best.
    pub fn unexplained(&self) -> usize {
        self.on_beat + self.over_span
    }

    pub fn total(&self) -> f64 {
        NOTE.ln() * self.unexplained() as f64 + self.key + STEP.ln() * f64::from(self.steps)
    }
}

/// How much more than the cheapest reading one may cost and still be offered: a change of key in the key model.
pub fn margin() -> f64 {
    -KeyTerms::change()
}

/// What each reading costs to believe at the moment heard, compared with the others given.
pub fn costs(heard: &Heard, moment: &Moment, labels: &[Label]) -> Vec<Cost> {
    costs_in((heard.slices(), heard.now()), moment, labels)
}

pub fn costs_in((slices, now): (&[Slice], usize), moment: &Moment, labels: &[Label]) -> Vec<Cost> {
    crate::engine::unscored::touched("cost of a reading");
    let standings: Vec<Standing> = labels.iter().map(|label| chord_tones(&moment.notes, label)).collect();
    let chords: Vec<Judged> =
        labels.iter().zip(&standings).map(|(label, standing)| Judged::of(label, standing)).collect();
    let spans = span_costs(slices, now, &chords);
    let keys = key_costs(&moment.keys, labels);
    let cost = |(((label, standing), key), (over_span, span)): (((&Label, &Standing), f64), _)| {
        let (on_beat, _) = standing.outside_chord();
        Cost {
            on_beat,
            outside: left_outside(standing),
            over_span,
            span,
            key,
            steps: chords::steps_of(label),
        }
    };
    let mut costs: Vec<Cost> = labels.iter().zip(&standings).zip(keys).zip(spans).map(cost).collect();
    name_in_open_keys(&moment.keys, labels, &mut costs);
    costs
}

/// Takes away the cost of the key where a reading names the chord of the cheapest reading in a key that stays open beside
/// the cheapest one's (`stays_open`): which key names a chord, the one visited or the one around it, is then for the listener
/// to decide.
fn name_in_open_keys(keys: &KeyFits, labels: &[Label], costs: &mut [Cost]) {
    let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    let cheapest: Vec<_> = labels
        .iter()
        .zip(&*costs)
        .filter(|(_, cost)| cost.total() - least < 1e-9)
        .map(|(label, _)| chords::identity(label.chord()))
        .collect();
    let passage = best_over_passage(keys, labels);
    for (label, cost) in labels.iter().zip(costs) {
        let is_open = stays_open(keys, label, passage).is_some();
        if is_open && cheapest.contains(&chords::identity(label.chord())) {
            cost.key = 0.0;
        }
    }
}

/// Why a key stays open whatever key the music visits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaysOpen {
    MainKey,
    LastClose,
    ParallelMajor,
}

/// Why a reading's key stays open whatever key the music visits, if it does: it is the main key or the key last closed in, within
/// which the keys visited since may be heard as tonicized, or the parallel major where the best key of the passage, which fits it
/// as `passage` says, is minor, which may be heard as the major with borrowed chords.
fn stays_open(keys: &KeyFits, label: &Label, passage: f64) -> Option<StaysOpen> {
    let key = index(label);
    let is_borrowing = label.key.mode == Mode::Major && keys.fits[key ^ 1] >= passage;
    match () {
        _ if key == keys.main => Some(StaysOpen::MainKey),
        _ if Some(key) == keys.closed_in => Some(StaysOpen::LastClose),
        _ if is_borrowing => Some(StaysOpen::ParallelMajor),
        _ => None,
    }
}

fn best_over_passage(keys: &KeyFits, labels: &[Label]) -> f64 {
    labels.iter().map(|label| keys.fits[index(label)]).fold(f64::NEG_INFINITY, f64::max)
}

/// How well a reading's key explains the music, beside the keys of the readings compared.
#[derive(Clone, Copy, Debug)]
pub struct KeyStanding {
    /// How much less likely the key makes the passage heard than the likeliest of those keys, as a difference of natural
    /// logarithms.
    pub short_of_best: f64,
    /// How likely it makes the moment's segment and its two neighbours.
    pub around: f64,
    pub stays_open: Option<StaysOpen>,
}

/// How well the key of each reading explains the music.
pub fn key_standings(moment: &Moment, labels: &[Label]) -> Vec<KeyStanding> {
    let keys = &moment.keys;
    let best = best_over_passage(keys, labels);
    let standing = |label: &Label| KeyStanding {
        short_of_best: best - keys.fits[index(label)],
        around: keys.around[index(label)],
        stays_open: stays_open(keys, label, best),
    };
    labels.iter().map(standing).collect()
}

/// How many notes each reading's chord leaves unexplained over the part of the beat in which the moment falls.
pub fn unexplained_in_part(heard: &Heard, moment: &Moment, labels: &[Label]) -> Vec<usize> {
    let (slices, now) = (heard.slices(), heard.now());
    let (part, beat) = (unit(slices, now, SPANS[0]).window(), chord_window(slices, now).0.window());
    let judged = |label: &Label| Judged::of(label, &chord_tones(&moment.notes, label));
    labels.iter().map(|label| judged(label).unexplained(slices, part, beat)).collect()
}

fn index(label: &Label) -> usize {
    key_index(pitch_class(label.key.tonic), label.key.mode)
}

/// The notes of the beat that sound outside the reading's chord and stand for no member of it.
fn left_outside(standing: &Standing) -> Vec<String> {
    let stands = |note: &String| standing.stands_for.iter().any(|stand_in| stand_in.note == *note);
    standing.outside.iter().filter(|note| !stands(note)).cloned().collect()
}

/// For each reading, how much less likely its key makes the music than the best key among the readings, over the passage or
/// over the moment's segment with its neighbours, whichever suits the key better.
fn key_costs(keys: &KeyFits, labels: &[Label]) -> Vec<f64> {
    let best = |fits: &[f64; KEYS]| labels.iter().map(|l| fits[index(l)]).fold(f64::NEG_INFINITY, f64::max);
    let (passage, around) = (best(&keys.fits), best(&keys.around));
    let cost = |key: usize| (passage - keys.fits[key]).min(around - keys.around[key]);
    labels.iter().map(|label| cost(index(label))).collect()
}

/// Trial: how much less likely each key makes the music than the best of those given (`key_costs`).
pub fn costs_of_keys(moment: &Moment, keys: &[crate::theory::key::Key]) -> Vec<f64> {
    let index = |key: &crate::theory::key::Key| key_index(pitch_class(key.tonic), key.mode);
    let fits = &moment.keys;
    let best = |by: &[f64; KEYS]| keys.iter().map(|k| by[index(k)]).fold(f64::NEG_INFINITY, f64::max);
    let (passage, around) = (best(&fits.fits), best(&fits.around));
    let open = |key: usize| key == fits.main || Some(key) == fits.closed_in;
    let cost = |key: usize| match open(key) {
        true => 0.0,
        false => (passage - fits.fits[key]).min(around - fits.around[key]),
    };
    keys.iter().map(|key| cost(index(key))).collect()
}

/// A reading's chord as it is judged over a span.
struct Judged {
    /// The pitch classes of its members, as a bit set.
    chord: u16,
    /// The notes of the beat that stand for a member of it (`stand_ins`), and those members.
    stand_ins: u16,
    stood_for: u16,
}

impl Judged {
    fn of(label: &Label, standing: &Standing) -> Judged {
        let set = |names: &mut dyn Iterator<Item = &String>| {
            names.filter_map(|name| tpc_from_name(name)).fold(0, |set, note| set | 1 << pitch_class(note))
        };
        Judged {
            chord: label.chord().members().fold(0, |set, note| set | 1 << pitch_class(note)),
            stand_ins: set(&mut standing.stands_for.iter().map(|stand_in| &stand_in.note)),
            stood_for: set(&mut standing.stands_for.iter().map(|stand_in| &stand_in.member)),
        }
    }

    /// How many notes the chord leaves unexplained over the slices of `window`: each pitch class outside it sounding as the
    /// window begins or struck later, once for each slice where it is struck, and each of its members that never sounds. In
    /// the slices of `beat`, a note that stands for a member counts as that member.
    fn unexplained(&self, slices: &[Slice], window: (usize, usize), beat: (usize, usize)) -> usize {
        let mut heard = 0u16;
        let mut outside = 0;
        for (at, slice) in slices.iter().enumerate().take(window.1).skip(window.0) {
            let set = |only_struck: bool| {
                let notes = slice.notes.iter().filter(|note| !only_struck || note.attacked);
                notes.fold(0u16, |set, note| set | 1 << pitch_class(note.tpc))
            };
            let (stand_ins, stood_for) =
                if (beat.0..beat.1).contains(&at) { (self.stand_ins, self.stood_for) } else { (0, 0) };
            heard |= set(false) | stood_for;
            outside += (set(at > window.0) & !(self.chord | stand_ins)).count_ones();
        }
        (outside + (self.chord & !heard).count_ones()) as usize
    }
}

/// For each reading, how many more notes its chord leaves unexplained than the best chord among the readings, over the unit
/// of `SPANS` round slice `now` where it does best, and the name of that unit: a passing chord may be labelled or left
/// inside the chord around it, so no one span decides.
fn span_costs(slices: &[Slice], now: usize, chords: &[Judged]) -> Vec<(usize, &'static str)> {
    let beat = chord_window(slices, now).0.window();
    let mut least = vec![(usize::MAX, ""); chords.len()];
    for level in SPANS {
        let window = unit(slices, now, level).window();
        let is_whole_bar = level == 3 && window == unit(slices, now, 4).window();
        let name = match level {
            1 => "part of the beat",
            2 => "beat",
            3 if !is_whole_bar => "half bar",
            _ => "bar",
        };
        let unexplained: Vec<usize> =
            chords.iter().map(|chord| chord.unexplained(slices, window, beat)).collect();
        let best = unexplained.iter().copied().min().unwrap_or(0);
        for (least, count) in least.iter_mut().zip(unexplained) {
            if count - best < least.0 {
                *least = (count - best, name);
            }
        }
    }
    least
}

/// Why a reading is offered beside the cheapest: it costs this much more, within one change of key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affordable {
    pub more: f64,
}

/// Why a reading is not offered beside the cheapest: it costs this much more, a change of key or beyond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooCostly {
    pub more: f64,
}

impl Reason for TooCostly {
    fn rule(&self) -> &'static str {
        TOO_COSTLY.id
    }
}

/// Readings with what each costs, decided by whether they can compete with the cheapest.
pub type ByCost<T> = Decided<(T, Cost), Affordable, TooCostly>;

/// Decides which readings can compete with the cheapest: those that cost at most a change of key more.
pub fn by_cost<T>(readings: Vec<T>, costs: Vec<Cost>) -> ByCost<T> {
    let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    Decided::each(readings.into_iter().zip(costs), |(_, cost)| {
        let more = cost.total() - least;
        fails(more >= margin(), || TooCostly { more })?;
        Ok(Affordable { more })
    })
}

/// The readings that cost too much, each with the reason in one sentence, against the first of the cheapest.
pub fn reasons<T>(decided: &ByCost<T>, label: impl Fn(&T) -> Label) -> Vec<(&T, String)> {
    let kept = decided.kept.iter().map(|((reading, cost), _)| (label(reading), cost));
    let Some((best, least)) = kept.min_by(|a, b| a.1.total().total_cmp(&b.1.total())) else { return vec![] };
    let gone = decided.left_out.iter().map(|((reading, cost), _)| (reading, cost));
    gone.map(|(reading, cost)| (reading, reason((&label(reading), cost), (&best, least)))).collect()
}

/// Says in one sentence why a reading is not offered: how much more it costs than the cheapest and what makes up the
/// difference.
fn reason((label, cost): (&Label, &Cost), (best, least): (&Label, &Cost)) -> String {
    let name = |label: &Label| format!("{} in {}", label.figure(), label.key.name());
    let (mut dearer, mut cheaper): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut part = |amount: f64, more: String, less: String| {
        if amount >= 0.05 {
            dearer.push(format!("{amount:.1} for {more}"));
        } else if amount <= -0.05 {
            cheaper.push(format!("{:.1} less for {less}", -amount));
        }
    };
    let notes = |here: usize, there: usize, which: &str| match here.abs_diff(there) {
        1 => format!("1 {which} note"),
        n => format!("{n} {which} notes"),
    };
    let amount = |here: usize, there: usize| NOTE.ln() * (here as f64 - there as f64);
    let names =
        if cost.outside.is_empty() { String::new() } else { format!(" ({})", cost.outside.join(", ")) };
    let on_beat = |which: &str| notes(cost.on_beat, least.on_beat, which);
    part(
        amount(cost.on_beat, least.on_beat),
        format!("{} outside its chord on the beat{names}", on_beat("more")),
        format!("{} outside its chord on the beat", on_beat("fewer")),
    );
    let over_span = |which: &str| notes(cost.over_span, least.over_span, which);
    part(
        amount(cost.over_span, least.over_span),
        format!("{} left unexplained over the {}, where its chord does best", over_span("more"), cost.span),
        format!("{} left unexplained over the {}", over_span("fewer"), cost.span),
    );
    part(cost.key - least.key, "a less likely key".to_string(), "a likelier key".to_string());
    part(
        STEP.ln() * (f64::from(cost.steps) - f64::from(least.steps)),
        "a chord further from the tonic of its key".to_string(),
        "a chord nearer the tonic of its key".to_string(),
    );
    let but = if cheaper.is_empty() { String::new() } else { format!(", though {}", cheaper.join(" and ")) };
    format!(
        "{} costs {:.1} more to believe than {}, over the {:.1} of a change of key: {}{but}.",
        name(label),
        cost.total() - least.total(),
        name(best),
        margin(),
        dearer.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::decision::switch;
    use crate::offers::order::StandIn;
    use crate::pitch::Tpc;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    /// Slices of a quarter note in 4/4, each sounding the notes given, all struck, the first in the bass.
    fn beats(chords: &[&[&str]]) -> Vec<Slice> {
        let slice = |(index, names): (usize, &&[&str])| {
            let note = |(voice, name): (usize, &&str)| SliceNote {
                tpc: tpc(name),
                midi: 48 + voice as i32,
                attacked: true,
                onset_level: 2,
                part: 0,
                voice: voice as u16,
                melody: false,
            };
            Slice {
                start: index as f64,
                duration: 1.0,
                notes: names.iter().enumerate().map(note).collect(),
                measure: index / 4,
                metric_level: [4, 2, 3, 2][index % 4],
                phrase: 0,
                key_signature: None,
                replaces_ending: None,
                crossed: vec![],
            }
        };
        chords.iter().enumerate().map(slice).collect()
    }

    fn reading(key: (&str, Mode), goal: Option<(&str, Mode)>, chord: (&str, Quality)) -> Label {
        let key_of = |(tonic, mode): (&str, Mode)| Key::new(tpc(tonic), mode);
        Label::new(key_of(key), goal.map(key_of), Chord::new(tpc(chord.0), chord.1), tpc(chord.0))
    }

    const C: (&str, Mode) = ("C", Mode::Major);
    const G: (&str, Mode) = ("G", Mode::Major);
    const D: (&str, Mode) = ("D", Mode::Major);

    fn cost(on_beat: usize, over_span: usize, key: f64, steps: u32) -> Cost {
        Cost { on_beat, outside: vec![], over_span, span: "beat", key, steps }
    }

    /// Four unexplained notes cost a little more than a change of key and three less, and the cheapest reading stays however
    /// much it costs.
    #[test]
    fn a_reading_may_cost_a_change_of_key_more_than_the_cheapest() {
        assert!((margin() - 9.348).abs() < 0.001);
        let kept = |costs: Vec<Cost>| {
            let places = (0..costs.len()).collect();
            by_cost(places, costs).kept.into_items().into_iter().map(|((place, _), _)| place).collect()
        };
        let readings: Vec<usize> =
            kept(vec![cost(3, 3, 0.0, 2), cost(5, 4, 0.0, 2), cost(5, 5, 0.0, 2), cost(3, 3, 9.4, 2)]);
        assert_eq!(readings, [0, 1]);
        assert_eq!(kept(vec![cost(9, 9, 30.0, 5)]), [0]);
    }

    #[test]
    fn a_reading_left_out_for_its_cost_is_kept_with_that_rule_switched_off() {
        let decide = || by_cost(vec!["cheap", "dear"], vec![cost(0, 0, 0.0, 0), cost(9, 9, 30.0, 5)]);
        assert_eq!(decide().left_out.len(), 1);
        assert_eq!(switch::without(TOO_COSTLY.id, decide).kept.len(), 2);
    }

    /// A chord that passes within the half bar is explained over its own beat, and the chord around it over the half bar.
    #[test]
    fn a_chord_is_judged_over_the_span_where_it_does_best() {
        let c = ["C", "E", "G"];
        let slices = beats(&[&c, &["D", "F", "A"], &c, &c]);
        let judged = |root: &str, quality: Quality| {
            Judged::of(&reading(C, None, (root, quality)), &Standing::default())
        };
        let chords =
            [judged("C", Quality::Major), judged("D", Quality::Minor), judged("B", Quality::Diminished)];
        let costs: Vec<usize> = span_costs(&slices, 1, &chords).into_iter().map(|(count, _)| count).collect();
        assert_eq!(costs[..2], [0, 0]);
        assert!(costs[2] > 0);
    }

    /// Over G, the C and E of a six-four move on to B and D: they stand for these in V, which leaves nothing unexplained.
    #[test]
    fn a_note_that_stands_for_a_member_counts_as_that_member() {
        let slices = beats(&[&["G", "C", "E"], &["G", "B", "D"]]);
        let stand_in = |note: &str, member: &str| StandIn { note: note.into(), member: member.into() };
        let standing =
            Standing { stands_for: vec![stand_in("C", "B"), stand_in("E", "D")], ..Standing::default() };
        let five = reading(C, None, ("G", Quality::Major));
        let count = |standing: &Standing| Judged::of(&five, standing).unexplained(&slices, (0, 1), (0, 1));
        assert_eq!((count(&Standing::default()), count(&standing)), (4, 0));
    }

    /// The costs of readings that differ only in key, their chords all alike.
    fn key_costs_in(keys: &KeyFits, labels: &[Label]) -> Vec<f64> {
        let plain = key_costs(keys, labels);
        let mut costs: Vec<Cost> = plain.into_iter().map(|key| cost(0, 0, key, 0)).collect();
        name_in_open_keys(keys, labels, &mut costs);
        costs.into_iter().map(|cost| cost.key).collect()
    }

    /// C major closes with G⁷–C, and the music goes on in G for bars: naming the chord in C, the main key and the key last
    /// closed in, still costs nothing, though the passage is far likelier in G. In D it costs, and so does another chord
    /// in C.
    #[test]
    fn a_chord_may_be_named_in_the_main_key_and_the_key_last_closed_in() {
        let (c, g7): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D", "F"]);
        let (g6, d7): (&[&str], &[&str]) = (&["B", "D", "G"], &["D", "F#", "A", "C"]);
        let slices = beats(&[[c, c, g7, g7, c, c, c, c].as_slice(), [g6, d7].repeat(12).as_slice()].concat());
        let keys = KeyFits::of_slices(&slices, slices.len() - 4, slices.len() - 1);
        let c_major = key_index(0, Mode::Major);
        assert_eq!((keys.main, keys.closed_in), (c_major, Some(c_major)));
        assert!(keys.fits[key_index(7, Mode::Major)] - keys.fits[c_major] > margin());
        let five = ("G", Quality::Major);
        let labels = [
            reading(G, None, five),
            reading(C, None, five),
            reading(D, None, five),
            reading(C, None, ("C", Quality::Major)),
        ];
        let costs = key_costs_in(&keys, &labels);
        assert_eq!(costs[..2], [0.0, 0.0]);
        assert!(costs[2] > 0.0 && costs[3] > 0.0);
    }

    /// C minor for bars, with no E natural: naming a chord in C major costs nothing beside C minor. C minor beside C major
    /// does cost.
    #[test]
    fn a_passage_in_minor_may_be_heard_in_the_parallel_major() {
        let g7: &[&str] = &["B", "D", "F", "G"];
        let (minor, major): (&[&str], &[&str]) = (&["Eb", "G", "C"], &["E", "G", "C"]);
        let opening: &[&str] = &["F", "A", "C"];
        let costs = |tonic: &[&'static str]| {
            let slices = beats(&[[opening; 8].as_slice(), [tonic, g7].repeat(8).as_slice()].concat());
            let keys = KeyFits::of_slices(&slices, 16, slices.len() - 1);
            let labels =
                [C, ("C", Mode::Minor)].map(|key| reading(key, None, ("G", Quality::DominantSeventh)));
            key_costs_in(&keys, &labels)
        };
        assert_eq!(costs(minor), [0.0, 0.0]);
        let in_major = costs(major);
        assert_eq!(in_major[0], 0.0);
        assert!(in_major[1] > 0.0);
    }

    /// V⁷/ii in C lies a step beyond ii, and a chord with a note outside the key farther than any of its own.
    #[test]
    fn a_reading_lies_as_far_from_the_tonic_as_its_chord() {
        let steps = |goal, chord| chords::steps_of(&reading(C, goal, chord));
        assert_eq!(steps(None, ("C", Quality::Major)), 0);
        assert_eq!(steps(None, ("G", Quality::DominantSeventh)), 1);
        assert_eq!(steps(Some(("D", Mode::Minor)), ("A", Quality::DominantSeventh)), 3);
        assert_eq!(steps(None, ("G", Quality::Minor)), 5);
    }

    #[test]
    fn the_reason_names_what_makes_a_reading_dearer() {
        let labels = [reading(C, None, ("C", Quality::Major)), reading(G, None, ("A", Quality::Minor))];
        let dear = Cost { outside: vec!["C".into(), "G".into()], span: "half bar", ..cost(2, 2, 0.4, 2) };
        let decided = by_cost(labels.to_vec(), vec![cost(0, 0, 0.0, 0), dear]);
        let left_out = reasons(&decided, |label| *label);
        assert_eq!(left_out.len(), 1);
        assert_eq!(
            left_out[0].1,
            "ii in G costs 12.5 more to believe than I in C, over the 9.3 of a change of key: 5.0 for 2 more notes outside \
             its chord on the beat (C, G), 5.0 for 2 more notes left unexplained over the half bar, where its chord does best, \
             0.4 for a less likely key, 2.2 for a chord further from the tonic of its key."
        );
    }
}
