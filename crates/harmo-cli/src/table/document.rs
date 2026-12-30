//! The table as a document, for one moment or for every moment of a piece. Readings and reasons are listed once and named by
//! their places in the lists, so that a piece's reasons can be counted, compared with those of another run and laid over its
//! score.

use super::beside::BesideMoment;
use super::words;
use crate::explain::trace::words::{Music, cited_apart};
use crate::reasons::Told;
use harmo::considered::{Considered, Passed, Step};
use harmo::engine::ruleset::RuleSet;
use harmo::heard::Heard;
use harmo::output::beneath::BeneathOutput;
use harmo::output::key_beneath::KeyBeneathOutput;
use harmo::output::offers::PreferredOutput;
use harmo::pitch::tpc_name;
use harmo::score::slicing::SliceNote;
use harmo::theory::label::Label;
use harmo_bench::judgements::Judged;
use serde::Serialize;
use std::collections::HashMap;

/// A step of the table, a column.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StepOutput {
    pub id: &'static str,
    pub name: &'static str,
    /// The question that the step answers.
    pub asks: &'static str,
}

/// A reading, as a run of `bench` writes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct ReadingOutput {
    pub key: String,
    pub figure: String,
    /// Its root and quality: "Bmm7".
    pub chord: String,
    /// The notes of its chord, from the root: "B D F# A".
    pub notes: String,
}

/// Why a reading passed a step, or why the step stopped it.
#[derive(Clone, Debug, Serialize)]
pub struct ReasonOutput {
    /// The place of the step in the list of steps.
    pub step: usize,
    /// Whether it stopped the reading.
    pub stops: bool,
    /// The name of the rule that decided, the same wherever it decides.
    pub rule: &'static str,
    /// A few words: "D does not sound".
    pub short: String,
    /// The reason in a sentence, without its source.
    pub says: String,
    /// The rule in plain words, and the source and page it comes from, by its place in the list of sources.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<usize>,
    /// The slice at which it was decided.
    pub slice: usize,
    /// The notes named, by their places in the list of notes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<usize>,
    /// The notes that would have to sound and do not. `notes` then holds those that do.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<String>,
}

/// A note as it is written, with its onset in quarter notes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NoteOutput {
    /// The note with its octave: "C#4".
    pub name: String,
    pub onset: f64,
}

/// One row: a reading with the reason of each step it reached, in order.
#[derive(Clone, Debug, Serialize)]
pub struct RowOutput {
    pub reading: usize,
    /// Its rank among the readings offered, from 1, where it is offered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<usize>,
    /// Why it is preferred, by its place in the list of preferences; none for a reading that is only possible.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred: Option<usize>,
    /// The reasons, by their places in the list of reasons. Where one stops the reading, it is the last.
    pub reasons: Vec<usize>,
    /// The reading that took the earlier steps, where this one is another name for its chord.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through: Option<usize>,
    /// The verdicts given on the reading, its chord or its key at this moment, by their places in the list of those judged.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub judged: Vec<usize>,
}

/// The table of one moment.
#[derive(Clone, Debug, Serialize)]
pub struct MomentOutput {
    pub slice: usize,
    /// The slice from whose states its readings are offered.
    pub until: usize,
    /// The last slice that must have been heard before they can be given.
    pub given: usize,
    pub rows: Vec<RowOutput>,
    /// The experts' readings there, by their places in the list of readings. Each has a row.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub experts: Vec<usize>,
    /// The chord that goes on beneath the reading ranked first there, by its place in the list `beneath`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beneath: Option<usize>,
    /// The home keys that go on beneath the key of the reading ranked first there, the one around it and the main key, by their
    /// places in the list `keys_beneath`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys_beneath: Vec<usize>,
    /// How many more readings were considered there and stopped at the moment itself, before any interpretation held them.
    pub others: usize,
}

/// The tables of the moments asked for.
#[derive(Clone, Debug, Serialize)]
pub struct TableOutput {
    pub steps: [StepOutput; 5],
    /// How many quarter notes after each moment its readings are offered.
    pub lag: f64,
    pub readings: Vec<ReadingOutput>,
    /// The notes that the reasons name.
    pub notes: Vec<NoteOutput>,
    /// The rules that the reasons rest on, each with its source.
    pub sources: Vec<String>,
    pub reasons: Vec<ReasonOutput>,
    /// Why readings offered are preferred.
    pub preferences: Vec<PreferredOutput>,
    /// The readings, chords and keys that blind judges were asked about in past rounds, each with their verdicts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub judged: Vec<Judged>,
    /// The chords that only decorate another, which goes on beneath them, among the readings ranked first once settled.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beneath: Vec<BeneathOutput>,
    /// The stretches in a key heard within a home key, which goes on beneath it, among the readings ranked first once settled.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys_beneath: Vec<KeyBeneathOutput>,
    pub moments: Vec<MomentOutput>,
}

/// Names a note as it is written, with the octave of its letter: C flat 4 sounds as B 3.
fn written(note: &SliceNote) -> String {
    let name = tpc_name(note.tpc);
    let raised = |sign: char| name.chars().skip(1).filter(|&c| c == sign).count() as i32;
    let natural = note.midi - raised('#') + raised('b');
    format!("{name}{}", natural.div_euclid(12) - 1)
}

/// The columns of the table.
pub const STEPS: [StepOutput; 5] = [
    StepOutput { id: "suggested", name: "Suggested", asks: "Do the notes suggest its chord?" },
    StepOutput {
        id: "let_in",
        name: "Let in",
        asks: "Can the music enter its key, and can its chord begin after the one before?",
    },
    StepOutput {
        id: "survives",
        name: "Survives",
        asks: "Do the notes that follow leave its chord and key standing?",
    },
    StepOutput {
        id: "borne_out",
        name: "Borne out",
        asks: "Have the notes that identify its chord sounded?",
    },
    StepOutput {
        id: "offered",
        name: "Offered",
        asks: "Is it likely enough beside the likeliest reading, and is its key still heard?",
    },
];

/// Collects the tables of moments, listing each reading and reason once.
pub struct Tables<'a> {
    music: Music<'a>,
    rules: &'a RuleSet,
    output: TableOutput,
    reading_places: HashMap<ReadingOutput, usize>,
    reason_places: HashMap<String, usize>,
    /// The place of each note listed, by the slice it was struck at and its place there.
    note_places: HashMap<(usize, usize), usize>,
}

impl<'a> Tables<'a> {
    pub fn new((music, rules): (Music<'a>, &'a RuleSet), lag: f64) -> Tables<'a> {
        let output = TableOutput {
            steps: STEPS,
            lag,
            readings: vec![],
            notes: vec![],
            sources: vec![],
            reasons: vec![],
            preferences: vec![],
            judged: vec![],
            beneath: vec![],
            keys_beneath: vec![],
            moments: vec![],
        };
        let (reading_places, reason_places) = (HashMap::new(), HashMap::new());
        Tables { music, rules, output, reading_places, reason_places, note_places: HashMap::new() }
    }

    /// Adds the chords that go on beneath others, of which each moment added later names its own.
    pub fn go_on_beneath(&mut self, found: Vec<BeneathOutput>) {
        self.output.beneath = found;
    }

    /// Adds the keys heard within a home key, of which each moment added later names its own.
    pub fn go_on_within(&mut self, found: Vec<KeyBeneathOutput>) {
        self.output.keys_beneath = found;
    }

    /// Adds the table of the moment heard, given the readings considered there and what is known of it. The readings `named`
    /// have a row whatever step stopped them, right after the readings offered; the others only where an interpretation held
    /// them after the moment's slice, or with `all`, wherever some step considered them.
    pub fn add(
        &mut self,
        heard: &Heard,
        rows: &[Considered],
        (named, known, all): (&[Label], &BesideMoment, bool),
    ) {
        let is_named = |row: &Considered| named.contains(&row.reading);
        let is_shown = |row: &&Considered| all || is_named(row) || row.was_held(heard.now());
        let mut shown: Vec<&Considered> = rows.iter().filter(is_shown).collect();
        shown.sort_by_key(|row| (!row.is_offered(), !row.is_offered() && !is_named(row)));
        let judged: Vec<(usize, &Judged)> =
            known.judged.iter().map(|judged| (self.judged(judged), judged)).collect();
        let row = |row: &Considered| {
            let its = judged.iter().filter(|(_, judged)| judged.is_about(&row.reading));
            RowOutput { judged: its.map(|(place, _)| *place).collect(), ..self.row(row, heard) }
        };
        let shown: Vec<RowOutput> = shown.into_iter().map(row).collect();
        let others = rows.len() - shown.len() + heard.decisions(heard.now()).unentered.len();
        let experts = known.experts.iter().map(|label| self.reading(label)).collect();
        let beneath = self.output.beneath.iter().position(|found| found.covers(heard.now()));
        let within = |&place: &usize| self.output.keys_beneath[place].covers(heard.now());
        let keys_beneath = (0..self.output.keys_beneath.len()).filter(within).collect();
        let (slice, until, given) = (heard.now(), heard.last(), heard.given_through());
        self.output.moments.push(MomentOutput {
            slice,
            until,
            given,
            rows: shown,
            experts,
            beneath,
            keys_beneath,
            others,
        });
    }

    fn judged(&mut self, judged: &Judged) -> usize {
        self.output.judged.push(judged.clone());
        self.output.judged.len() - 1
    }

    pub fn finish(self) -> TableOutput {
        self.output
    }

    fn row(&mut self, row: &Considered, heard: &Heard) -> RowOutput {
        let (at, until) = (heard.now(), heard.last());
        let mut reasons = Vec::new();
        let (mut rank, mut preferred) = (None, None);
        for passed in &row.passed {
            let told = words::passed(passed, &row.reading, (at, until), (self.music, self.rules));
            if let Passed::Offered { rank: its, preferred: why, .. } = passed {
                rank = Some(*its);
                preferred = why.as_ref().map(|why| self.preference(PreferredOutput::of(why, &row.reading)));
            }
            reasons.push(self.reason((passed.step(), false, passed.rule(), at), told));
        }
        if let Some(stop) = &row.stopped {
            let told = words::stopped(stop, &row.reading, at, self.music);
            reasons.push(self.reason((stop.step, true, stop.why.rule(), stop.slice), told));
        }
        let through = row.through.map(|reading| self.reading(&reading));
        RowOutput { reading: self.reading(&row.reading), rank, preferred, reasons, through, judged: vec![] }
    }

    fn preference(&mut self, why: PreferredOutput) -> usize {
        let known = &mut self.output.preferences;
        known.iter().position(|other| *other == why).unwrap_or_else(|| {
            known.push(why);
            known.len() - 1
        })
    }

    fn reading(&mut self, label: &Label) -> usize {
        let chord = format!("{}{}", tpc_name(label.root), label.quality.label());
        let notes = label.chord().members().map(tpc_name).collect::<Vec<_>>().join(" ");
        let reading = ReadingOutput { key: label.key.name(), figure: label.figure(), chord, notes };
        *self.reading_places.entry(reading.clone()).or_insert_with(|| {
            self.output.readings.push(reading);
            self.output.readings.len() - 1
        })
    }

    fn reason(&mut self, (step, stops, rule, slice): (Step, bool, &'static str, usize), told: Told) -> usize {
        let step = Step::ALL.iter().position(|other| *other == step).expect("a step of the table");
        let reason = ReasonOutput {
            step,
            stops,
            rule,
            slice,
            source: told.condition.as_ref().map(|condition| self.source(cited_apart(condition))),
            notes: told.notes.iter().map(|&note| self.note(note)).collect(),
            silent: told.silent.iter().map(|&tpc| tpc_name(tpc)).collect(),
            short: told.short,
            says: told.says,
        };
        let written = serde_json::to_string(&reason).expect("a reason is plain data");
        *self.reason_places.entry(written).or_insert_with(|| {
            self.output.reasons.push(reason);
            self.output.reasons.len() - 1
        })
    }

    fn note(&mut self, (slice, place): (usize, usize)) -> usize {
        *self.note_places.entry((slice, place)).or_insert_with(|| {
            let at = &self.music.slices[slice];
            self.output.notes.push(NoteOutput { name: written(&at.notes[place]), onset: at.start });
            self.output.notes.len() - 1
        })
    }

    fn source(&mut self, source: String) -> usize {
        let sources = &mut self.output.sources;
        sources.iter().position(|other| *other == source).unwrap_or_else(|| {
            sources.push(source);
            sources.len() - 1
        })
    }
}
