//! How the readings that a saved run offers came to be offered: the rules that let each one in and, for a doubtful one, what is
//! wrong with its key and with its chord, and where that began (`faults`). The counts of both are in `tally`.
//! Nothing here changes or tests what the engine offers: the reasons are those that its steps gave, and the faults are found by
//! comparing the histories behind a reading with the expert's labels.

pub mod chord_origin;
pub mod faults;
pub mod key_origin;
pub mod notes;
pub mod tally;

use crate::compare_runs::position::place_of;
use crate::judgements::{Judged, Subject};
use crate::judging_point::JudgingPoint;
use crate::offered::contexts::first_frames;
use crate::offered::lists::{ListRun, Offer, OfferedLists};
use crate::offered::order::{Standing, Untied, list_readings, standings};
use crate::offered::readings::saved_options;
use crate::practical::Category;
use crate::runner::{BenchPiece, EvalConfig};
use chord_origin::{AcceptableChords, ChordOrigin};
use faults::{Fault, chord_fault, key_fault};
use harmo::considered::{first_with_chord, let_in};
use harmo::engine::decision::Reason;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offer::pool::reasons::Offered;
use harmo::offers::offered::by_states::Given;
use harmo::offers::offered::holders::offered_given_at;
use harmo::offers::offered::reasons::LetIn;
use harmo::theory::label::Label;
use key_origin::{KeyOrigin, KeyOrigins, tell_keys_offered};
use serde::Serialize;

/// A reading offered over a stretch of the music, within one slice, with how it came to be offered.
#[derive(Clone, Debug, Serialize)]
pub struct Told {
    /// Its place, MEASURE.BEAT, as `harmo table` reads it.
    pub place: String,
    pub frame: usize,
    pub frames: usize,
    #[serde(serialize_with = "as_name")]
    pub reading: Label,
    #[serde(serialize_with = "as_name")]
    pub expert: Label,
    /// The verdicts on the whole reading, on its key and on its chord.
    pub verdicts: [Category; 3],
    /// How many acceptable readings are offered at the moment.
    pub acceptable: usize,
    /// Where it stands in the order among the acceptable readings, judged as a whole reading, or `None` where it
    /// is acceptable (`offered::order::standings`).
    pub standing: Option<Standing>,
    /// How many of its frames have notes that state a chord, the frames the order figures of the bench count.
    pub stated: usize,
    pub rules: Rules,
    pub key: KeyOrigin,
    pub chord: ChordOrigin,
    /// What blind judges of past rounds said of it.
    pub judged: Option<Judged>,
    /// What is wrong with its key and with its chord, where the verdict on each is doubtful.
    pub key_fault: Option<Fault>,
    pub chord_fault: Option<Fault>,
}

/// The rules by which a reading passed each step, by the names that `harmo table --json` gives them.
#[derive(Clone, Debug, Serialize)]
pub struct Rules {
    /// Those that proposed its chord where it began.
    pub suggested: String,
    pub let_in: &'static str,
    pub borne_out: &'static str,
    /// The question that it answers another way than the reading an interpretation holds, or else `held`.
    pub offered: &'static str,
}

impl Told {
    pub fn is_doubtful(&self) -> bool {
        !self.verdicts[0].is_acceptable()
    }
}

/// Tells how each reading that a run offers in a piece came to be offered. `lists` are those of the run at `point`. An unsettled
/// reading is told as its best option, as the bench counts it. Fails where the engine offers other readings than the run holds.
pub fn tell(
    (piece, judged): (&BenchPiece, &[Judged]),
    lists: &OfferedLists,
    (rules, config, point): (&RuleSet, &EvalConfig, JudgingPoint),
) -> Result<Vec<Told>, String> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let offers = point.config(config).offers;
    let runs = lists.decode()?;
    let frames = first_frames(&piece.slices, piece.analyses[0].1.len());
    let acceptable = AcceptableChords::of(&runs);
    let ordered = list_readings(lists, Untied::Unordered).ok_or("the lists of the run cannot be read")?;
    let mut teller = Teller { piece, judged, rules, acceptable, keys: KeyOrigins::default() };
    let mut told: Vec<Told> = Vec::new();
    let mut at_slice: Option<(usize, Vec<Given>)> = None;
    for ((run, numbers), (_, _, readings)) in runs.iter().zip(&lists.reading_numbers()?).zip(&ordered) {
        let standing = standings(readings);
        for (slice, first, end) in stretches(&frames, run) {
            if at_slice.as_ref().is_none_or(|(known, _)| *known != slice) {
                let given = offered_given_at(&analysis, &piece.slices, slice, &offers);
                at_slice = Some((slice, given.into_iter().map(|(given, _)| given).collect()));
            }
            let given = at_slice.as_ref().map_or(&[][..], |(_, given)| given);
            if !given.iter().map(Given::label).eq(run.offers.iter().map(|offer| offer.label)) {
                let place = place_of(&piece.measures, first).unwrap_or_default();
                return Err(format!(
                    "{}, m. {place}: this engine offers other readings than the run",
                    piece.id
                ));
            }
            let heard = Heard::at(&analysis, &piece.slices, slice, offers.offer_lag);
            let options = saved_options(&run.offers, numbers.as_deref());
            let offered: Vec<(&Offer, &Given)> =
                options.iter().map(|&option| (&run.offers[option], &given[option])).collect();
            told.extend(teller.tell_stretch(&heard, (first, end), (&offered, &standing)));
        }
    }
    tell_keys_offered(&mut told);
    for reading in &mut told {
        reading.key_fault = (!reading.verdicts[1].is_acceptable()).then(|| key_fault(reading));
        reading.chord_fault = (!reading.verdicts[2].is_acceptable()).then(|| chord_fault(reading));
    }
    Ok(told)
}

/// Divides a run of frames at the slices: each with its slice, its first frame and the frame after its last.
fn stretches(frames: &[usize], run: &ListRun) -> Vec<(usize, usize, usize)> {
    let end = run.first + run.length;
    let first = frames.partition_point(|&frame| frame <= run.first) - 1;
    (first..frames.len() - 1)
        .take_while(|&slice| frames[slice] < end)
        .map(|slice| (slice, frames[slice].max(run.first), frames[slice + 1].min(end)))
        .filter(|(_, first, end)| first < end)
        .collect()
}

struct Teller<'a> {
    piece: &'a BenchPiece,
    judged: &'a [Judged],
    rules: &'a RuleSet,
    acceptable: AcceptableChords,
    keys: KeyOrigins,
}

impl Teller<'_> {
    fn tell_stretch(
        &mut self,
        heard: &Heard,
        (first, end): (usize, usize),
        (offered, standing): (&[(&Offer, &Given)], &[Option<Standing>]),
    ) -> Vec<Told> {
        let expert = self.piece.analyses.iter().find_map(|(_, labels)| labels.get(first).copied().flatten());
        let Some(expert) = expert else { return Vec::new() };
        let good = offered.iter().filter(|(offer, _)| offer.verdicts[0].is_acceptable()).count();
        let mut told: Vec<Told> = Vec::with_capacity(offered.len());
        for ((offer, given), &standing) in offered.iter().zip(standing) {
            let label = offer.label;
            let judged = self.judged.iter().filter(|judged| (first..end).contains(&judged.frame()));
            let mut its =
                judged.filter(|judged| judged.subject == Subject::Reading && judged.is_about(&label));
            told.push(Told {
                place: place_of(&self.piece.measures, first).unwrap_or_default(),
                frame: first,
                frames: end - first,
                reading: label,
                expert,
                verdicts: offer.verdicts,
                acceptable: good,
                standing,
                stated: (first..end).filter(|&f| !self.piece.thin.get(f).copied().unwrap_or(false)).count(),
                rules: self.rules_of(heard, given),
                key: self.keys.of(heard, (self.piece, first, &self.acceptable), (&label, given)),
                chord: ChordOrigin::of(heard, (first, &expert), given, &self.acceptable),
                judged: its.next().cloned(),
                key_fault: None,
                chord_fault: None,
            });
        }
        let fewest = told.iter().map(|told| told.chord.outside).min().unwrap_or(0);
        told.iter_mut().for_each(|told| told.chord.another_holds_more = told.chord.outside > fewest);
        told
    }

    /// The rules by which a reading passed each step, as `harmo table` tells them: another name for a chord came in as the
    /// reading that it answers did.
    fn rules_of(&self, heard: &Heard, given: &Given) -> Rules {
        let (named_first, borne_out, offered) = match given.why() {
            LetIn::Held(held @ (Offered::InKeyHeld(..) | Offered::GoesOnAs(..))) => {
                (heard.reading_at(given.first(), heard.now()).unwrap_or(given.label()), held, "held")
            }
            LetIn::Held(held) => (given.label(), held, "held"),
            LetIn::Answer { question, reading, held } => (reading, held, question.rule()),
        };
        let first = first_with_chord(heard, &named_first).unwrap_or(given.first());
        Rules {
            suggested: self.rules.chord.ids_of(heard.let_in(first).began.by).join(" + "),
            let_in: let_in(heard, first).rule(),
            borne_out: borne_out.rule(),
            offered,
        }
    }
}

/// Names a reading as past judges and `harmo table --reading` do.
pub fn named(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}

fn as_name<S: serde::Serializer>(label: &Label, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&named(label))
}
