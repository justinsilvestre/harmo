use harmo::engine::bass::*;
use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;

fn note(name: &str) -> Option<(i32, Tpc)> {
    Some((48, tpc_from_name(name).unwrap()))
}

fn bass(bass: &str, rival: &str) -> Bass {
    Bass { note: note(bass), rivals: [note(rival), None, None], ..Bass::default() }
}

#[test]
fn a_rival_that_comes_to_differ_from_the_bass_is_opened() {
    let opened = bass("C", "E").new_rivals(&bass("E", "E"));
    assert_eq!(opened.iter().map(|b| (b.note, b.follows)).collect::<Vec<_>>(), [(note("E"), 1)]);
}

#[test]
fn a_rival_that_already_differed_is_not_opened_again() {
    assert!(bass("C", "E").new_rivals(&bass("G", "E")).is_empty());
}

#[test]
fn a_segment_following_a_rival_opens_none() {
    let following = Bass { follows: 1, ..bass("C", "E") };
    assert!(following.new_rivals(&bass("E", "E")).is_empty());
}
