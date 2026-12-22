//! A dominant foreign to the key held, which that key can't read as an applied or a borrowed chord, brings in the key it leads to
//! (docs/design/listener-state.md, "Applied chords, a return, relative and parallel keys"), checked on the real score.
//! It reads the corpus in `data/` and passes without it.

use crate::common::offered_settled;

/// Kostka, Payne and Almén 2023, Example 18-3b (p. 303): from G major, C7 at the end of m. 1 goes to D minor, V7–vi in
/// F major. Both are offered in F major.
#[test]
fn c7_from_g_major_brings_in_f_major_in_kpa_example_18_3b() {
    for (place, reading) in [(("1", 4.5), "V7 in F"), (("2", 1.0), "vi in F")] {
        let id = "textbooks-kostka-stefan-tonal-harmony-ex18-3b";
        let Some(offered) = offered_settled(id, None, place) else { return };
        let is_offered =
            offered.iter().any(|label| format!("{} in {}", label.figure(), label.key.name()) == reading);
        assert!(is_offered, "{reading} at m. {}, beat {}", place.0, place.1);
    }
}
