//! The readings offered at each labelled frame of a piece, with their verdicts, saved compactly in a run so that
//! two runs can be compared moment by moment.

use crate::judging_point::JudgingPoint;
use crate::practical::Category;
use crate::practical::tally::OfferedVerdict;
use harmo::offers::layer::LayerOffers;
use harmo::offers::preferred::reasons::Because;
use harmo::pitch::{tpc_from_name, tpc_name};
use harmo::theory::chord::{QUALITIES, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The readings offered at each labelled frame of a piece, in runs of consecutive labelled frames offered the same
/// list with the same verdicts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OfferedLists {
    /// Each reading offered somewhere in the piece, written `KEY: FIGURE|TONICIZED ROOT QUALITY INVERSION`,
    /// such as `C: V65/V|G D Mm7 1`: the label as a musician reads it, then what the figure leaves out.
    pub readings: Vec<String>,
    /// Each run written `FIRST+LENGTH OFFER,OFFER`: its first frame, its length in frames, and the readings
    /// offered, in the order offered, each as its index in `readings` followed by the letters of its verdicts on the whole
    /// label, the key alone and the chord alone (`r` right, `w` written differently, `d` defensible,
    /// `u` unexplained). A run where nothing is offered lists `-`.
    pub runs: Vec<String>,
    /// Where several labels offered are options of one unsettled reading (`offered::readings`), the reading each
    /// offer of a run belongs to, numbered from 0 in the order of the readings' first options, such as `0,1,1,2`;
    /// empty for a run whose offers are each a reading of their own. One entry per run, or none at all where no
    /// run has options. Older runs lack it, so each of their offers counts as a reading.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// For each run, the groups of consecutive offers that the order of the readings offered does not tell apart
    /// (`harmo::offers::order::tied_groups`), as the number of offers in each group, such as `1,3,1`; empty where
    /// no two offers tie. Runs saved before it was recorded lack it (`None`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ties: Option<Vec<String>>,
    /// For each run, why each offer is preferred (`harmo::offers::preferred`), one letter an offer in the order offered:
    /// `f` ranked first, `s` the chord of the strong beat, `m` the chord of the moment, `k` in a close key, `v` V7 for vii°,
    /// `-` only possible. Runs saved before it was recorded lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred: Option<Vec<String>>,
}

/// How the readings offered at each frame stand to one another: the group of tied readings each falls in
/// (`harmo::offers::order::tied_groups`), and why each that is preferred is (`harmo::offers::preferred`).
#[derive(Clone, Copy)]
pub struct Standings<'a> {
    pub ties: &'a [Vec<usize>],
    pub preferred: &'a [Vec<Option<Because>>],
}

/// One reading offered at a frame, with its verdicts on the whole label, the key alone and the chord alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Offer {
    pub label: Label,
    pub verdicts: [Category; 3],
}

/// A run of consecutive labelled frames offered the same list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRun {
    pub first: usize,
    pub length: usize,
    pub offers: Vec<Offer>,
}

impl OfferedLists {
    /// Records the readings offered at each frame where `labelled` holds, with the verdict on each.
    pub fn new(offered: &[Vec<Label>], verdicts: &[Vec<OfferedVerdict>], labelled: &[bool]) -> OfferedLists {
        let places: Vec<Vec<usize>> = offered.iter().map(|labels| (0..labels.len()).collect()).collect();
        OfferedLists::with_places(offered, verdicts, (&places, None), labelled)
    }

    /// Records the readings offered as `new` does, with the place of the reading each label is an option of
    /// (`offered::readings::by_reading`) and, where given, how the readings stand to one another.
    pub fn with_places(
        offered: &[Vec<Label>],
        verdicts: &[Vec<OfferedVerdict>],
        (places, standings): (&[Vec<usize>], Option<Standings>),
        labelled: &[bool],
    ) -> OfferedLists {
        let mut writer = ListWriter {
            lists: OfferedLists {
                ties: standings.map(|_| vec![]),
                preferred: standings.map(|_| vec![]),
                ..Default::default()
            },
            ..Default::default()
        };
        for (frame, ((labels, verdicts), places)) in offered.iter().zip(verdicts).zip(places).enumerate() {
            if labelled[frame] {
                let of_frame =
                    |s: Standings| (ties_text(&s.ties[frame]), preferred_text(&s.preferred[frame]));
                writer.add(frame, labels, verdicts, (places, standings.map(of_frame).unwrap_or_default()));
            }
        }
        writer.finish()
    }

    /// Returns, for each run, the group of tied readings that each of its offers falls in, numbered from 0, or
    /// `None` where the run was saved without them.
    pub fn tie_groups(&self) -> Result<Option<Vec<Vec<usize>>>, String> {
        let Some(ties) = &self.ties else { return Ok(None) };
        if ties.len() != self.runs.len() {
            return Err(format!("{} runs but {} entries of ties", self.runs.len(), ties.len()));
        }
        let groups = |(text, run): (&String, &String)| -> Result<Vec<usize>, String> {
            let offers =
                run.split_once(' ').map_or(0, |(_, o)| if o == "-" { 0 } else { o.split(',').count() });
            if text.is_empty() {
                return Ok((0..offers).collect());
            }
            let sizes = text.split(',').map(|n| n.parse::<usize>()).collect::<Result<Vec<_>, _>>();
            let sizes = sizes.map_err(|_| format!("malformed ties {text:?}"))?;
            if sizes.iter().sum::<usize>() != offers || sizes.contains(&0) {
                return Err(format!("ties {text:?} do not match run {run:?}"));
            }
            Ok(sizes.iter().enumerate().flat_map(|(group, &size)| std::iter::repeat_n(group, size)).collect())
        };
        ties.iter().zip(&self.runs).map(groups).collect::<Result<_, _>>().map(Some)
    }

    /// Returns, for each run, whether each of its offers is preferred, or `None` where the run was saved without it.
    pub fn preferred_offers(&self) -> Option<Vec<Vec<bool>>> {
        let is_preferred = |text: &String| text.bytes().map(|letter| letter != b'-').collect();
        Some(self.preferred.as_ref()?.iter().map(is_preferred).collect())
    }

    /// Returns, for each run, the reading that each of its offers belongs to, numbered from 0 in the order of the
    /// readings' first options; each offer is a reading of its own where the run records no options.
    pub fn reading_numbers(&self) -> Result<Vec<Option<Vec<usize>>>, String> {
        if self.options.is_empty() {
            return Ok(vec![None; self.runs.len()]);
        }
        if self.options.len() != self.runs.len() {
            return Err(format!("{} runs but {} entries of options", self.runs.len(), self.options.len()));
        }
        let parse = |text: &String| -> Result<Option<Vec<usize>>, String> {
            if text.is_empty() {
                return Ok(None);
            }
            let numbers = text.split(',').map(|n| n.parse::<usize>()).collect::<Result<Vec<_>, _>>();
            numbers.map(Some).map_err(|_| format!("malformed options {text:?}"))
        };
        self.options.iter().map(parse).collect()
    }

    /// Reads the runs back, or says what is malformed.
    pub fn decode(&self) -> Result<Vec<ListRun>, String> {
        let readings: Vec<Label> =
            self.readings.iter().map(|r| parse_reading(r)).collect::<Result<_, _>>()?;
        self.runs.iter().map(|run| parse_run(run, &readings)).collect()
    }
}

/// What is written of a run beside its offers: the options, the ties and the readings preferred.
type Marks = (String, (String, String));

/// Builds the lists frame by frame, lengthening the last run while frames are alike.
#[derive(Default)]
struct ListWriter {
    lists: OfferedLists,
    indices: HashMap<Label, usize>,
    last: Option<(usize, usize, String, Marks)>,
}

impl ListWriter {
    fn add(
        &mut self,
        frame: usize,
        labels: &[Label],
        verdicts: &[OfferedVerdict],
        (places, standings): (&[usize], (String, String)),
    ) {
        let offers = self.offers_text(labels, verdicts);
        let options = (options_text(places), standings);
        if let Some((first, length, text, options_now)) = &mut self.last
            && *first + *length == frame
            && *text == offers
            && *options_now == options
        {
            *length += 1;
            return;
        }
        self.flush();
        self.last = Some((frame, 1, offers, options));
    }

    fn offers_text(&mut self, labels: &[Label], verdicts: &[OfferedVerdict]) -> String {
        let offers: Vec<String> = labels
            .iter()
            .zip(verdicts)
            .map(|(label, verdict)| {
                let [whole, key, chord] = [verdict.kind.category(), verdict.key, verdict.chord].map(letter);
                format!("{}{whole}{key}{chord}", self.index_of(label))
            })
            .collect();
        if offers.is_empty() { "-".to_string() } else { offers.join(",") }
    }

    fn index_of(&mut self, label: &Label) -> usize {
        let readings = &mut self.lists.readings;
        *self.indices.entry(*label).or_insert_with(|| {
            readings.push(reading_text(label));
            readings.len() - 1
        })
    }

    fn finish(mut self) -> OfferedLists {
        self.flush();
        if self.lists.options.iter().all(String::is_empty) {
            self.lists.options.clear();
        }
        self.lists
    }

    fn flush(&mut self) {
        if let Some((first, length, offers, options)) = self.last.take() {
            self.lists.runs.push(format!("{first}+{length} {offers}"));
            let (options, (ties, preferred)) = options;
            self.lists.options.push(options);
            if let Some(all) = &mut self.lists.ties {
                all.push(ties);
            }
            if let Some(all) = &mut self.lists.preferred {
                all.push(preferred);
            }
        }
    }
}

/// Numbers the reading each offer belongs to, from 0 in the order of the readings' first options, or returns an
/// empty text where each offer is a reading of its own.
fn options_text(places: &[usize]) -> String {
    let mut seen: Vec<usize> = vec![];
    let numbers: Vec<usize> = places
        .iter()
        .map(|place| {
            seen.iter().position(|p| p == place).unwrap_or_else(|| {
                seen.push(*place);
                seen.len() - 1
            })
        })
        .collect();
    if seen.len() == places.len() {
        return String::new();
    }
    numbers.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

/// Writes the number of offers in each group of tied readings, given the group of each offer, or an empty text
/// where no two offers tie.
fn ties_text(groups: &[usize]) -> String {
    let mut sizes: Vec<usize> = vec![];
    for (index, group) in groups.iter().enumerate() {
        match index.checked_sub(1).map(|before| groups[before]) {
            Some(before) if before == *group => *sizes.last_mut().expect("a group") += 1,
            _ => sizes.push(1),
        }
    }
    if sizes.len() == groups.len() {
        return String::new();
    }
    sizes.iter().map(usize::to_string).collect::<Vec<_>>().join(",")
}

fn preferred_text(reasons: &[Option<Because>]) -> String {
    let letter = |why: &Option<Because>| match why {
        Some(Because::RankedFirst) => 'f',
        Some(Because::GoesOn { .. }) => 's',
        Some(Because::FitsMoment { .. }) => 'm',
        Some(Because::CloseKey { .. }) => 'k',
        Some(Because::DominantSeventh { .. }) => 'v',
        None => '-',
    };
    reasons.iter().map(letter).collect()
}

/// The letter of a verdict.
pub fn letter(category: Category) -> char {
    match category {
        Category::Right => 'r',
        Category::Rewritten => 'w',
        Category::Defensible => 'd',
        Category::Tendency => 't',
        Category::Unexplained => 'u',
    }
}

/// The verdict that a letter stands for.
pub fn category_of(letter: char) -> Option<Category> {
    match letter {
        'r' => Some(Category::Right),
        'w' => Some(Category::Rewritten),
        'd' => Some(Category::Defensible),
        't' => Some(Category::Tendency),
        'u' => Some(Category::Unexplained),
        _ => None,
    }
}

/// Writes a label as a musician reads it, such as `C: V65/V`, the key named in lower case when minor.
pub fn label_text(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}

pub fn reading_text(label: &Label) -> String {
    let tonicized = label.tonicized.map_or("-".to_string(), Key::name);
    let (root, quality) = (tpc_name(label.root), label.quality.label());
    format!("{}|{tonicized} {root} {quality} {}", label_text(label), label.inversion)
}

pub fn parse_reading(text: &str) -> Result<Label, String> {
    let malformed = || format!("malformed reading {text:?}");
    let (shown, exact) = text.split_once('|').ok_or_else(malformed)?;
    let key = parse_key(shown.split_once(':').ok_or_else(malformed)?.0).ok_or_else(malformed)?;
    let fields: Vec<&str> = exact.split(' ').collect();
    let [tonicized, root, quality, inversion] = fields[..] else { return Err(malformed()) };
    let tonicized = if tonicized == "-" { None } else { Some(parse_key(tonicized).ok_or_else(malformed)?) };
    let root = tpc_from_name(root).ok_or_else(malformed)?;
    Ok(Label {
        key,
        tonicized,
        degree: tonicized.unwrap_or(key).degree_of(root),
        secondary: tonicized.map(|t| key.degree_of(t.tonic)),
        quality: parse_quality(quality).ok_or_else(malformed)?,
        inversion: inversion.parse().map_err(|_| malformed())?,
        root,
    })
}

pub fn parse_key(name: &str) -> Option<Key> {
    let first = name.chars().next()?;
    let mode = if first.is_lowercase() { Mode::Minor } else { Mode::Major };
    let tonic = format!("{}{}", first.to_ascii_uppercase(), &name[first.len_utf8()..]);
    Some(Key::new(tpc_from_name(&tonic)?, mode))
}

fn parse_quality(text: &str) -> Option<Quality> {
    QUALITIES.into_iter().chain([Quality::Other]).find(|quality| quality.label() == text)
}

fn parse_run(text: &str, readings: &[Label]) -> Result<ListRun, String> {
    let malformed = || format!("malformed run {text:?}");
    let (span, offers) = text.split_once(' ').ok_or_else(malformed)?;
    let (first, length) = span.split_once('+').ok_or_else(malformed)?;
    let offers = match offers {
        "-" => vec![],
        _ => offers
            .split(',')
            .map(|o| parse_offer(o, readings))
            .collect::<Option<_>>()
            .ok_or_else(malformed)?,
    };
    let number = |text: &str| text.parse::<usize>().map_err(|_| malformed());
    Ok(ListRun { first: number(first)?, length: number(length)?, offers })
}

fn parse_offer(text: &str, readings: &[Label]) -> Option<Offer> {
    let split = text.len().checked_sub(3)?;
    let label = *readings.get(text.get(..split)?.parse::<usize>().ok()?)?;
    let mut letters = text[split..].chars().map(category_of);
    let mut next = || letters.next().flatten();
    Some(Offer { label, verdicts: [next()?, next()?, next()?] })
}

/// Prints, for a frame where two experts agree on the whole reading and no reading offered is
/// right or written differently, the piece, frame, place and the shared label, with which layers are kept. The line
/// begins `SHAREDMISS` where the readings are judged at the end of the piece, `SHAREDMISS_TWO_BARS` where two bars on.
pub fn dump_shared_miss(
    piece: &str,
    measures: &[harmo::score::model::Measure],
    (frame, thin): (usize, bool),
    (verdicts, point): (&[OfferedVerdict], JudgingPoint),
    (first, second): (&Label, &Label),
) {
    if !harmo::theory::label::matching::is_exact_match(first, second) {
        return;
    }
    let kept = |c: Category| c <= Category::Rewritten;
    if verdicts.iter().any(|v| kept(v.kind.category())) {
        return;
    }
    let key = verdicts.iter().any(|v| kept(v.key));
    let chord = verdicts.iter().any(|v| kept(v.chord));
    let place = crate::compare_runs::position::place_of(measures, frame).unwrap_or_default();
    let mark = match point {
        JudgingPoint::End => "SHAREDMISS",
        JudgingPoint::TwoBars => "SHAREDMISS_TWO_BARS",
    };
    eprintln!(
        "{mark}\t{piece}\t{frame}\t{place}\t{}\t{}\t{}\t{}",
        reading_text(first),
        key as u8,
        chord as u8,
        thin as u8
    );
}

/// Prints, for diagnosis, each of two experts' readings of a frame that is not offered where they differ, with the other's reading and
/// whether that one is offered.
pub fn dump_missed_views(
    piece: &str,
    measures: &[harmo::score::model::Measure],
    frame: usize,
    (offers, point): (&LayerOffers, JudgingPoint),
    (first, second): (&Label, &Label),
) {
    use harmo::theory::label::matching::is_exact_match;
    if point != JudgingPoint::End || is_exact_match(first, second) {
        return;
    }
    let is_offered = |label: &Label| offers.numerals.iter().any(|numeral| is_exact_match(numeral, label));
    let place = crate::compare_runs::position::place_of(measures, frame).unwrap_or_default();
    for (missed, other) in [(first, second), (second, first)].into_iter().filter(|(l, _)| !is_offered(l)) {
        let (missed, is_other) = (reading_text(missed), is_offered(other) as u8);
        eprintln!("VIEWMISS\t{piece}\t{frame}\t{place}\t{missed}\t{}\t{is_other}", reading_text(other));
    }
}
