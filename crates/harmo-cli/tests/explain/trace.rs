//! End-to-end tests of `explain --trace`: that what the trace says of a reading agrees with what the engine
//! held and offered, on the test fixtures, and that recording it changes nothing the search does.

use harmo::engine::search::analyze;
use harmo::engine::search::audit::Outcome;
use harmo::engine::search::listener::chord::NoEntry;
use harmo::engine::search::listener::trace::conditions::{self, Basis};
use harmo::engine::search::listener::trace::{self, Fate, LocalLeft, Record, Target};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offer::pool::reasons::Offered;
use harmo::offers::offered::holders::{chosen_at, offered_from};
use harmo::offers::offered::reasons::LetIn;
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::stated::Missing;
use harmo::rules::key::in_play::Sign;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_cli::analyze::{ScoreSearch, search_score};
use harmo_cli::args::Args;
use harmo_cli::explain::trace::steps::{chain, lines};
use harmo_cli::explain::trace::words::Music;
use harmo_cli::explain::trace::{Trace, Traced, traced};
use std::path::Path;

const FIXTURES: [&str; 2] = ["cadence.musicxml", "modulation.musicxml"];

/// How many quarter notes after a moment the listener first hears it, as `analyze` and the viewer offer it.
const EARLY_LAG: f64 = 2.0;

pub fn listener_args() -> Args {
    let words = ["explain"];
    Args::parse(words.into_iter().map(String::from))
}

/// The fixture read and searched by the engine, its readings offered as the bench judges them.
pub fn searched(fixture: &str) -> (Score, ScoreSearch) {
    let path = format!("../../tests/fixtures/{fixture}");
    let score = read_score(Path::new(&path)).unwrap();
    let mut search = search_score(&listener_args(), &score).unwrap();
    search.config.offers = search.config.offers.settled();
    (score, search)
}

/// The readings offered for the moment of slice `at`, `lag` quarter notes after it.
pub fn offered(search: &ScoreSearch, at: usize, lag: f64) -> Vec<Label> {
    let heard = Heard::at(&search.analysis, &search.slices, at, lag);
    let offers = &search.config.offers;
    let pool = OfferPool::for_offers(&heard, offers);
    pool.map(|pool| offered_from(&heard, &pool, offers)).unwrap_or_default()
}

/// Each moment of the fixture with each reading offered for it, as the bench judges them or as first heard.
pub fn cases(search: &ScoreSearch) -> Vec<(usize, Label)> {
    let mut cases = Vec::new();
    for at in 0..search.slices.len() {
        let mut labels = offered(search, at, search.config.offers.offer_lag);
        for label in offered(search, at, EARLY_LAG) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        cases.extend(labels.into_iter().map(|label| (at, label)));
    }
    cases
}

#[test]
fn the_trace_calls_a_reading_offered_exactly_where_it_is_offered() {
    let mut kinds = (0, 0);
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
            let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
            let says_offered =
                chain(&traced, &traced.record, music)[0].contains(": among the readings offered");
            let is_offered = offered(&search, at, search.config.offers.offer_lag).contains(&label);
            assert_eq!(says_offered, is_offered, "{fixture} at slice {at}: {}", label.figure());
            if is_offered { kinds.0 += 1 } else { kinds.1 += 1 }
        }
    }
    assert!(kinds.0 > 0 && kinds.1 > 0, "offered and unoffered readings both traced: {kinds:?}");
}

/// Reports whether an interpretation stored after slice `after` gives the moment `at` the target's chord in its key,
/// in its own history.
fn holds_after(search: &ScoreSearch, target: &Target, after: usize) -> bool {
    let layers = &search.analysis.layers;
    let stored: Vec<_> = layers.key.ranking(after).map(|r| r.iter().collect()).unwrap_or_default();
    stored.into_iter().any(|id| {
        let mut path = layers.key.path_back(id).map(|h| layers.segment(h));
        path.find(|s| s.heard.start as usize <= target.at).is_some_and(|s| target.holds_chord(&s.label()))
    })
}

/// The slice at which the trace says the last interpretations holding the reading were ruled out after the moment.
fn ruled_out_after(record: &Record) -> Option<usize> {
    let after = record.onward.iter().filter(|o| o.slice > record.target.at);
    after.into_iter().find(|o| o.states == 0).map(|o| o.slice)
}

#[test]
fn a_reading_the_trace_calls_ruled_out_after_the_moment_is_in_no_state_held_after_that_place() {
    let mut checked = 0;
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let record = traced(&listener_args(), (&score, &search), at, &[label]).unwrap().record;
            if let Some(slice) = ruled_out_after(&record) {
                assert!(!holds_after(&search, &record.target, slice), "{fixture} at slice {at}");
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "some reading traced is ruled out after its moment");
}

#[test]
fn a_reading_the_trace_follows_to_the_moment_is_held_there() {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let record = traced(&listener_args(), (&score, &search), at, &[label]).unwrap().record;
            let followed = record.onward.iter().find(|o| o.slice == at).is_some_and(|o| o.own > 0);
            assert_eq!(followed, holds_after(&search, &record.target, at), "{fixture} at slice {at}");
        }
    }
}

#[test]
fn recording_a_trace_changes_nothing_the_search_holds() {
    for fixture in FIXTURES {
        let (_, search) = searched(fixture);
        let (slices, rules, engine) = (&search.slices, &search.rules, &search.config.offers.engine);
        let reading = offered(&search, slices.len() / 2, EARLY_LAG)[0];
        let until = lagged_slice(slices, slices.len() / 2, search.config.offers.offer_lag);
        trace::start(&[Target { reading, at: slices.len() / 2, from: 0, until }]);
        let recorded = analyze(slices, rules, engine);
        trace::finish();
        let rankings = |analysis: &harmo::engine::search::Analysis| -> Vec<Vec<_>> {
            (0..slices.len()).map(|s| analysis.layers.key.ranking(s).unwrap().iter().collect()).collect()
        };
        assert_eq!(rankings(&recorded), rankings(&search.analysis), "{fixture}");
    }
}

/// The highest decision number of docs/design/listener-state.md: the last item of its list of decisions.
fn decisions_in_design() -> u8 {
    let path = "../../docs/design/listener-state.md".to_string();
    let design = std::fs::read_to_string(path).unwrap();
    let list = design.split("## Decisions the sources do not settle").nth(1).unwrap();
    let numbers = list.lines().filter_map(|line| line.split_once(". **")?.0.trim().parse::<u8>().ok());
    numbers.max().unwrap()
}

#[test]
fn every_condition_the_trace_names_cites_a_decision_the_design_numbers() {
    let ruled = [
        Ruled::Unstated(Missing::Root),
        Ruled::Unstated(Missing::Seventh),
        Ruled::Unstated(Missing::Fifth),
        Ruled::Unstated(Missing::Altered),
        Ruled::NoKind,
        Ruled::UnansweredAnticipation,
        Ruled::ChangeByLeap,
        Ruled::ChangeAfterRest,
        Ruled::ChangeNotReturned,
    ];
    let fates = [
        Fate::Held,
        Fate::Answer,
        Fate::Merged,
        Fate::NoEntry(NoEntry::NothingPointsAway),
        Fate::NoEntry(NoEntry::LineStays),
        Fate::NoEntry(NoEntry::LacksLine),
        Fate::OpeningScale,
        Fate::OpeningSettled,
        Fate::OpeningKeyLacks,
        Fate::KeyOutOfPlay,
        Fate::PivotUnborne,
    ];
    let signs = [
        Sign::Applied,
        Sign::TonicSixFour,
        Sign::TonicAfterDominant,
        Sign::Direct,
        Sign::Subtonic,
        Sign::AugmentedSixth,
        Sign::Return,
    ];
    let all = (fates.into_iter().chain(ruled.map(Fate::Ruled)).map(conditions::of_fate))
        .chain(signs.map(conditions::of_sign))
        .chain([
            conditions::OPENING_READING,
            conditions::CONFIRMED,
            conditions::GIVEN_UP,
            conditions::GIVEN_UP_AT_OPENING,
            conditions::OPENING_TONIC,
            conditions::UNFITTED,
            conditions::BORNE_OUT,
            conditions::KEY_HEARD,
            conditions::LOCAL_LAPSED,
            conditions::LOCAL_REPLACED,
            conditions::LOCAL_ENDED,
            conditions::NONE_BORNE_OUT,
            conditions::KEY_HELD,
        ]);
    let highest = decisions_in_design();
    for condition in all {
        let cites = match condition.basis {
            Basis::Decision(n) => (1..=highest).contains(&n),
            Basis::Principle(n) => (1..=5).contains(&n),
            Basis::None => true,
        };
        assert!(cites, "{} cites {:?}", condition.code, condition.basis);
        let named = condition.basis == Basis::None
            || conditions::rule_name(condition.basis) != "a rule of the design";
        assert!(named, "{:?} has no name of its own", condition.basis);
    }
}

/// Every reading traced on the fixtures at their moments, with its record and lines.
fn all_traced() -> Vec<(Record, Vec<String>)> {
    let mut all = Vec::new();
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
            let lines = chain(
                &traced,
                &traced.record,
                Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] },
            );
            all.push((traced.record, lines));
        }
        let at = search.slices.len() / 2;
        let other = offered(&search, at, EARLY_LAG)[0];
        let unoffered = harmo::theory::label::Label::new(
            harmo::theory::key::Key::new(other.key.tonic + 6, other.key.mode),
            None,
            other.chord(),
            other.bass(),
        );
        let traced = traced(&listener_args(), (&score, &search), at, &[unoffered]).unwrap();
        let lines = chain(
            &traced,
            &traced.record,
            Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] },
        );
        all.push((traced.record, lines));
    }
    all
}

#[test]
fn a_note_named_as_ruling_a_chord_out_lies_outside_that_chord() {
    let mut named = 0;
    for (record, _) in all_traced() {
        for fate in record.fates.iter().filter(|f| f.culprit.is_some()) {
            let note = fate.culprit.unwrap().note;
            assert!(fate.now.chord().member_index_enharmonic(note.tpc).is_none());
            named += 1;
        }
    }
    assert!(named > 0, "some chord traced is ruled out by a note");
}

#[test]
fn where_no_sign_lets_a_reading_open_every_key_held_was_tried_and_gave_none() {
    for (record, _) in all_traced() {
        let tried = record.openings.iter().flat_map(|o| &o.tried);
        for (t, _) in tried.filter(|(t, _)| t.outcome() == Some(Outcome::NoSign) && t.keys.is_some()) {
            assert!(!t.signs.is_empty() && t.signs.iter().all(|(_, tests)| tests.iter().any(|(_, p)| !p)));
        }
    }
}

#[test]
fn the_trace_of_a_reading_not_offered_opens_with_a_summary() {
    for (_, lines) in all_traced() {
        if lines[0].contains(": not among the readings offered") {
            assert!(lines[1].starts_with("- Summary: "), "{}", lines.join("\n"));
        }
    }
}

#[test]
fn the_trace_lists_each_reading_offered_and_with_all_gives_each_its_steps() {
    let (score, search) = searched(FIXTURES[1]);
    let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
    let (at, label) = cases(&search)[0];
    let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
    let all = harmo_cli::explain::trace::steps::lines(&traced, music, true);
    let headings = all.iter().filter(|line| line.starts_with("Reading: ")).count();
    let mut asked = vec![label];
    asked.extend(traced.offered.iter().map(|(label, _, _)| *label).filter(|offered| *offered != label));
    assert_eq!(headings, asked.len(), "{}", all.join("\n"));
    let section = all
        .iter()
        .skip(1)
        .take_while(|line| !line.starts_with("Reading: ") && !line.starts_with("Shared by "));
    // A possible key that gives no reading offered has a line of its own under the keys, not a reading.
    let listed =
        section.filter(|line| line.starts_with("  ") && !line.contains(": no reading offered")).count();
    assert_eq!(listed, traced.offered.len(), "{}", all.join("\n"));
    let headed = all.iter().position(|line| line.starts_with("Reading: ")).unwrap_or(all.len());
    let shared: Vec<&String> = all[..headed].iter().filter(|line| !line.starts_with("Shared by ")).collect();
    let after = &all[headed..];
    let steps = |line: &String| line.starts_with("- ") || line.starts_with("  ");
    let repeated = shared.iter().filter(|line| steps(line) && after.contains(line)).count();
    assert!(repeated == 0 || asked.len() == 1, "{}", all.join("\n"));
    let shown = all.iter().map(|line| harmo_cli::explain::trace::words::show_code(line, false));
    assert!(shown.clone().all(|line| !line.contains(" · ")), "{}", all.join("\n"));
    assert!(shown.clone().all(|line| !line.contains("decision ")), "{}", all.join("\n"));
}

#[test]
fn a_reading_followed_but_not_offered_is_left_out_by_what_the_offering_recorded() {
    let mut checked = 0;
    for (record, lines) in all_traced() {
        let Some(summary) = lines.get(1).filter(|line| line.starts_with("- Summary: heard so until")) else {
            continue;
        };
        checked += 1;
        assert!(!record.offer_entries.is_empty(), "the offering recorded nothing: {summary}");
        let code = record.not_offered().map_or("listener::bass", |why| conditions::of_not_offered(why).code);
        assert!(summary.ends_with(code), "{code} expected: {summary}");
    }
    assert!(checked > 0, "some reading traced is followed to the report point and not offered");
}

#[test]
fn the_rules_a_trace_names_as_proposing_a_chord_propose_it_there() {
    use harmo::engine::chord::hooks::ChordHook;
    use harmo::engine::rule::Hook;
    let rules = harmo::rules::default_rules();
    let proposer = |id: &str| {
        let rule = rules.iter().find(|rule| rule.id == id).expect("a rule of that id");
        let params: Vec<f64> = rule.params.iter().map(|param| param.default).collect();
        rule.hooks.iter().find_map(|hook| match hook {
            Hook::Chord(ChordHook::Propose(f)) => Some((*f, params.clone())),
            _ => None,
        })
    };
    let mut checked = 0;
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let record = traced(&listener_args(), (&score, &search), at, &[label]).unwrap().record;
            for proposal in record.proposals.iter().filter(|p| p.chord) {
                assert!(!proposal.by.is_empty(), "a chord proposed by no rule at slice {}", proposal.slice);
                for id in &proposal.by {
                    let (propose, params) = proposer(id).expect("a proposing rule");
                    let chords = propose(&search.slices, proposal.slice, &params);
                    assert!(
                        chords.contains(&label.chord()),
                        "{id} does not propose it at slice {}",
                        proposal.slice
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 0);
}

#[test]
fn a_reading_whose_chord_the_notes_do_not_suggest_at_the_moment_is_told_so_first() {
    let mut checked = 0;
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let at = search.slices.len() / 2;
        let other = offered(&search, at, EARLY_LAG)[0];
        let rules =
            harmo::engine::ruleset::RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap();
        let proposed = rules.chord.propose(&search.slices, at);
        let shifts = [6, 3, -3, 4, -4, 2, -2];
        let Some(chord) = (shifts.iter())
            .map(|shift| harmo::theory::chord::Chord::new(other.chord().root + shift, other.chord().quality))
            .find(|chord| !proposed.iter().any(|(offered, _)| offered == chord))
        else {
            continue;
        };
        let key = harmo::theory::key::Key::new(chord.root, other.key.mode);
        let label = Label::new(key, None, chord, chord.root);
        let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
        let lines = chain(
            &traced,
            &traced.record,
            Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] },
        );
        let at_moment = traced.record.proposals.iter().find(|p| p.slice == at).expect("a proposal recorded");
        assert!(!at_moment.chord, "the record has the chord proposed at the moment");
        assert!(lines[1].contains("the notes do not suggest"), "not told first: {}", lines[1]);
        assert_eq!(
            lines[2],
            format!(
                "- Earlier, before {}:",
                Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] }.place(at)
            )
        );
        for (id, tests) in rules.chord.unproposed(&search.slices, at, chord) {
            assert!(!tests.is_empty(), "{id} fails no test");
            assert!(lines[1].contains(id), "{id} not named: {}", lines[1]);
        }
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn a_key_not_in_force_is_told_by_the_last_change_in_its_standing_before_the_moment() {
    use harmo::theory::key::{Key, Mode};
    let (mut checked, mut locals) = (0, 0);
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
        let early = OfferConfig { offer_lag: EARLY_LAG, ..search.config.offers.clone() };
        // Each chord the search gives is tried in other keys, so that the sample does not depend on which readings are
        // offered or in what order.
        let moments = (search.slices.len() / 2..search.slices.len()).step_by(3);
        let chords = moments.flat_map(|at| {
            let mut chords: Vec<Label> = Vec::new();
            for label in chosen_at(&search.analysis, &search.slices, at, &early) {
                if !chords.iter().any(|c| c.chord() == label.chord() && c.bass() == label.bass()) {
                    chords.push(label);
                }
            }
            chords.into_iter().map(move |label| (at, label))
        });
        for (at, sounding) in chords {
            for (tonic, mode) in (-6..=6).flat_map(|t| [(t, Mode::Major), (t, Mode::Minor)]) {
                let label = Label::new(Key::new(tonic, mode), None, sounding.chord(), sounding.bass());
                if label.key == sounding.key {
                    continue;
                }
                let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
                let lines = chain(&traced, &traced.record, music);
                let Some(summary) = lines.get(1) else { continue };
                let told = ["was last possible as a local key", "was ruled out as a key", "stopped being"];
                if !told.iter().any(|t| summary.contains(t)) {
                    continue;
                }
                let standing = &traced.record.standing;
                let last_loss = (1..standing.len())
                    .rev()
                    .find(|&i| standing[i].0 <= at && standing[i - 1].1.any() && !standing[i].1.any())
                    .map(|i| standing[i].0)
                    .expect("a loss recorded");
                let regained = standing.iter().any(|&(slice, s)| slice > last_loss && slice <= at && s.any());
                assert!(!regained, "the key stood again after the change named: {summary}");
                // A local key is told by where it last left the interpretations that lead to the moment, and how.
                let left = traced.record.local_left.as_ref().filter(|_| summary.contains("as a local key"));
                let place = music.place(left.map_or(last_loss, |left| left.0));
                let named =
                    summary.contains(&format!("until {place},")) || summary.contains(&format!("at {place}"));
                assert!(named, "{place} not named as the last change: {summary}");
                if let Some((_, whys)) = left {
                    let code = match whys {
                        _ if whys.iter().any(|w| matches!(w, LocalLeft::Replaced(..))) => "memory::key::play",
                        _ if whys.contains(&LocalLeft::Lapsed) => "memory::key::play::past_applied",
                        _ => "rules::key::in_play::goes_on_in",
                    };
                    assert!(summary.contains(&format!(" · {code} ")), "{code} expected: {summary}");
                }
                checked += 1;
                locals += usize::from(summary.contains("was last possible as a local key"));
            }
        }
    }
    assert!(checked > 0 && locals > 0, "{checked} told, {locals} by a local key");
}

#[test]
fn beats_are_written_as_musicians_count_them() {
    use harmo_cli::explain::trace::words::beat;
    // 4/4 and 3/4: quarter-note beats.
    assert_eq!(beat(0.0, 1.0), "beat 1");
    assert_eq!(beat(0.5, 1.0), "the second half of beat 1");
    assert_eq!(beat(1.25, 1.0), "the second sixteenth of beat 2");
    assert_eq!(beat(3.75, 1.0), "the last sixteenth of beat 4");
    assert_eq!(beat(1.0 + 1.0 / 3.0, 1.0), "the second triplet eighth of beat 2");
    assert_eq!(beat(2.5, 1.0), "the second half of beat 3");
    assert_eq!(beat(0.999_999_9, 1.0), "beat 2");
    assert_eq!(beat(0.1, 1.0), "beat 1.1");
    // 2/2: half-note beats.
    assert_eq!(beat(2.0, 2.0), "beat 2");
    assert_eq!(beat(1.0, 2.0), "the second half of beat 1");
    assert_eq!(beat(3.5, 2.0), "the last eighth of beat 2");
    assert_eq!(beat(2.5, 2.0), "the second eighth of beat 2");
    assert_eq!(beat(2.0 + 2.0 / 3.0, 2.0), "the second triplet quarter of beat 2");
    // 6/8: dotted-quarter beats of three eighths.
    assert_eq!(beat(1.5, 1.5), "beat 2");
    assert_eq!(beat(0.5, 1.5), "the second eighth of beat 1");
    assert_eq!(beat(2.5, 1.5), "the last eighth of beat 2");
    assert_eq!(beat(0.25, 1.5), "the second sixteenth of beat 1");
    // 3/8: eighth-note beats.
    assert_eq!(beat(1.25, 0.5), "the second half of beat 3");
}

#[test]
fn a_chord_told_as_continuing_began_before_the_slice_where_it_would_begin_again() {
    let mut checked = 0;
    for (record, _) in all_traced() {
        for opening in &record.openings {
            for (tried, _) in opening.tried.iter().filter(|(t, _)| t.outcome() == Some(Outcome::Restated)) {
                let start = tried.previous_start.expect("where the chord sounding began");
                assert!(start < opening.slice, "began at {start}, not before {}", opening.slice);
                assert_eq!(tried.previous.map(|p| p.chord()), Some(opening.reading.chord()));
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}

/// The line that says why the reading traced is offered, kept by an interpretation still followed.
fn offered_because(traced: &harmo_cli::explain::trace::Traced, music: Music) -> Option<String> {
    let lines = chain(traced, &traced.record, music);
    let line = lines.into_iter().find(|line| line.starts_with("- Offered because "))?;
    (line.contains("among the readings it keeps") || line.contains("kept that reading")).then_some(line)
}

#[test]
fn a_reading_offered_says_its_notes_sound_only_where_the_notes_bear_out_some_reading() {
    let mut checked = 0;
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
        for (at, label) in cases(&search).into_iter().step_by(4) {
            let mut traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
            let Some(line) = offered_because(&traced, music) else { continue };
            assert!(line.contains(" sound ") && !line.contains("bear out no reading"), "{line}");
            // Where the notes bear out no reading of the moment, the offering leaves none out by them (decision 24),
            // and the trace says so in place of naming notes that sound.
            let offered = traced.offered.iter_mut().find(|(offered, _, _)| *offered == label).unwrap();
            offered.1 = LetIn::Held(Offered::NoneBorneOut);
            let line = offered_because(&traced, music).unwrap();
            assert!(line.contains("the notes bear out no reading of"), "{line}");
            assert!(line.contains("have not all sounded") && !line.contains(" sound "), "{line}");
            assert!(line.ends_with("· decision 24 · offer::pool::judge"), "{line}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn a_local_key_is_told_gone_by_how_it_left_the_interpretations_that_lead_to_the_moment() {
    use harmo::engine::search::listener::trace::SignHeard;
    use harmo::theory::key::{Key, Mode};
    use harmo_cli::explain::trace::steps::local_left;
    let (score, search) = searched(FIXTURES[1]);
    let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
    let at = search.slices.len() / 2;
    let label = offered(&search, at, EARLY_LAG)[0];
    let local = Key::new(label.key.tonic + 2, Mode::Major);
    let asked = Label::new(local, None, label.chord(), label.bass());
    let mut record = traced(&listener_args(), (&score, &search), at, &[asked]).unwrap().record;
    // The key stood as a local key from slice 2 and left every interpretation held at slice 5; those that lead to the
    // moment lost it at slice 4.
    let stands = |local| trace::record::Standing { opening: false, established: false, local };
    record.standing = vec![(0, stands(false)), (2, stands(true)), (5, stands(false))];
    let third = Key::new(local.tonic - 1, Mode::Minor);
    let chord =
        harmo::theory::chord::Chord { root: third.tonic + 1, quality: harmo::theory::chord::Quality::Major };
    let sign = SignHeard { slice: 4, start: 4, key: third, sign: Sign::Applied, chord };
    let place = music.place(4);
    let cases = [
        (vec![LocalLeft::Replaced(sign, label.key)], conditions::LOCAL_REPLACED.code),
        (vec![LocalLeft::Lapsed, LocalLeft::Replaced(sign, label.key)], conditions::LOCAL_REPLACED.code),
        (vec![LocalLeft::Lapsed], conditions::LOCAL_LAPSED.code),
        (vec![LocalLeft::GoesOn], conditions::LOCAL_ENDED.code),
    ];
    for (whys, code) in cases {
        let replaced = whys.iter().any(|w| matches!(w, LocalLeft::Replaced(..)));
        record.local_left = Some((4, whys));
        let (condition, clause) = local_left(&record, local, 2, music);
        assert_eq!(condition.code, code, "{clause}");
        assert!(clause.contains(&format!("until {place},")), "{clause}");
        assert!(clause.contains("in the interpretations that lead to those followed at"), "{clause}");
        if replaced {
            let goal = harmo_cli::explain::trace::words::key(third);
            assert!(clause.contains(&format!("and {goal} took its place")), "{clause}");
        }
    }
    // Where none of the interpretations that lead to the moment held it, no cause is told, only where it last stood.
    record.local_left = None;
    let (condition, clause) = local_left(&record, local, 2, music);
    assert_eq!(condition.code, conditions::OFFERED_FROM_STATES.code, "{clause}");
    assert!(clause.contains(&format!("until {},", music.place(5))) && !clause.contains("lapsed"), "{clause}");
}

#[test]
fn a_reading_the_vocabulary_cannot_name_is_left_out_and_the_others_traced() {
    let (_, search) = searched(FIXTURES[0]);
    let at = search.slices.len() / 2;
    let sounding = offered(&search, at, EARLY_LAG)[0];
    let key = harmo::theory::key::Key::new(sounding.key.tonic, sounding.key.mode);
    let named = format!("{} in {}", sounding.figure(), key.name());
    let names = ["V13[no5] in C".to_string(), named.clone(), "not a reading".to_string()];
    let (labels, unnamed) = harmo_cli::explain::trace::labels_named(&names, sounding, &search);
    assert_eq!(labels, vec![sounding], "{named}");
    assert_eq!(unnamed, vec![names[0].clone(), names[2].clone()]);
}

/// Asserts of each reading of the fixtures' moments, offered at once or later, that `holds` accepts its trace and its lines.
fn assert_of_every_trace(holds: impl Fn(&Traced, &[String]) -> bool) {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let traced = traced(&listener_args(), (&score, &search), at, &[label]).unwrap();
            let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
            let lines = lines(&traced, music, true);
            assert!(holds(&traced, &lines), "{fixture} at slice {at}, {}: {lines:#?}", label.figure());
        }
    }
}

#[test]
fn the_keys_possible_from_the_start_are_named_where_the_trace_speaks_of_them() {
    assert_of_every_trace(|_, lines| !lines.iter().any(|line| line.contains("): .")));
}

#[test]
fn no_reading_offered_is_listed_under_the_keys_possible_from_the_start_once_its_key_is_confirmed() {
    assert_of_every_trace(|traced, lines| {
        let possible = lines.iter().position(|line| line.starts_with("- Keys possible from the start"));
        let under = possible.map_or(&[][..], |at| &lines[at + 1..]);
        let readings = under.iter().take_while(|line| line.starts_with("  "));
        let keys = &traced.record.possible_keys;
        readings.filter(|line| line.contains(" over ")).all(|line| {
            keys.iter()
                .any(|&key| line.contains(&format!(" in {} (", harmo_cli::explain::trace::words::key(key))))
        })
    });
}

#[test]
fn why_a_reading_is_not_offered_is_the_summary_of_its_trace() {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for (at, label) in cases(&search) {
            let name = format!("{} in {}", label.figure(), label.key.name());
            let trace = Trace::of(&listener_args(), (&score, &search), at, (&[name], label));
            let Some(Ok(traced)) = &trace.traced else { panic!("{fixture} at slice {at} has a trace") };
            let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
            let summary = chain(traced, &traced.record, music)
                .into_iter()
                .find_map(|line| line.strip_prefix("- Summary: ").map(str::to_lowercase));
            let why = summary.as_ref().map(|_| trace.why_not_offered(true).to_lowercase());
            assert_eq!(why, summary, "{fixture} at slice {at}");
        }
    }
}
