//! The reasons for which the readings of a moment are offered or left out.

use super::Checked;
use super::only::{Only, add};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::memory::key::key_set::KeySet;
use harmo::memory::key::left_behind::{Established, KeysBehind};
use harmo::offers::beat::{BEAT_LEVEL, unit};
use harmo::offers::config::OfferConfig;
use harmo::offers::evidence::notes::{BassHeard, Lacking, MomentNotes, NotesFound, identifying_members};
use harmo::offers::offer::filter::{OfferFilter, Unheard, lacks_identifying_member_heard};
use harmo::offers::offer::pool::chord_bass::Basses;
use harmo::offers::offer::pool::entering_bass::{entering, suspended};
use harmo::offers::offer::pool::leading_bass::root_to_come;
use harmo::offers::offer::pool::reasons::{ChordSpan, LeftOut, Offered};
use harmo::offers::offer::pool::tonic_pedal;
use harmo::offers::offer::pool::{OfferPool, states_at_moment};
use harmo::offers::offered::holders::offering;
use harmo::offers::offered::left_behind::{HowLeft, LeftBehind};
use harmo::offers::offered::reasons::NotOffered;
use harmo::offers::order::against::Reason;
use harmo::offers::order::cost::{CostsMore, Distance, Item, What, margin, unexplained_over};
use harmo::pitch::{Tpc, pitch_class};
use harmo::rules::chord::condition::stray::{Stray, StrayBy, stray_note};
use harmo::rules::chord::let_go::let_go;
use harmo::rules::chord::sounding;
use harmo::rules::grounds::HeardNote;
use harmo::score::lines::{
    Adjacent, is_same_line, next_in_line, onset_index, previous_across_rest, previous_in_line,
};
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// Checks the reasons for every reading that the pool of a moment offers or leaves out, and for those that the offering
/// leaves out after it.
pub fn check(
    (analysis, only): (&Analysis, &mut Only),
    now: usize,
    config: &OfferConfig,
    checked: &mut Checked,
) {
    let slices = only.all;
    let heard = Heard::at(analysis, slices, now, config.offer_lag);
    let Some(pool) = OfferPool::for_offers(&heard, config) else { return };
    let mut moment = Moment { analysis, only, now, last: heard.last(), lag: config.offer_lag };
    for ((_, label), why) in pool.readings() {
        moment.check_offered(label, why, checked);
    }
    let futures = states_at_moment(&heard).map(|(_, futures)| futures);
    for ((hypothesis, label), why) in pool.left_out() {
        match (why, &futures) {
            (LeftOut::KeyNotInPlay { in_play, until }, Some(futures)) => {
                let through = futures.tonics_through(*hypothesis);
                let is_all =
                    in_play.iter().next().is_some() && in_play.iter().all(|tonic| through.holds(tonic));
                let stands = is_all && !in_play.holds(label.key.tonic) && *until == heard.last();
                checked.count("KeyNotInPlay", stands, || describe(now, label, why));
            }
            _ => moment.check_left_out(label, why, checked),
        }
    }
    let offering = offering(&heard, &pool, config);
    for ((hypothesis, label), unheard) in &offering.lacking {
        checked.count("LacksMember", lacks_alone(label, *unheard), || describe(now, label, unheard));
        debug_assert_ne!(*hypothesis, KeyHypothesisId::NONE);
    }
    for (given, why) in &offering.not_listed {
        let label = given.label();
        match why {
            NotOffered::LeftBehind(left, how) => {
                let is_left =
                    |at: usize| heard.keys_behind(at).is_some_and(|behind| behind.has_left(left.key));
                let stands = (left.since..=now).all(is_left) && (left.since == 0 || !is_left(left.since - 1));
                checked.count("LeftBehind", stands, || describe(now, &label, left));
                let is_gone = how.as_ref().is_some_and(|how| goes_on_in_cadence(moment.only, left, how));
                checked.count("LeftBehind, its chords", is_gone, || describe(now, &label, how));
                let has_dominant = how.as_ref().is_some_and(|how| how.cadence.dominant.is_some());
                checked
                    .count("LeftBehind, the cadence's dominant", has_dominant, || describe(now, &label, how));
            }
            NotOffered::TooCostly(costs) => moment.check_costs(&label, costs, checked),
            _ => {}
        }
    }
}

/// Whether the chords named leave a key behind where only their notes sound after a cadence.
fn goes_on_in_cadence(only: &mut Only, left: &LeftBehind, how: &HowLeft) -> bool {
    let key = how.cadence.key;
    let arriving = Established { keys: [left.key, key].into_iter().collect(), cadence: Some(key) };
    let mut behind = KeysBehind::default().after(&only.all[how.cadence.tonic.at], &arriving);
    let again = Established { keys: KeySet::default(), cadence: how.is_cadence.then_some(key) };
    for (chord, arriving) in [(how.dominant, Established::default()), (how.tonic, again)] {
        let slice = &only.hears(chord.notes.iter()).slices()[chord.at];
        behind = behind.after(slice, &arriving);
    }
    behind.is_gone(left.key)
}

fn sounding_at(slices: &[Slice], at: usize) -> Vec<HeardNote> {
    (0..slices[at].notes.len()).map(|place| HeardNote::at(slices, (at, place))).collect()
}

fn describe(now: usize, label: &Label, why: &dyn std::fmt::Debug) -> String {
    format!("slice {now}, {}: {why:?}", label.figure())
}

/// Whether a reading lacks a member to be offered where that member alone hasn't sounded, and none once it has.
fn lacks_alone(label: &Label, unheard: Unheard) -> bool {
    let (Unheard::Root(tpc) | Unheard::Seventh(tpc)) = unheard;
    let filter = OfferFilter::UnheardRootOrSeventhInPlace;
    let Some(member) = label.chord().member_index(tpc) else { return false };
    let lacks = |members| lacks_identifying_member_heard(filter, label, members);
    lacks(0b1111 & !(1 << member)) == Some(unheard) && lacks(0b1111).is_none()
}

/// A moment for which readings are offered.
struct Moment<'a, 'b> {
    analysis: &'a Analysis,
    only: &'a mut Only<'b>,
    now: usize,
    last: usize,
    lag: f64,
}

impl Moment<'_, '_> {
    /// Checks that what speaks against a reading and the cheapest makes the difference between them, and that the notes named
    /// lie outside the chord or belong to it as said, and are those left unexplained.
    fn check_costs(&mut self, label: &Label, costs: &CostsMore, checked: &mut Checked) {
        let sum = |items: &[Item]| items.iter().map(|item| item.amount).sum::<f64>();
        let more = sum(&costs.against) - sum(&costs.against_cheapest);
        let adds_up = (more - costs.more).abs() < 1e-6 && more >= margin();
        checked.count("TooCostly, sum", adds_up, || describe(self.now, label, costs));
        for (label, item) in costs
            .against
            .iter()
            .map(|item| (label, item))
            .chain(costs.against_cheapest.iter().map(|item| (&costs.cheapest, item)))
        {
            let chord = label.chord();
            let is_outside_chord = |tpc: &Tpc| chord.member_index_enharmonic(*tpc).is_none();
            let is_outside = |note: &HeardNote| chord.member_index_enharmonic(note.tpc()).is_none();
            let (kind, stands) = match &item.what {
                What::OnBeat { about: Reason::Outside | Reason::StepsOn, notes, .. } => {
                    ("TooCostly, outside", !notes.is_empty() && notes.iter().all(is_outside))
                }
                What::OnBeat { about: Reason::Incomplete, missing, .. } => {
                    let sounds = |tpc: &Tpc| {
                        sounding_at(self.only.all, self.now).iter().any(|note| note.tpc() == *tpc)
                    };
                    ("TooCostly, incomplete", !missing.is_empty() && !missing.iter().any(sounds))
                }
                What::OnBeat { notes, .. } => {
                    ("TooCostly, no member", !notes.is_empty() && !notes.iter().any(is_outside))
                }
                What::OverSpan { span, left, best, .. } => {
                    let now = self.now;
                    let count =
                        |slices: &[Slice]| unexplained_over(span, label, (&slices[..=self.last], now));
                    let alone = count(self.only.hears(left.outside.iter().copied()).slices());
                    let whole = count(self.only.all);
                    let mut with = self.only.all.to_vec();
                    left.missing.iter().for_each(|&member| add(&mut with[now], member, false));
                    let is_best = best.as_ref().is_none_or(|(best, its)| {
                        its.count() < left.count() && {
                            let chord = best.chord();
                            its.outside.iter().all(|note| chord.member_index_enharmonic(note.tpc()).is_none())
                        }
                    });
                    let stands = alone == left.outside.len() + chord.members().count()
                        && count(&with) + left.missing.len() == whole
                        && is_best;
                    ("TooCostly, over a span", stands)
                }
                What::Key { likeliest, .. } => ("TooCostly, key", *likeliest != label.key),
                What::Steps(steps, distance) => {
                    let is_as_far = match distance {
                        Distance::Tonic => false,
                        Distance::Pulling(leading) => *steps == 1 && !is_outside_chord(leading),
                        Distance::Neutral => *steps == 2 && is_outside_chord(&(label.key.tonic + 5)),
                        Distance::Settled(leading) => *steps == 3 && !is_outside_chord(leading),
                        Distance::Applied(goal) => *steps > 0 && label.tonicized == Some(*goal),
                        Distance::Foreign => *steps == 5,
                    };
                    ("TooCostly, steps", is_as_far)
                }
            };
            checked.count(kind, stands, || describe(self.now, label, item));
        }
    }

    fn check_offered(&mut self, label: &Label, why: &Offered, checked: &mut Checked) {
        let (now, chord) = (self.now, label.chord());
        let (kind, stands) = match why {
            Offered::BorneOut { bass, over, notes } => {
                let kind = match bass {
                    BassHeard::AtMoment => "BorneOut",
                    BassHeard::LedChord => "BorneOut, led by its bass",
                    BassHeard::Leading => "BorneOut, over its leading bass",
                    BassHeard::UnderFigure => "BorneOut, under a figure",
                    BassHeard::ToCome => "BorneOut, root to come",
                    BassHeard::Entering => "BorneOut, over an entering bass",
                    BassHeard::Suspended => "BorneOut, over a suspended bass",
                    BassHeard::UnderLine => "BorneOut, under a line",
                    BassHeard::TonicPedal => "BorneOut, above a pedal",
                };
                (kind, self.is_borne_out(label, *bass, *over, notes))
            }
            Offered::LeftOpen(notes) => {
                let sounding = &self.only.hears(notes.notes()).slices()[now].notes;
                let is_bass = pitch_class(notes.bass.tpc()) == pitch_class(label.bass());
                ("LeftOpen", is_bass && sounding::leave_open(sounding, chord, label.bass()))
            }
            Offered::InKeyHeld(_, notes) => {
                ("InKeyHeld", sounding::state(&self.only.hears(notes.iter()).slices()[now].notes, chord))
            }
            Offered::GoesOnAs(_, notes) => {
                let slices = self.only.hears(notes.notes()).slices();
                ("GoesOnAs", identifying_members(slices, (0, self.last), chord).is_ok())
            }
            Offered::NoneBorneOut => return,
        };
        checked.count(kind, stands, || describe(now, label, why));
    }

    fn is_borne_out(&mut self, label: &Label, bass: BassHeard, over: ChordSpan, notes: &NotesFound) -> bool {
        let (now, last, chord, all) = (self.now, self.last, label.chord(), self.only.all);
        let lowest = |at: usize| HeardNote::lowest(all, at);
        // A note outside the chord leaves it unless it goes on to a member and the notes with it state no other chord.
        let is_outside = |note: &HeardNote| chord.member_index_enharmonic(note.tpc()).is_none();
        let with_next = |note: HeardNote| {
            let next = match next_in_line(all, note.slice(), note.note(all), f64::INFINITY) {
                Adjacent::Note { slice, index } if is_outside(&note) => {
                    Some(HeardNote::at(all, (slice, index)))
                }
                _ => None,
            };
            [note].into_iter().chain(next)
        };
        let goes_on = |lowest: HeardNote| match is_outside(&lowest) {
            true => sounding_at(all, lowest.slice()).into_iter().flat_map(with_next).collect(),
            false => vec![lowest],
        };
        match bass {
            BassHeard::AtMoment => {
                // Where the bass sounds at another slice, it is told from the lowest notes between, or those of the beat.
                let beat = unit(&all[..=last], now, BEAT_LEVEL).onset;
                let last = notes.notes().map(HeardNote::slice).fold(now, usize::max);
                let first = beat.min(notes.bass.slice());
                self.only.hears(notes.notes().chain((first..=last).filter_map(lowest)));
                self.bears_out(self.only.slices(), label, over).is_none()
            }
            BassHeard::LedChord => {
                // The rule compares the bass with every lowest note since the chord began or was last left.
                let first = notes.notes().map(HeardNote::slice).fold(now, usize::min);
                let line = (first..=now).filter_map(lowest).flat_map(goes_on);
                let slices = &self.only.hears(notes.notes().chain(line)).slices()[..=last];
                Basses::of(slices, now, chord, first).still_heard(slices, now, chord, label.bass()).is_some()
            }
            BassHeard::Leading | BassHeard::UnderFigure => {
                // The rule compares the bass with every lowest note after it, by where each stands in its line.
                // A note of a quick figure is known by the notes of its line from the one before it to the one after it.
                let in_line = |note: HeardNote| {
                    let of_line = note.note(all);
                    let first = match previous_in_line(all, note.slice(), of_line) {
                        Adjacent::Note { slice, index } => onset_index(all, slice, &all[slice].notes[index]),
                        _ => note.slice(),
                    };
                    let last = match next_in_line(all, note.slice(), of_line, f64::INFINITY) {
                        Adjacent::Note { slice, .. } => slice,
                        _ => note.slice(),
                    };
                    let line = (first..=last).flat_map(|at| sounding_at(all, at));
                    line.filter(|other| is_same_line(other.note(all), of_line)).collect::<Vec<_>>()
                };
                let line = (notes.bass.slice()..=now).filter_map(lowest).flat_map(in_line);
                // A figure's bass sounds with the line that it accompanies.
                let beside = sounding_at(all, notes.bass.slice())
                    .into_iter()
                    .filter(|_| bass == BassHeard::UnderFigure);
                let slices = &self.only.hears(notes.notes().chain(line).chain(beside)).slices()[..=last];
                Basses::of(slices, now, chord, notes.bass.slice())
                    .led(slices, now, chord, label.bass())
                    .is_some()
            }
            BassHeard::ToCome => {
                // The root is the first to come into the bass after the fifth.
                let line = (now..=notes.bass.slice()).filter_map(lowest).flat_map(goes_on);
                let slices = &self.only.hears(notes.notes().chain(line)).slices()[..=last];
                root_to_come(slices, (now, notes.bass.slice()), chord, label.bass()).is_some()
            }
            BassHeard::Entering | BassHeard::Suspended => {
                // The bass is the first to come in, and its line is silent, or holds another note, until then.
                let first = notes.notes().map(HeardNote::slice).fold(now, usize::min);
                let line = (first..=notes.bass.slice()).filter_map(lowest).flat_map(goes_on);
                let slices = &self.only.hears(notes.notes().chain(line)).slices()[..=last];
                let span = (first, now, last.min(over.1));
                entering(slices, span, chord, label.bass())
                    .or_else(|| suspended(slices, span, chord, label.bass()))
                    .is_some()
            }
            BassHeard::UnderLine => {
                // The line is every note since the chord sounded under it, and those by which it goes on.
                let line = (notes.bass.slice() + 1..=now).filter_map(lowest).flat_map(goes_on);
                let slices = &self.only.hears(notes.notes().chain(line)).slices()[..=last];
                let basses = Basses::of(slices, now, chord, over.0);
                basses.heard_under_a_line(slices, now, chord, label.bass()).is_some()
            }
            BassHeard::TonicPedal => {
                // The pedal may be struck again, and all the notes at the moment tell that they state no chord with it.
                let first = notes.also.iter().map(HeardNote::slice).fold(now, usize::min);
                let pedal = (first..=now).filter_map(lowest);
                let at_moment = sounding_at(all, now);
                let slices = self.only.hears(notes.notes().chain(pedal).chain(at_moment)).slices();
                tonic_pedal::under(slices, (first + 1, now, last), label).is_some()
            }
        }
    }

    /// Returns what the notes of some slices lack to bear out a reading over a span of its chord, if anything.
    fn bears_out(&self, slices: &[Slice], label: &Label, over: ChordSpan) -> Option<Lacking> {
        let heard = Heard::at(self.analysis, slices, self.now, self.lag);
        MomentNotes::of(&heard).bear_out_over(&heard, label, over).err()
    }

    fn check_left_out(&mut self, label: &Label, why: &LeftOut, checked: &mut Checked) {
        let now = self.now;
        let (kind, stands) = match why {
            LeftOut::KeyNotInPlay { .. } => return,
            LeftOut::NotBorneOut { lacking: Lacking::Bass { needed, .. }, over } => {
                let slices = self.only.with(now, (*needed, true));
                let lacking = self.bears_out(&slices, label, *over);
                ("NotBorneOut, bass", !matches!(lacking, Some(Lacking::Bass { .. })))
            }
            LeftOut::NotBorneOut { lacking: Lacking::Members(silent), over } => {
                let silent: Vec<Tpc> = silent.iter().collect();
                // Where one of them makes another chord with the notes at one slice, it is added at another.
                let borne_out = |at: usize| {
                    let mut slices = self.only.all.to_vec();
                    silent.iter().for_each(|&member| add(&mut slices[at], member, false));
                    self.bears_out(&slices, label, *over).is_none()
                };
                let mut sounding = self.sounding_in(*over).peekable();
                if sounding.peek().is_none() {
                    return;
                }
                let stands = !silent.is_empty() && sounding.any(borne_out);
                ("NotBorneOut, members", stands)
            }
            LeftOut::LetGo(gone) => {
                let notes = || gone.steps().flat_map(|step| [step.from, step.to]);
                let first = gone.steps().map(|step| step.from.slice()).min().unwrap_or(now);
                let slices = &self.only.hears(notes()).slices()[..=self.last];
                ("LetGo", let_go(slices, (first, self.last), now, label).is_some())
            }
            LeftOut::KeptOut(stray) => match stray.by {
                StrayBy::ChordNotSuggested(_) => ("KeptOut, not suggested", self.is_stray(label, stray)),
                StrayBy::UpperLine { entering: bass } => {
                    let last = self.last;
                    let slices = &self.only.all[..=last];
                    let stands =
                        entering(slices, (now, now, bass.slice()), label.chord(), bass.tpc()).is_some();
                    ("KeptOut, upper line", stands)
                }
                StrayBy::FigureNote { lowest } => {
                    let slices = &self.only.hears(stray.notes()).slices()[..=self.last];
                    let basses =
                        Basses::of(slices, now, label.chord(), lowest.slice().min(stray.note.slice()));
                    ("KeptOut, figure note", basses.figure_note(label.bass()).is_some())
                }
            },
        };
        checked.count(kind, stands, || describe(now, label, why));
    }

    /// Returns the moment's slice and those of the span, without those where nothing sounds.
    fn sounding_in(&self, over: ChordSpan) -> impl Iterator<Item = usize> + '_ {
        let sounds = |&at: &usize| !self.only.all[at].notes.is_empty();
        [self.now].into_iter().chain(over.0..=over.1).filter(sounds)
    }

    /// Whether a note keeps the chord out alone. The reason doesn't say where the chord ends: it may end before the note after
    /// the stray, which could otherwise resolve it.
    fn is_stray(&mut self, label: &Label, stray: &Stray) -> bool {
        let StrayBy::ChordNotSuggested(by) = stray.by else { return false };
        let onset = stray.note.slice();
        // The note before in its line tells that it is no pedal point.
        let all = self.only.all;
        let before = match previous_across_rest(all, onset, stray.note.note(all), f64::INFINITY) {
            Adjacent::Note { slice, index } => Some(HeardNote::at(all, (slice, index))),
            Adjacent::Silence | Adjacent::Beyond => None,
        };
        let slices = &self.only.hears(stray.notes().into_iter().chain(before)).slices()[..=self.last];
        let ends = [Some(self.last), by.next.map(|next| next.slice() - 1)];
        let is_out = |end| stray_note(slices, label.chord(), (onset, end), self.now).is_some();
        ends.into_iter().flatten().any(is_out)
    }
}
