//! What the reader's rules found, in words.

use super::rules::{HOME_COMES_BACK, MAIN_KEY_CLOSES, OPENS_AWAY_FROM_HOME, OWN_DOMINANT};
use super::{ShownBy, Visit};
use crate::readers::Finding;
use crate::theory::label::Label;

/// Says which dominant points to the key visited.
pub fn pointed(visit: &Visit, dominant: &Label) -> Finding {
    let degree = Label { key: visit.key, tonicized: None, secondary: None, ..*dominant }.figure();
    Finding::new(OWN_DOMINANT.id, format!("{degree} of {} points to it", visit.key.in_words()))
}

/// Says what showed that the home key goes on beneath, where `in_a_row` keys were visited one after another.
pub fn found(visit: &Visit, in_a_row: usize) -> Finding {
    let (home, key, degree) = (visit.home.in_words(), visit.key.in_words(), visit.degree());
    let row = match in_a_row {
        1 => String::new(),
        _ => ", and so are the other keys touched on in the same stretch".to_string(),
    };
    match visit.shown_by {
        ShownBy::Return => Finding::new(
            HOME_COMES_BACK.id,
            format!("{home} was heard before and comes back; {key} is the key of its {degree}{row}"),
        ),
        ShownBy::MainKey => Finding::new(
            MAIN_KEY_CLOSES.id,
            format!(
                "the music opened on the tonic of {home}, and its dominant and tonic, both in root position, close \
                 that key after other keys; {key} is the key of its {degree}"
            ),
        ),
        ShownBy::Settling => Finding::new(
            OPENS_AWAY_FROM_HOME.id,
            format!(
                "the music doesn't open on the tonic of its first key, and {home} is the first key to be settled by its \
                 dominant and tonic; {key} is the key of its {degree}{row}"
            ),
        ),
    }
}
