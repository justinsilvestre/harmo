use harmo_bench::differences::beam::absence::Absence;
use harmo_bench::differences::tally::class::*;

#[test]
fn a_reading_cut_by_the_chord_hypothesis_limit_is_not_counted_as_cut_by_width() {
    let mut tally = ClassTally::default();
    tally.add_absence(Absence::ChordHypotheses { after: 0.0 });
    assert_eq!((tally.missing_cut_by_width, tally.missing_cut_by_chord_hypotheses), (0, 1));
}

#[test]
fn a_reading_cut_at_proposal_is_not_counted_as_never_held() {
    let mut tally = ClassTally::default();
    tally.add_absence(Absence::CutAtProposal);
    assert_eq!((tally.missing_never_held, tally.missing_cut_at_proposal), (0, 1));
}
