//! The title of a corpus piece, from the composer and work that its place in the corpus names.

use harmo_bench::manifest::ManifestPiece;

/// The collections whose pieces are movements of a larger work, with the kind of work they hold.
const MULTI_MOVEMENT: [(&str, &str); 3] =
    [("Quartets", "String Quartet"), ("Piano_Sonatas", "Piano Sonata"), ("Orchestral", "")];

/// Names a corpus piece by its composer and work, such as
/// "Ludwig van Beethoven: String Quartet Op. 131/v" for `Quartets/Beethoven,_Ludwig_van/Op131/5`.
/// Returns None for a piece whose place in the corpus is not known.
pub fn corpus_title(piece: &ManifestPiece) -> Option<String> {
    let parts: Vec<&str> = piece.wir_path.as_deref()?.split('/').collect();
    let [collection, composer, work @ ..] = parts.as_slice() else { return None };
    let work: Vec<String> = work.iter().filter(|part| **part != "_").map(|part| words(part)).collect();
    let work = match MULTI_MOVEMENT.iter().find(|(name, _)| name == collection) {
        Some((_, kind)) => movement_title(kind, &work),
        None => work.join("/"),
    };
    Some(format!("{}: {work}", composer_name(composer)))
}

/// Writes a composer filed as "Surname,_Given_names" with the given names first.
fn composer_name(filed: &str) -> String {
    let filed = filed.replace('_', " ");
    match filed.split_once(',') {
        Some((surname, given)) => format!("{} {surname}", given.trim()),
        None => filed,
    }
}

/// Names a movement as its kind of work, the work's number and the movement in Roman numerals.
fn movement_title(kind: &str, work: &[String]) -> String {
    let title = match work {
        [number @ .., movement] => {
            let movement = movement.parse().map_or(movement.clone(), roman);
            format!("{}/{movement}", number.join("/"))
        }
        [] => String::new(),
    };
    [kind, &title].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

/// Writes a part of a corpus path as words, with catalogue numbers written out ("Op059_No1" as "Op. 59 No. 1").
fn words(part: &str) -> String {
    part.split('_').map(catalogue_number).collect::<Vec<_>>().join(" ")
}

/// Writes an opus, number or Köchel number such as "Op059", "No1" or "K279" as "Op. 59", "No. 1" or "K. 279".
fn catalogue_number(word: &str) -> String {
    for prefix in ["Op", "No", "K"] {
        let number = word.strip_prefix(prefix).filter(|rest| !rest.is_empty());
        if let Some(number) = number.and_then(|rest| rest.parse::<u32>().ok()) {
            return format!("{prefix}. {number}");
        }
    }
    word.to_string()
}

/// Writes a movement number in lower-case Roman numerals.
fn roman(number: u32) -> String {
    const NUMERALS: [(u32, &str); 6] = [(40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut rest = number;
    let mut written = String::new();
    for (value, numeral) in NUMERALS.iter() {
        while rest >= *value {
            written.push_str(numeral);
            rest -= value;
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(wir_path: &str) -> ManifestPiece {
        let json =
            format!(r#"{{"id": "x", "score": "x", "sets": [], "analyses": {{}}, "wir_path": "{wir_path}"}}"#);
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn a_quartet_movement_is_named_by_its_opus_and_movement() {
        let title = corpus_title(&piece("Quartets/Beethoven,_Ludwig_van/Op131/5"));
        assert_eq!(title.unwrap(), "Ludwig van Beethoven: String Quartet Op. 131/v");
    }

    #[test]
    fn a_sonata_in_a_set_is_named_by_its_opus_and_number() {
        let title = corpus_title(&piece("Piano_Sonatas/Beethoven,_Ludwig_van/Op031_No2/1"));
        assert_eq!(title.unwrap(), "Ludwig van Beethoven: Piano Sonata Op. 31 No. 2/i");
    }

    #[test]
    fn a_koechel_number_is_written_out() {
        let title = corpus_title(&piece("Piano_Sonatas/Mozart,_Wolfgang_Amadeus/K279/1"));
        assert_eq!(title.unwrap(), "Wolfgang Amadeus Mozart: Piano Sonata K. 279/i");
    }

    #[test]
    fn a_piece_outside_a_larger_work_keeps_its_numbering() {
        let title = corpus_title(&piece("Early_Choral/Bach,_Johann_Sebastian/Chorales/001"));
        assert_eq!(title.unwrap(), "Johann Sebastian Bach: Chorales/001");
    }

    #[test]
    fn a_placeholder_for_a_missing_work_is_left_out() {
        let title = corpus_title(&piece("Variations_and_Grounds/Beethoven,_Ludwig_van/_/WoO_73"));
        assert_eq!(title.unwrap(), "Ludwig van Beethoven: WoO 73");
    }

    #[test]
    fn a_symphony_movement_has_no_kind_before_its_name() {
        let title = corpus_title(&piece("Orchestral/Haydn,_Franz_Joseph/Symphony_104/1"));
        assert_eq!(title.unwrap(), "Franz Joseph Haydn: Symphony 104/i");
    }

    #[test]
    fn movements_past_ten_are_written_in_roman_numerals() {
        assert_eq!(roman(14), "xiv");
    }
}
