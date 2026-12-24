use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use harmo_bench::offered::lists::*;
use harmo_bench::practical::Category;
use harmo_bench::practical::Kind;
use harmo_bench::practical::tally::OfferedVerdict;

fn label(key: &str, tonicized: Option<&str>, root: &str, quality: Quality, bass: &str) -> Label {
    let key_of = |name: &str| parse_key(name).unwrap();
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(key_of(key), tonicized.map(key_of), chord, tpc_from_name(bass).unwrap())
}

fn applied() -> Label {
    label("C", Some("G"), "D", Quality::DominantSeventh, "F#")
}

fn minor() -> Label {
    label("c#", None, "B#", Quality::DiminishedSeventh, "D#")
}

const RIGHT: OfferedVerdict =
    OfferedVerdict { kind: Kind::Exact, key: Category::Right, chord: Category::Right };
const DOUBTFUL: OfferedVerdict =
    OfferedVerdict { kind: Kind::UnexplainedChord, key: Category::Right, chord: Category::Unexplained };

fn lists() -> OfferedLists {
    let offered =
        vec![vec![applied(), minor()]; 3].into_iter().chain([vec![], vec![minor()]]).collect::<Vec<_>>();
    let verdicts =
        [vec![RIGHT, DOUBTFUL], vec![RIGHT, DOUBTFUL], vec![RIGHT, DOUBTFUL], vec![], vec![DOUBTFUL]];
    OfferedLists::new(&offered, &verdicts, &[true, true, false, true, true])
}

#[test]
fn a_reading_is_written_as_a_musician_reads_it() {
    assert!(reading_text(&applied()).starts_with("C: V65/V|"));
}

#[test]
fn a_reading_reads_back_as_the_same_label() {
    assert_eq!(parse_reading(&reading_text(&minor())), Ok(minor()));
}

#[test]
fn an_applied_reading_reads_back_as_the_same_label() {
    assert_eq!(parse_reading(&reading_text(&applied())), Ok(applied()));
}

#[test]
fn an_unlabelled_frame_ends_a_run() {
    assert_eq!(lists().runs, ["0+2 0rrr,1uru", "3+1 -", "4+1 1uru"]);
}

#[test]
fn the_runs_read_back_as_the_offers_at_each_frame() {
    let offers = vec![Offer {
        label: minor(),
        verdicts: [Category::Unexplained, Category::Right, Category::Unexplained],
    }];
    assert_eq!(lists().decode().unwrap()[2], ListRun { first: 4, length: 1, offers });
}

#[test]
fn a_run_with_nothing_offered_reads_back_empty() {
    assert_eq!(lists().decode().unwrap()[1].offers, vec![]);
}

#[test]
fn a_malformed_run_is_reported() {
    let lists =
        OfferedLists { readings: vec![], runs: vec!["0+2 0rrr".to_string()], options: vec![], ties: None };
    assert!(lists.decode().is_err());
}

#[test]
fn lists_with_no_options_record_none() {
    assert!(lists().options.is_empty());
    assert_eq!(lists().reading_numbers(), Ok(vec![None; 3]));
}

#[test]
fn options_of_one_reading_are_recorded_with_their_run() {
    let offered =
        vec![vec![applied(), minor(), applied()], vec![applied(), minor(), applied()], vec![minor()]];
    let verdicts =
        vec![vec![RIGHT, DOUBTFUL, DOUBTFUL]; 2].into_iter().chain([vec![DOUBTFUL]]).collect::<Vec<_>>();
    let places = [vec![4, 7, 4], vec![4, 7, 4], vec![0]];
    let lists = OfferedLists::with_places(&offered, &verdicts, (&places, None), &[true, true, true]);
    assert_eq!(lists.options, ["0,1,0", ""]);
    assert_eq!(lists.reading_numbers(), Ok(vec![Some(vec![0, 1, 0]), None]));
}
