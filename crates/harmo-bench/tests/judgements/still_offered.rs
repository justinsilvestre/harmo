use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::judgements::still_offered::{AtRun, count, wrong_by_kind};
use harmo_bench::judgements::{Found, Judged, Judgement, Subject};
use harmo_bench::offered::lists::Offer;
use harmo_bench::practical::Category;

fn judged(verdicts: &[&str]) -> Judged {
    let judgement =
        |verdict: &&str| Judgement { verdict: verdict.to_string(), reason: String::new(), by: String::new() };
    Judged {
        piece: "piece".into(),
        time: 0.0,
        subject: Subject::Reading,
        named: "C: I".into(),
        judgements: verdicts.iter().map(judgement).collect(),
    }
}

fn at<'a>(judged: &'a Judged, is_offered: bool, kind: &str) -> AtRun<'a> {
    let c = tpc_from_name("C").unwrap();
    let label = Label::new(Key::new(c, Mode::Major), None, Chord::new(c, Quality::Major), c);
    let offer = Offer { label, verdicts: [Category::Unexplained; 3] };
    AtRun {
        judged,
        place: "1.1".into(),
        piece: "piece",
        offered: is_offered.then_some(offer),
        kind: kind.into(),
    }
}

#[test]
fn readings_are_counted_by_what_the_judges_found_and_whether_they_are_offered() {
    let (wrong, split) = (judged(&["wrong", "wrong"]), judged(&["wrong", "plausible"]));
    let found = [at(&wrong, true, ""), at(&wrong, false, ""), at(&wrong, false, ""), at(&split, true, "")];
    assert_eq!(count(&found, Found::WrongByAll), (1, 2));
}

#[test]
fn the_kind_with_the_most_wrong_readings_still_offered_comes_first() {
    let (wrong, split) = (judged(&["wrong"]), judged(&["wrong", "plausible"]));
    let found = [
        at(&wrong, true, "key: relative"),
        at(&wrong, true, "chord: another root"),
        at(&wrong, true, "chord: another root"),
        at(&split, true, "key: relative"),
        at(&wrong, false, "key: relative"),
    ];
    let kinds: Vec<(&str, usize)> =
        wrong_by_kind(&found).into_iter().map(|(kind, readings)| (kind, readings.len())).collect();
    assert_eq!(kinds, [("chord: another root", 2), ("key: relative", 1)]);
}
