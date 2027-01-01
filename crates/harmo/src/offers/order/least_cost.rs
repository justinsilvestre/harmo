//! What speaks against each reading offered, by which they are ranked (docs/design/listener-state.md, "The order of the readings
//! offered").
//!
//! A reading such as "I in C" answers two questions, which chord sounds and which key the music is in, and is believed only with
//! both answers. So what speaks against the chord and what speaks against the key are kept as two amounts, and their sum ranks the
//! reading. That whatever speaks against a chord adds up is Temperley's model of root-finding: each ornamental note "carries a
//! small penalty and these are summed" (2001, p. 161), as are the scores of all its rules (p. 156). His key model adds log
//! probabilities too (2007, pp. 83–90). That the two amounts are added to one another is our step: he solves the two problems
//! apart (2001, p. 138).
//!
//! Each finding against a chord is something the listener has to accept without support from the notes, and costs as much as a
//! note left unexplained (`cost::NOTE`). `cost` prices the readings to decide which to offer, and takes for each the account that
//! suits it best; here every reading is priced by the same account.
//!
//! The key may choose between chords that the notes leave open. It may not put another chord before one that the notes state in
//! full (`by_list`).

use super::against::against_chord;
use super::spans::Judged;
use super::{CHORD_TONES, COMPLETE, Comparison, Moment, Standing, compare, key_index};
use crate::engine::rule::{Citation, Principle};
use crate::pitch::pitch_class;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, CAPLIN_2024, KRUMHANSL_1990, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::theory::label::Label;
use serde::Serialize;

/// The least that speaks against a reading, its chord and its key together.
pub const LEAST_COST: Comparison = Comparison {
    id: "order.least_cost",
    summary: "Lists first the reading with the least against it. What speaks against its chord and what speaks against its key \
              are two amounts, and a reading needs both answers, so they are added. Against the chord: each thing that the \
              other comparisons find against it costs ln 12, as much as naming a note that nothing explains, one of twelve: \
              each note outside the chord on the beat, and one more where its seventh chord is not borne out \
              (order.chord_tones); a note outside it that each time moves on at once by step to a member of it costs only \
              ln 4, since the step names it, one of four, up or down by a semitone or a tone; each of those notes that is \
              strong and doesn't move on by step (order.nonchord_tones); each member that doesn't sound (order.complete); a \
              chord no more stable than a six-four (order.six_four); an essential note left out (order.essential_notes); and \
              another bass than the lowest note at the beat's onset (order.bass). Another chord than one that is heard just \
              before and again just after costs two notes, one for the change away and one for the change back. An inversion costs nothing by itself \
              (order.position). Each note left unexplained round the moment costs as much, on average over the part of the \
              beat, the beat, and the half bar, or the bar where it has two or three beats, since nothing says which of these \
              the chord lasts; a member that doesn't count as the chord's own on the beat doesn't count there either. So a \
              note counts more than once where more than one of these is true of it. The chord also costs ln 3 for each step it \
              lies from the tonic of the key that fits the music best, whichever key the reading names it in, since how the \
              chords heard sit in each key has already counted in the fit of the key. Against the key: how much less likely it \
              makes the music heard than the likeliest key does (order.key_fit), a key put before another no more than that \
              one. Where that is more than one change of key costs, the music goes to the key and comes back from it, and the \
              change back isn't counted. The key may choose between chords that the notes leave open, but not put another chord \
              before one that they state in full: where a chord takes in every note of the beat, sounds whole and has less \
              against it, a chord that leaves one of those notes outside, one that doesn't move on by step to a member, comes \
              after it. The other comparisons decide in turn only between readings with as much against them.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "for the chord alone: p. 161 (\"since each ornamental dissonance carries a small penalty and these are \
                      summed, the penalty for three ornamental tones in combination can be quite high\"); p. 156 (a root analysis \
                      is scored \"by evaluating each segment of the analysis, and summing their scores\"); pp. 153–154 (HPR 4: \
                      \"Prefer ornamental dissonances that are closely followed by an event a step or half-step away in pitch \
                      height\", though \"there is always a preference for considering events as chord-tones\"); pp. 150–151 (HPR \
                      2 and the length of chord-spans); pp. 327–328 (harmonic analysis as \"a search for a parsimonious encoding \
                      of musical input\": a chord label chooses the \"alphabet\" of notes \"most appropriate for encoding the \
                      pitches of the segment\")",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "for the key alone: pp. 83–90 (the key model, whose log probabilities are added)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 138 (\"Roman numeral analysis can be broken down into two problems: root-finding and key-finding\")",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "p. 150 (E–G \"can imply either a C major chord or an E minor chord; in a C major key context, the root is \
                      surely more likely to be C\")",
        },
        Citation {
            source: KRUMHANSL_1990,
            locator: "p. 56 (the dominant's root as the third overtone of the tonic)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "for a chord that comes back: p. 149 (\"prefer to give each segment the same root as previous or following \
                      segments\"), pp. 150 and 156 (each change of root counts against an analysis, the more so on a weak beat)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 23–24 (a harmony prolonged \"by means of one or more subordinate harmonies\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "for the dominant and the tonic over their roots: p. 335 (\"1̂ and 5̂ are such strong scale degrees that their \
                      harmonic force can be felt even when they do not support a ⁵₃ chord\"; iii⁶ \"can function as a decoration \
                      of or substitute for V\")",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 59–60 (at a cadence the dominant \"must initially appear, and then remain, in root position\", and the \
                      last tonic is \"a consonant triad in root position\")",
        },
    ],
    principles: &[
        Principle {
            about: "least_cost",
            text: "No single consideration decides which chord is heard. Each note that a chord doesn't explain and each of its own \
                   notes that doesn't sound speaks against it a little, and these add up.",
            citation: 0,
            pages: "pp. 156, 161",
        },
        Principle {
            about: "two_questions",
            text: "A reading such as I in C answers two questions: which chord sounds, and which key the music is in.",
            citation: 2,
            pages: "p. 138",
        },
        Principle {
            about: "key_decides",
            text: "Where the notes leave the chord open, the key helps to decide: E and G alone may be C major or E minor, and in \
                   C major they are more likely C major.",
            citation: 3,
            pages: "p. 150",
        },
        Principle {
            about: "returning",
            text: "Where a chord is heard just before and again just after a short, weaker stretch, another chord there means two \
                   changes of chord, and listeners prefer to hear few.",
            citation: 5,
            pages: "pp. 149–150",
        },
        Principle {
            about: "over_dominant",
            text: "While the bass stays on the root of the dominant, listeners go on hearing the dominant, and other notes above \
                   it mostly decorate it.",
            citation: 7,
            pages: "p. 335",
        },
        Principle {
            about: "cadence_dominant",
            text: "At a cadence the dominant stands over its root in the bass just before the tonic, so a listener who hears the \
                   bass go to the tonic hears the dominant there.",
            citation: 8,
            pages: "pp. 59–60",
        },
        Principle {
            about: "cadence_tonic",
            text: "A cadence ends with the tonic chord over its root, so a listener who has heard the dominant go to the tonic in \
                   the bass hears the tonic chord there.",
            citation: 8,
            pages: "p. 60",
        },
    ],
    provenance: "measured by the expected order figures against the comparisons deciding in turn (main 1982c054) on tune, \
                 975 pieces: an acceptable whole reading first at 79.21% of the music against 78.01%, among the first two \
                 at 86.91% against 85.19%, the chord alone first 1.26 points more often, the key alone 0.19 points, and \
                 0.105 fewer doubtful readings before the first acceptable one a moment; no expected figure worse in any set \
                 or collection; the readings offered the same at every moment. In a blind sample of 149 places, two judges \
                 each, taken before the key was kept from overruling a chord stated in full, the reading put first was \
                 wrong in 21% of the verdicts and the one displaced in 35%. At 22 places where the key had overruled a \
                 chord stated in full, the judges put that chord ahead in 59% and the other in 25%. The chord that comes back, \
                 against joined-changes 1b9a2dd8: an acceptable whole reading first at 80.76% against 80.63%, the chord alone \
                 first 0.15 points more often, the readings offered the same at every moment; worse in one collection of ten, \
                 the preludes of the Well-Tempered Clavier, among the first two by 0.17 points. The dominant and the tonic of a cadence over their roots, against main \
                 d077440e: an acceptable whole reading first 0.06 points more often, the chord alone first 0.07 points; in a \
                 blind sample of 40 places the reading put first was better at 32 and the one displaced at 5; without the \
                 change for an inversion of the dominant or the ii or IV of the next key, and against main 932a9249, 0.05 and \
                 0.06 points",
};

/// Amounts closer than this are the same.
const EVEN: f64 = 1e-6;

/// What speaks against a reading, its chord and its key apart, as natural logarithms.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WholeCost {
    /// All that speaks against its chord: the amounts of `Standing::against`.
    pub chord: f64,
    /// What speaks against its key (`KeyFits::shortfall`).
    pub key: f64,
    /// Both together.
    pub total: f64,
    /// The reading it comes after since that one's chord is stated in full, where its key would put it before (`by_list`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<Behind>,
    /// Which question puts it after the reading ranked first; none for that one and those level with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<Question>,
}

/// A reading whose chord the notes state in full, for another that comes after it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Behind {
    /// Its place in the list compared, from 0.
    pub place: usize,
    /// All that speaks against it.
    pub total: f64,
}

/// Which question tells two readings apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    /// Which chord sounds: the chord has more against it, and the key no less or not enough less to make up for it.
    Chord,
    /// Which key the music is in, likewise.
    Key,
    /// The chord and the key both have more against them.
    Both,
    /// Which chord sounds: the key would decide otherwise, but the notes state another chord in full (`Behind`).
    StatedChord,
}

impl WholeCost {
    /// Where the reading comes: at its own total, or just after the reading it comes behind.
    pub fn place(&self) -> (f64, bool, f64) {
        (self.behind.map_or(self.total, |other| other.total), self.behind.is_some(), self.total)
    }

    /// Which question puts this reading after `first`, which comes before it.
    fn decided_after(&self, first: &WholeCost) -> Option<Question> {
        let (chord, key) = (self.chord - first.chord, self.key - first.key);
        match (chord > EVEN, key > EVEN) {
            _ if self.behind.is_some() && self.total <= first.total => Some(Question::StatedChord),
            (true, true) => Some(Question::Both),
            (true, false) => Some(Question::Chord),
            (false, true) => Some(Question::Key),
            (false, false) => None,
        }
    }
}

/// Adds up what speaks against a reading's chord and against its key, given what the other comparisons found.
pub fn least_cost(moment: &Moment, label: &Label, found: &[Standing]) -> Standing {
    let around = moment.spans.unexplained_on_average(&Judged::as_heard(label, &found[0]));
    let against = against_chord(moment, label, found, &around);
    let chord: f64 = against.iter().map(|one| one.amount).sum();
    let key = moment.keys.shortfall(key_index(pitch_class(label.key.tonic), label.key.mode));
    let cost = WholeCost {
        chord: rounded(chord),
        key: rounded(key),
        total: rounded(chord + key),
        behind: None,
        decided_by: None,
    };
    Standing {
        comparison: LEAST_COST.id,
        kind: "least_cost",
        cost: Some(cost),
        against,
        ..Standing::default()
    }
}

/// Finds what a reading's place owes to the others of the list.
///
/// The key may not put another chord before one that the notes state in full. A chord is stated in full where it takes in every
/// note of the beat and all its members sound. A reading whose chord leaves one of those notes plainly unexplained and has more
/// against it comes after the first reading with such a chord, however well its key fits. A note is not plainly unexplained that
/// stands for a member or moves on by step to one. A chord stated in full leaves nothing unexplained, so it never comes after
/// another for this reason, and the order stays consistent.
///
/// Then finds which question puts each reading after the one ranked first.
pub fn by_list(standings: &mut [Vec<Standing>]) {
    let costs: Vec<WholeCost> = standings.iter().filter_map(|found| found[0].cost).collect();
    let stated: Vec<usize> = (0..costs.len()).filter(|&at| is_stated_in_full(&standings[at])).collect();
    for (found, cost) in standings.iter_mut().zip(&costs) {
        if !leaves_a_plain_note(found) {
            continue;
        }
        let ahead = stated.iter().filter(|&&other| costs[other].chord < cost.chord - EVEN);
        let first = ahead.min_by(|&&a, &&b| costs[a].total.total_cmp(&costs[b].total));
        let behind = first.map(|&place| Behind { place, total: costs[place].total });
        if let Some(own) = &mut found[0].cost {
            own.behind = behind.filter(|other| other.total >= own.total);
        }
    }
    let Some(first) = standings.iter().min_by(|a, b| compare(a, b)).and_then(|found| found[0].cost) else {
        return;
    };
    for own in standings.iter_mut().filter_map(|found| found[0].cost.as_mut()) {
        own.decided_by = own.decided_after(&first);
    }
}

fn of<'s>(found: &'s [Standing], comparison: &Comparison) -> Option<&'s Standing> {
    found.iter().find(|standing| standing.comparison == comparison.id)
}

/// Whether the notes of the beat state the reading's chord in full: it takes them all in, and all its members sound.
fn is_stated_in_full(found: &[Standing]) -> bool {
    of(found, &CHORD_TONES).is_some_and(|tones| tones.outside_chord().0 == 0)
        && of(found, &COMPLETE).is_some_and(|complete| complete.missing_members() == 0)
}

/// Whether the reading leaves a note of the beat outside its chord that neither stands for a member nor moves on by step to one.
fn leaves_a_plain_note(found: &[Standing]) -> bool {
    of(found, &CHORD_TONES)
        .is_some_and(|tones| tones.outside.len() > tones.stands_for.len() + tones.ornamental.len())
}

/// Leaves out the last digits, which depend on the order in which the amounts were added.
fn rounded(amount: f64) -> f64 {
    (amount * 1e9).round() / 1e9
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::against::Reason;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::offers::order::{BeatNotes, KeyFits, SixFours, compare, deciding, spans::Spans, standings};
    use crate::theory::chord::Quality;

    const NOTHING: WholeCost = WholeCost { chord: 0.0, key: 0.0, total: 0.0, behind: None, decided_by: None };

    /// Quarter notes in C major, given the notes of each, as heard at the beat `now`.
    fn moment(chords: &[&[&str]], now: usize) -> Moment {
        let slices = beats(chords);
        let beat = crate::offers::beat::unit(&slices, now, crate::offers::beat::BEAT_LEVEL);
        Moment {
            notes: BeatNotes::in_window(&slices, beat),
            spans: Spans::of(&slices, now),
            keys: KeyFits::of_slices(&slices, now, slices.len() - 1),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        }
    }

    /// How often each reason counts against a reading in C major, and all that speaks against it.
    fn against(moment: &Moment, chord: (&str, Quality)) -> (Vec<(Reason, f64)>, f64) {
        let found = standings(moment, &[reading(C, None, chord)]).remove(0).remove(0);
        let listed = found.against.iter().map(|one| (one.about, one.times)).collect();
        (listed, found.cost.expect("a cost").total)
    }

    /// C, E and G last a bar. I in C leaves nothing to accept. V lacks its B and D, leaves C and E outside, both struck again on
    /// each beat without a step onward, and is over another bass.
    #[test]
    fn whatever_the_comparisons_find_is_added_up() {
        let c: &[&str] = &["C", "E", "G"];
        let moment = moment(&[c, c, c, c], 0);
        assert_eq!(against(&moment, ("C", Quality::Major)), (vec![], 0.0));
        let (listed, total) = against(&moment, ("G", Quality::Major));
        let expected = [
            (Reason::Outside, 2.0),
            (Reason::Unconvincing, 2.0),
            (Reason::Missing, 2.0),
            (Reason::Bass, 1.0),
            (Reason::AroundOutside, 8.0 / 3.0),
            (Reason::AroundMissing, 2.0),
            (Reason::Steps, 1.0),
        ];
        assert_eq!(listed, expected);
        assert!((total - ((7.0 + 14.0 / 3.0) * 12f64.ln() + 3f64.ln())).abs() < 1e-6);
    }

    /// A note outside the chord that steps on to a member costs ln 4 in place of ln 12.
    #[test]
    fn a_note_that_steps_on_to_a_member_costs_less() {
        let moment = moment(&[&["C", "E", "G"]], 0);
        let tones = |ornamental: Vec<String>| Standing {
            kind: "chord_tones",
            outside: vec!["A".into()],
            ornamental,
            ..Standing::default()
        };
        let total = |found| {
            least_cost(&moment, &reading(C, None, ("C", Quality::Major)), &[found]).cost.unwrap().total
        };
        assert!((total(tones(vec![])) - 12f64.ln()).abs() < 1e-6);
        assert!((total(tones(vec!["A".into()])) - 4f64.ln()).abs() < 1e-6);
    }

    /// G–B–D lies one step from the tonic in C major, the likeliest key, also where it is named I in G: how it sits in each key
    /// counts in the fit of the key alone.
    #[test]
    fn the_steps_are_counted_in_the_likeliest_key() {
        let (c, g): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D"]);
        let moment = moment(&[c, &["F", "A", "C"], g, c], 2);
        let five = reading(C, None, ("G", Quality::Major));
        let one = reading(("G", crate::theory::key::Mode::Major), None, ("G", Quality::Major));
        let found = standings(&moment, &[five, one]);
        let steps = |at: usize| found[at][0].against.last().map(|one| (one.about, one.in_key.clone()));
        assert_eq!(steps(0), Some((Reason::Steps, Some(("C".to_string(), "pulling")))));
        assert_eq!(steps(0), steps(1));
    }

    /// A reading that takes in fewer notes on the beat comes first where it costs less in all, and the notes on the beat decide
    /// only between readings that cost the same.
    #[test]
    fn a_note_more_on_the_beat_may_be_outweighed() {
        let held = Standing { kind: "least_cost", ..Standing::default() };
        let with = |total: f64, outside: usize| {
            let cost = WholeCost { total, chord: total, ..NOTHING };
            let notes = vec!["A".to_string(); outside];
            let tones = Standing { kind: "chord_tones", outside: notes, ..Standing::default() };
            vec![Standing { comparison: LEAST_COST.id, cost: Some(cost), ..held.clone() }, tones]
        };
        let (cheaper, dearer) = (with(5.0, 1), with(6.0, 0));
        assert!(compare(&cheaper, &dearer).is_lt());
        assert_eq!(deciding(&cheaper, &dearer).map(|found| found.comparison), Some(LEAST_COST.id));
        assert!(compare(&with(5.0, 1), &with(5.0, 0)).is_gt());
    }

    /// A reading with the given amounts against its chord and its key, and the notes it leaves outside.
    fn found(chord: f64, key: f64, outside: &[&str], ornamental: &[&str]) -> Vec<Standing> {
        let names = |notes: &[&str]| notes.iter().map(|note| note.to_string()).collect();
        let cost = WholeCost { chord, key, total: chord + key, ..NOTHING };
        let (outside, ornamental) = (names(outside), names(ornamental));
        vec![
            Standing {
                comparison: LEAST_COST.id,
                kind: "least_cost",
                cost: Some(cost),
                ..Standing::default()
            },
            Standing {
                comparison: CHORD_TONES.id,
                kind: "chord_tones",
                outside,
                ornamental,
                ..Standing::default()
            },
            Standing { comparison: COMPLETE.id, kind: "complete", ..Standing::default() },
        ]
    }

    /// Schubert, "Im Dorfe", m. 42: B♭–D–F–G♯ sounds after two bars in B♭ major. The German sixth in D takes in all four notes,
    /// and I in B♭ leaves out the G♯, so the key of B♭ doesn't put it first.
    #[test]
    fn the_key_puts_no_chord_before_one_stated_in_full() {
        let mut list = [found(7.5, 0.0, &["G#"], &[]), found(5.5, 5.6, &[], &[])];
        by_list(&mut list);
        assert!(compare(&list[1], &list[0]).is_lt());
        let one = list[0][0].cost.expect("a cost");
        assert_eq!(one.behind, Some(Behind { place: 1, total: 11.1 }));
        assert_eq!(one.decided_by, Some(Question::StatedChord));
        assert_eq!(list[1][0].cost.expect("a cost").decided_by, None);
    }

    /// Where the note left out steps on to a member of the chord, or the stated chord has as much against it as a chord, the notes
    /// leave the chord open and the key decides.
    #[test]
    fn the_key_decides_between_chords_left_open() {
        for one in [found(5.0, 0.0, &["A"], &["A"]), found(3.0, 0.0, &["A"], &[])] {
            let mut list = [one, found(3.0, 5.6, &[], &[])];
            by_list(&mut list);
            assert!(compare(&list[0], &list[1]).is_lt());
            assert_eq!(list[0][0].cost.expect("a cost").behind, None);
            assert_eq!(list[1][0].cost.expect("a cost").decided_by, Some(Question::Key));
        }
    }

    #[test]
    fn the_question_that_decides_is_told() {
        let mut list = [found(2.0, 1.0, &[], &[]), found(4.0, 0.0, &[], &[]), found(4.0, 2.0, &[], &[])];
        by_list(&mut list);
        let decided = list.map(|found| found[0].cost.expect("a cost").decided_by);
        assert_eq!(decided, [None, Some(Question::Chord), Some(Question::Both)]);
    }
}
