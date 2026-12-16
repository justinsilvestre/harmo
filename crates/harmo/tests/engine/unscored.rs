use harmo::engine::unscored::{forbid, touched};

#[test]
fn a_score_touched_where_scores_are_forbidden_fails() {
    let touch = std::panic::catch_unwind(|| {
        let _forbidden = forbid(true);
        touched("a score");
    });
    assert!(touch.is_err());
}

#[test]
fn a_score_touched_where_scores_are_allowed_passes() {
    let _allowed = forbid(false);
    touched("a score");
}

#[test]
fn scores_are_allowed_again_once_the_guard_ends() {
    drop(forbid(true));
    touched("a score");
}

#[test]
fn the_phrase_readers_weights_are_a_score() {
    let read = std::panic::catch_unwind(|| {
        let _forbidden = forbid(true);
        harmo::readers::phrase::score::length_score(8.0, &harmo::readers::phrase::score::WEIGHTS)
    });
    assert!(read.is_err());
}
