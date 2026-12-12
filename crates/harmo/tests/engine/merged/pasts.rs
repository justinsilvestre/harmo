use harmo::engine::merged::pasts::PastsRecord;
use harmo::engine::model::KeyHypothesisId;

fn ids(ids: &[u32]) -> Vec<KeyHypothesisId> {
    ids.iter().map(|&id| KeyHypothesisId::new(id)).collect()
}

/// Two slices: hypotheses 10 and 12 at the first, 20 at the second.
fn record() -> PastsRecord {
    let mut record = PastsRecord::new();
    record.write_slice(&[(10, ids(&[7, 3, 300])), (12, ids(&[9]))]);
    record.write_slice(&[(20, ids(&[12, 10, 100_000]))]);
    record
}

#[test]
fn the_pasts_written_are_read_back_by_the_hypothesis_they_name() {
    let pasts: Vec<_> = record().of(KeyHypothesisId::new(10)).collect();
    assert_eq!(pasts, ids(&[3, 7, 300]));
}

#[test]
fn a_hypothesis_between_two_with_pasts_has_none() {
    assert_eq!(record().of(KeyHypothesisId::new(11)).count(), 0);
}

#[test]
fn a_hypothesis_after_every_slice_written_has_none() {
    assert_eq!(record().of(KeyHypothesisId::new(21)).count(), 0);
}

#[test]
fn the_pasts_of_a_later_slice_are_read_from_its_own_block() {
    let pasts: Vec<_> = record().of(KeyHypothesisId::new(20)).collect();
    assert_eq!(pasts, ids(&[10, 12, 100_000]));
}

#[test]
fn the_record_of_the_first_hypotheses_leaves_out_every_later_one() {
    let first = record().of_first(12);
    assert_eq!(first.of(KeyHypothesisId::new(12)).count() + first.of(KeyHypothesisId::new(20)).count(), 0);
}

#[test]
fn the_record_of_the_first_hypotheses_keeps_the_earlier_ones() {
    let pasts: Vec<_> = record().of_first(12).of(KeyHypothesisId::new(10)).collect();
    assert_eq!(pasts, ids(&[3, 7, 300]));
}
