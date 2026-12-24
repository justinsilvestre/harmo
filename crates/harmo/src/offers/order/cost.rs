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
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::beat::unit;
use crate::pitch::{pitch_class, tpc_from_name, tpc_name};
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
              suits the chord best. In both counts, a bass is one more where only other members of the chord sound lowest. Key: how much less likely the reading's key makes the music than the best key offered, \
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
    provenance: "measured by the bench against main dc38b350 on tune, 975 pieces: 3.39 poor readings a moment against 7.65, an \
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
    /// The notes of the moment's beat that count as outside the chord (`chord_tones`), and the bass where another member
    /// of the chord sounds lowest in its place (`Judged::is_over_another_member`).
    pub on_beat: usize,
    /// Whether the bass is one of them.
    pub is_bass_silent: bool,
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
    pub fn total(&self) -> f64 {
        NOTE.ln() * (self.on_beat + self.over_span) as f64 + self.key + STEP.ln() * f64::from(self.steps)
    }
}

/// How much more than the cheapest reading one may cost and still be offered: a change of key in the key model.
pub fn margin() -> f64 {
    -KeyTerms::change()
}

/// What each reading costs to believe at the moment heard, compared with the others given.
pub fn costs(heard: &Heard, moment: &Moment, labels: &[Label]) -> Vec<Cost> {
    crate::engine::unscored::touched("cost of a reading");
    let standings: Vec<Standing> = labels.iter().map(|label| chord_tones(&moment.notes, label)).collect();
    let chords: Vec<Judged> =
        labels.iter().zip(&standings).map(|(label, standing)| Judged::of(label, standing)).collect();
    let (slices, now) = (heard.slices(), heard.now());
    let spans = span_costs(slices, now, &chords);
    let beat = chord_window(slices, now).0.window();
    let keys = key_costs(&moment.keys, labels);
    let cost = |at: usize| {
        let ((outside, _), (over_span, span)) = (standings[at].outside_chord(), spans[at]);
        let is_bass_silent = chords[at].is_over_another_member(slices, beat);
        Cost {
            on_beat: outside + usize::from(is_bass_silent),
            is_bass_silent,
            outside: left_outside(&standings[at]),
            over_span,
            span,
            key: keys[at],
            steps: chords::steps_of(&labels[at]),
        }
    };
    let mut costs: Vec<Cost> = (0..labels.len()).map(cost).collect();
    name_in_open_keys(&moment.keys, labels, &mut costs);
    costs
}

/// Takes away the cost of the key where a reading names the chord of the cheapest reading in a key that stays open beside
/// the cheapest one's (`is_open`): which key names a chord, the one visited or the one around it, is then for the listener
/// to decide.
fn name_in_open_keys(keys: &KeyFits, labels: &[Label], costs: &mut [Cost]) {
    let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    let cheapest: Vec<_> = labels
        .iter()
        .zip(&*costs)
        .filter(|(_, cost)| cost.total() - least < 1e-9)
        .map(|(label, _)| chords::identity(label.chord()))
        .collect();
    let passage = labels.iter().map(|label| keys.fits[index(label)]).fold(f64::NEG_INFINITY, f64::max);
    for (label, cost) in labels.iter().zip(costs) {
        if is_open(keys, label, passage) && cheapest.contains(&chords::identity(label.chord())) {
            cost.key = 0.0;
        }
    }
}

/// Whether a reading's key stays open whatever key the music visits: the main key and the key last closed in, within which
/// the keys visited since may be heard as tonicized, and the parallel major where the best key of the passage, which fits it
/// as `passage` says, is minor, which may be heard as the major with borrowed chords.
fn is_open(keys: &KeyFits, label: &Label, passage: f64) -> bool {
    let key = index(label);
    let is_borrowing = label.key.mode == Mode::Major && keys.fits[key ^ 1] >= passage;
    key == keys.main || Some(key) == keys.closed_in || is_borrowing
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

/// A reading's chord as it is judged over a span.
struct Judged {
    /// The pitch classes of its members, as a bit set.
    chord: u16,
    /// The notes of the beat that stand for a member of it (`stand_ins`), and those members.
    stand_ins: u16,
    stood_for: u16,
    /// The pitch class of the bass it is named over.
    bass: u8,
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
            bass: pitch_class(label.bass()),
        }
    }

    /// How many notes the chord leaves unexplained over the slices of `window`: each pitch class outside it sounding as the
    /// window begins or struck later, once for each slice where it is struck, each of its members that never sounds, and its
    /// bass where another member sounds lowest in its place. In the slices of `beat`, a note that stands for a member counts
    /// as that member.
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
        let is_bass_silent = self.is_over_another_member(slices, window);
        (outside + (self.chord & !heard).count_ones()) as usize + usize::from(is_bass_silent)
    }

    /// Reports whether members of the chord sound lowest in the slices of `window` and its bass is none of them, so that the
    /// listener has to supply the bass that the reading names.
    fn is_over_another_member(&self, slices: &[Slice], window: (usize, usize)) -> bool {
        let lowest = slices.iter().take(window.1).skip(window.0).filter_map(Slice::bass);
        let members = lowest.fold(0u16, |set, note| set | 1 << pitch_class(note.tpc)) & self.chord;
        members != 0 && members & 1 << self.bass == 0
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

/// Which readings can compete with the cheapest: those that cost at most a change of key more.
pub fn affordable(costs: &[Cost]) -> Vec<bool> {
    let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    costs.iter().map(|cost| cost.total() - least < margin()).collect()
}

/// A reading left out, with the reason in one sentence.
pub type LeftOut = (Label, String);

/// The readings that cost too much, each with the reason why it is not offered.
pub fn left_out(labels: &[Label], costs: &[Cost]) -> Vec<LeftOut> {
    let cheapest = (0..costs.len()).min_by(|&a, &b| costs[a].total().total_cmp(&costs[b].total()));
    let Some(cheapest) = cheapest else { return vec![] };
    let kept = affordable(costs);
    let gone = (0..labels.len()).filter(|&at| !kept[at]);
    gone.map(|at| (labels[at], reason((&labels[at], &costs[at]), (&labels[cheapest], &costs[cheapest]))))
        .collect()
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
    let silent =
        cost.is_bass_silent.then(|| format!("its bass {}, not heard as the bass", tpc_name(label.bass())));
    let named: Vec<String> = cost.outside.iter().cloned().chain(silent).collect();
    let names = if named.is_empty() { String::new() } else { format!(" ({})", named.join(", ")) };
    let on_beat = |which: &str| notes(cost.on_beat, least.on_beat, which);
    part(
        amount(cost.on_beat, least.on_beat),
        format!("{} left unexplained on the beat{names}", on_beat("more")),
        format!("{} left unexplained on the beat", on_beat("fewer")),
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
        Cost { on_beat, is_bass_silent: false, outside: vec![], over_span, span: "beat", key, steps }
    }

    /// Four unexplained notes cost a little more than a change of key and three less, and the cheapest reading stays however
    /// much it costs.
    #[test]
    fn a_reading_may_cost_a_change_of_key_more_than_the_cheapest() {
        assert!((margin() - 9.348).abs() < 0.001);
        assert_eq!(
            affordable(&[cost(3, 3, 0.0, 2), cost(5, 4, 0.0, 2), cost(5, 5, 0.0, 2), cost(3, 3, 9.4, 2)]),
            [true, true, false, false]
        );
        assert_eq!(affordable(&[cost(9, 9, 30.0, 5)]), [true]);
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

    /// C–E–G over C on the first half bar and over E on the second: over C, the bass has to be supplied on beat 3 but not
    /// over the bar. A note outside the chord in the bass takes no member's place.
    #[test]
    fn a_bass_that_another_member_replaces_counts_as_a_note() {
        let slices = beats(&[&["C", "E", "G"], &["C", "G"], &["E", "G", "C"], &["F", "G"]]);
        let over_c = Judged::of(&reading(C, None, ("C", Quality::Major)), &Standing::default());
        assert!(over_c.is_over_another_member(&slices, (2, 3)));
        assert!(!over_c.is_over_another_member(&slices, (0, 4)));
        assert!(!over_c.is_over_another_member(&slices, (3, 4)));
    }

    #[test]
    fn the_reason_names_what_makes_a_reading_dearer() {
        let labels = [reading(C, None, ("C", Quality::Major)), reading(G, None, ("A", Quality::Minor))];
        let dear = Cost { outside: vec!["C".into(), "G".into()], span: "half bar", ..cost(2, 2, 0.4, 2) };
        let left_out = left_out(&labels, &[cost(0, 0, 0.0, 0), dear]);
        assert_eq!(left_out.len(), 1);
        assert_eq!(
            left_out[0].1,
            "ii in G costs 12.5 more to believe than I in C, over the 9.3 of a change of key: 5.0 for 2 more notes left \
             unexplained on the beat (C, G), 5.0 for 2 more notes left unexplained over the half bar, where its chord does best, \
             0.4 for a less likely key, 2.2 for a chord further from the tonic of its key."
        );
    }
}
