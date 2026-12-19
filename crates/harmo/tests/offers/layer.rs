use harmo::offers::layer::*;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Quality;

#[test]
fn chord_name_writes_root_quality_and_inversion() {
    let chord =
        ChordName { root: tpc_from_name("Bb").unwrap(), quality: Quality::DominantSeventh, inversion: 1 };
    assert_eq!(chord.name(), "Bb Mm7 65");
}
