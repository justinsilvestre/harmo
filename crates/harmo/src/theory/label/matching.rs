//! Exact matches of labels.

use crate::theory::label::Label;

/// Reports which parts of two labels are the same, in this order: the key, the Roman numeral's degree (with the key
/// it is applied to), the chord's quality, its inversion, its root, all of these, and the chord (quality, inversion
/// and root) whatever the key.
pub fn feature_matches(a: &Label, b: &Label) -> [bool; 7] {
    let key = a.key == b.key;
    let degree = a.degree == b.degree && a.secondary == b.secondary;
    let quality = a.quality == b.quality;
    let inversion = a.inversion == b.inversion;
    let root = a.root == b.root;
    let chord = quality && inversion && root;
    [key, degree, quality, inversion, root, key && degree && chord, chord]
}

/// Reports whether a label is exactly another: the same key, Roman numeral, chord and inversion.
/// Against an expert's label, this is the verdict right.
pub fn is_exact_match(a: &Label, b: &Label) -> bool {
    feature_matches(a, b)[5]
}
