//! The vocabulary gives each hearing of a chord one notation, so that the search never holds one hearing
//! written two ways (measures.md, "What counts as written differently").

use harmo::engine::model::{Category, Function};
use harmo::pitch::pitch_class;
use harmo::rules::function::vocabulary::interpret;
use harmo::theory::chord::{Chord, QUALITIES};
use harmo::theory::key::{Key, all_keys};

/// Every chord whose root is spelled with at most two sharps or flats.
fn chords() -> impl Iterator<Item = Chord> {
    let roots = all_keys().iter().map(|key| key.tonic);
    let mut roots: Vec<i32> = roots.collect();
    roots.sort();
    roots.dedup();
    roots.into_iter().flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)))
}

/// Every reading of every chord in every key.
fn readings() -> impl Iterator<Item = (Chord, Function)> {
    let in_keys =
        |chord: Chord| all_keys().iter().flat_map(move |&key| interpret(key, chord)).map(move |f| (chord, f));
    chords().flat_map(in_keys)
}

#[test]
fn no_chord_is_read_in_two_spellings_of_one_key() {
    let sounds = |key: Key| (pitch_class(key.tonic), key.mode);
    let doubled = chords().filter(|&chord| {
        let keys: Vec<Key> =
            all_keys().iter().copied().filter(|&key| !interpret(key, chord).is_empty()).collect();
        keys.iter().any(|&a| keys.iter().any(|&b| a != b && sounds(a) == sounds(b)))
    });
    assert_eq!(doubled.count(), 0);
}

#[test]
fn a_chord_is_applied_to_a_degree_in_one_mode_only() {
    let doubled = chords().flat_map(|chord| all_keys().iter().map(move |&key| interpret(key, chord))).filter(
        |functions| {
            let targets: Vec<Key> = functions.iter().filter_map(|f| f.tonicized).collect();
            targets.iter().any(|&a| targets.iter().any(|&b| a != b && a.tonic == b.tonic))
        },
    );
    assert_eq!(doubled.count(), 0);
}

#[test]
fn no_chord_is_read_as_the_tonic_of_the_key_it_is_applied_to() {
    let is_tonic_of_target = |(chord, function): &(Chord, Function)| {
        function.tonicized.is_some_and(|target| target.tonic == chord.root)
    };
    let applied = readings().filter(|(_, function)| function.category == Category::Applied);
    assert_eq!(applied.filter(is_tonic_of_target).count(), 0);
}
