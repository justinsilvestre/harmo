//! The order of the readings offered at a moment (docs/design/listener-state.md, "The order of the readings
//! offered").
//!
//! The search decides which readings are offered and computes no score; the order is decided after, by
//! comparisons between the readings offered, each a preference that a source states between two hearings of the
//! same notes. A comparison looks at one thing in each reading, such as the notes it hears as chord tones, and
//! prefers the reading that stands better on it. The readings are put in order by the comparisons in turn: the
//! first comparison that tells two readings apart decides which comes first, and readings that no comparison tells
//! apart keep the order in which they were found, which expresses no preference. Ordering removes nothing: the
//! readings offered are the same in any order.
//!
//! Each comparison decides through one function that also says what it found, so that `harmo explain` reports the
//! reason from the same code that decides.

use crate::engine::rule::{Citation, Principle};
use crate::heard::Heard;
use crate::offers::added::figure::BEAT_LEVEL;
use crate::offers::offer::pool::OfferPool;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::theory::key::Mode;
use crate::theory::label::Label;
use serde::Serialize;

/// A comparison between readings offered at one moment: a preference stated by a source.
pub struct Comparison {
    /// The comparison's id, `order.<name>`.
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// The preference in a teacher's words, about the comparison's finding.
    pub principles: &'static [Principle],
    /// What measured the comparison's worth.
    pub provenance: &'static str,
}

/// Notes heard as chord tones rather than as notes outside the chord.
pub const CHORD_TONES: Comparison = Comparison {
    id: "order.chord_tones",
    summary: "Lists first the readings whose chord takes in more of the notes sounding on the moment's beat, up to \
              the report point, as chord tones: a reading that hears fewer of those notes as notes outside its \
              chord comes before one that hears more. A seventh chord whose root sounds on the beat only as a \
              passing or neighbour note, while its seventh does not, is only an apparent one: its root counts as a \
              note outside it. Such a note does not sound at the beat's onset, and each time it is struck it is \
              reached by step from the note before it in its line and followed in its line by a note a step away, \
              as heard by the report point. Notes are counted once for each pitch class, and a note enharmonic with \
              a member counts as that member.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 153–154 (HPR 4: \"there is always a preference for considering events as chord-tones\"; \
                      \"Prefer ornamental dissonances that are (a) closely followed by an event a step or half-step \
                      away in pitch height, and (b) metrically weak\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 451 (an \"apparent seventh chord\": \"complexes of tones that appear to be seventh chords \
                      but that in fact are not, since the dissonance is not caused by a 7th above the root\"; in the \
                      Tristan example \"the dissonance is caused by the passing tone G, not by the F\"); pp. 452–453 \
                      (apparent 4/3 and 4/2 chords made by a passing or neighbouring note over a stationary bass); \
                      p. 57 (a 7th that passes from the octave is the origin of the real seventh chord)",
        },
    ],
    principles: &[
        Principle {
            about: "chord_tones",
            text: "Listeners prefer to hear the notes that sound as belonging to the chord rather than as decorations \
                   outside it, so the reading that takes in more of the notes on the beat is listed first.",
            citation: 0,
            pages: "pp. 153–154",
        },
        Principle {
            about: "apparent",
            text: "A seventh chord is dissonant because of the seventh above its root. Where the note that would be \
                   the root is itself a passing or neighbour note, the dissonance comes from that note, and the chord \
                   is only an apparent seventh chord.",
            citation: 1,
            pages: "pp. 451–453",
        },
    ],
    provenance: "measured by the order figures against main e253fb2d on tune, 975 pieces: an acceptable whole \
                 reading among the first one offered at 58.0% of the music against 38.4%, among the first two at \
                 71.7% against 53.2%, and 1.21 poor readings before the first acceptable one a moment against 2.38; \
                 every order figure better in every set and collection, and the readings offered the same at every \
                 moment",
};

/// Of two keys a fifth apart, the one that a dominant seventh resolving to its tonic triad settled last.
pub const KEY_DOMINANT: Comparison = Comparison {
    id: "order.key_dominant",
    summary: "Of readings that the comparisons before do not tell apart, and whose keys lie a fifth apart in the same \
              mode, lists first the one whose key a dominant seventh resolving to its tonic settled last, up to the \
              report point: slices whose notes all belong to the key's dominant seventh, at least three of them \
              including its root and leading note, with its seventh among them, followed at once by the key's tonic \
              triad in root position. The dominant seventh always holds a note that the other key's scale lacks. The \
              settling lapses where the other key's form of a degree that the two keys spell differently is struck \
              after the tonic arrives. Since it compares only keys a fifth apart, it can put readings in a cycle with \
              the comparisons after it; readings in a cycle share a rank.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 252 (to return from the dominant's key, turning its tonic into a dominant seventh: \"V7 has so \
                      strong a drive toward I that the listener is prepared for the return of the tonic\", and 4̂ \"is \
                      the one scale degree in the tonic key that does not appear in the key of the dominant\", raised \
                      to effect the modulation to V and restored in the return); p. 488 (\"establishing a temporary \
                      key area requires a strong dominant in the new key\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (\"the consistent use of accidentals that distinguish the second key from the first key\" \
                      among the factors that may convince a listener of a modulation)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 178 (\"the dominant seventh, which is usually taken as strongly implicative of the \
                      corresponding tonic key\", is not so judged by a key-profile model); p. 196 (\"harmonic \
                      information is a factor in key-finding\", as in \"the conventional tonal implications\" of a \
                      progression that the pitch classes alone miss)",
        },
    ],
    principles: &[Principle {
        about: "key_dominant",
        text: "A dominant seventh drives so strongly to its tonic that, resolved there, it settles the key, and the \
               seventh is the note that the key a fifth away lacks; so of two keys a fifth apart, the reading in the \
               key last settled this way is listed first, until the other key's form of that note returns.",
        citation: 0,
        pages: "p. 252",
    }],
    provenance: "measured by the expected order figures against main 6308db07 on tune, 975 pieces: the key alone \
                 first at 88.99% of the music against 88.88%, among the first two at 93.41% against 93.37%; an \
                 acceptable whole reading first at 71.43% against 71.42%, but the chord alone among the first one, two \
                 and three 0.01 points lower, and five collections worse; in a blind sample of 20 places where it \
                 changed the reading listed first, the reading it put first judged more apt at 5, less apt at 9",
};

/// The key that best accounts for the music heard so far, bar by bar, with the key changing only where the notes
/// call for it.
pub const KEY_FIT: Comparison = Comparison {
    id: "order.key_fit",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose key gives the \
              likelier analysis of the music heard up to the report point: Temperley's polyphonic key-finding model \
              takes each bar as a segment and the pitch classes present in it, and of the analyses that give each \
              bar a key, those that put the reading's key at the moment's bar are compared by the likeliest among \
              them. A key's profile gives the probability of each scale degree being present in a bar (the \
              Kostka-Payne profiles), and the key stays the same from one bar to the next with probability .998 and \
              moves to each other key with probability .002/23.",
    citations: &[
        Citation {
            source: TEMPERLEY_2007,
            locator: "pp. 83–90 (the key-profiles of table 6.1, p. 86; the probability of a bar's pitch classes \
                      given a key, eq. 6.3, and of staying in a key, p. 87; the analysis built left to right, \"just as a \
                      listener would\", and revised in light of what follows, pp. 88–89; the probability of not \
                      modulating, .998, table 6.2, p. 90)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 188 (\"key has inertia: we prefer to remain in the key we are in, unless there is strong and \
                      persistent evidence to the contrary\"; segments of about one measure)",
        },
    ],
    principles: &[Principle {
        about: "key_fit",
        text: "Listeners hear the key that best accounts for the notes heard bar by bar, and stay in a key unless the \
               notes give strong and persistent reason to leave it, so readings in that key are listed first.",
        citation: 0,
        pages: "pp. 87–89",
    }],
    provenance: "measured by the order figures against order.chord_tones alone on tune, 975 pieces: an acceptable \
                 whole reading first at 68.5% of the music against 58.0%, among the first two at 79.1% against \
                 71.7%, the key alone first at 88.7% against 70.5%, and 0.78 poor readings before the first \
                 acceptable one a moment against 1.21; every order figure better in every set and collection, and \
                 the readings offered the same at every moment",
};

/// A chord whose members all sound rather than one that lacks some of them.
pub const COMPLETE: Comparison = Comparison {
    id: "order.complete",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose chord has fewer of \
              its members missing from the notes sounding in the moment's beat, up to the report point: the \
              members of a chord are usually all present. A member counts as present where a note of its pitch \
              class sounds.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 82 (\"all members of the triad are usually present\"; in three parts \"complete triads are \
                  commonly used; however, the 5th of the triad is often omitted\"); p. 121 (\"inverted triads are \
                  usually complete in three-part writing\")",
    }],
    principles: &[Principle {
        about: "complete",
        text: "A chord is usually heard with all its notes present, so a reading whose chord sounds complete is \
               listed before one that leaves some of its chord's notes unheard.",
        citation: 0,
        pages: "pp. 82, 121",
    }],
    provenance: "measured by the expected order figures against order.chord_tones and order.key_fit on tune, 975 \
                 pieces: an acceptable whole reading first at 69.4% of the music against 66.1%, among the first two \
                 at 79.5% against 78.4%, the chord alone first at 78.5% against 75.4%, and 0.76 poor readings \
                 before the first acceptable one a moment against 0.83; every expected figure better or unchanged in \
                 every set and collection, and the readings offered the same at every moment",
};

/// A root close to the root of the chord heard just before, counted in fifths.
pub const PROGRESSION: Comparison = Comparison {
    id: "order.progression",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose chord's root lies \
              closer on the line of fifths to the root of the chord heard just before it: in each way the music \
              was heard, up to the report point, that holds the reading at the moment, the chord heard before the \
              reading's chord, the closest root counting. For a reading no way holds, such as another answer to a \
              question the notes leave open, the ways that hear its root at the moment count, and for a root no \
              way hears, such as another spelling of a chord heard, every way. A reading with no chord heard \
              before it, at the opening, comes after the others.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 152 (HPR 3, the harmonic variance rule: \"prefer roots that are close to the roots of nearby \
                  segments on the line of fifths\"); p. 157 (the roots of the segments heard before)",
    }],
    principles: &[Principle {
        about: "progression",
        text: "Listeners prefer to hear a chord whose root lies close, counted in fifths, to the root of the chord \
               before it, so the reading whose root moves the fewest fifths is listed first.",
        citation: 0,
        pages: "p. 152",
    }],
    provenance: "measured by the expected order figures against order.chord_tones, order.key_fit and \
                 order.complete on tune, 975 pieces: an acceptable whole reading first at 70.3% of the music against \
                 69.4%, among the first two at 79.8% against 79.5%, the chord alone first at 79.5% against 78.5%, \
                 and 0.74 poor readings before the first acceptable one a moment against 0.76; every expected figure \
                 better or unchanged in every set and collection, and the readings offered the same at every moment",
};

/// The note sounding lowest at the beat's onset as the bass.
pub const BASS: Comparison = Comparison {
    id: "order.bass",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose bass is the note \
              sounding lowest at the onset of the moment's beat: which note is the real bass depends on metric \
              placement, and the note at the beat's onset is the metrically strong one. A bass enharmonic with that \
              note counts as that note. Where no note sounds at the beat's onset, or only one line, in unison or \
              octaves, whose lowest note may be a melody note with no bass under it, it tells no readings apart.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (\"your analysis of the 'real' bass note will depend on the context, taking into \
                      account such factors as metric placement, duration, and register\"); p. 115 (in a bass \
                      arpeggiation, the note at the start of the bar is \"the primary bass note\"; the other notes of \
                      a fast figure \"are not part of the bass line\")",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 47 (Lerdahl and Jackendoff's metrical preference rule: \"prefer a metrically stable bass\")",
        },
    ],
    principles: &[Principle {
        about: "bass",
        text: "Listeners hear the note sounding lowest at the start of the beat, where the beat is strong, as the \
               bass, so the reading whose bass is that note is listed first.",
        citation: 0,
        pages: "pp. 115, 134",
    }],
    provenance: "measured by the expected order figures against order.chord_tones, order.key_fit, order.complete \
                 and order.progression on tune, 975 pieces: an acceptable whole reading first at 70.8% of the music \
                 against 70.3%, among the first two at 79.9% against 79.8%, the chord alone first at 79.9% against \
                 79.5%, and 0.729 poor readings before the first acceptable one a moment against 0.737; every \
                 expected figure better or unchanged in every set and collection, and the readings offered the same \
                 at every moment",
};

/// Every comparison, in the order in which they decide: the first that tells two readings apart decides.
pub const COMPARISONS: &[Comparison] = &[CHORD_TONES, KEY_DOMINANT, KEY_FIT, COMPLETE, PROGRESSION, BASS];

/// What a comparison found in one reading.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Standing {
    /// The comparison's id.
    pub comparison: &'static str,
    /// What it found, the `about` of its principle.
    pub kind: &'static str,
    /// The notes it looked at, one spelling for each pitch class, in the order first heard (`CHORD_TONES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Those of `notes` that the reading hears outside its chord (`CHORD_TONES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<String>,
    /// The root of the reading's seventh chord where it sounds on the beat only as a passing or neighbour note and the
    /// seventh does not: the chord is only an apparent seventh chord, and its root counts as a note outside it
    /// (`CHORD_TONES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apparent: Vec<String>,
    /// The members of the reading's chord that no note of the beat sounds (`COMPLETE`), in the chord's order: root,
    /// third, fifth, seventh. Empty where every member sounds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// The natural logarithm of the probability of the likeliest analysis of the music heard that puts the
    /// reading's key at the moment's bar (`KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<f64>,
    /// The bars heard that the analysis takes in, the moment's bar first counted from 1 (`KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bars: Option<(usize, usize)>,
    /// The root of the chord heard just before the reading's chord that lies closest to its root (`PROGRESSION`);
    /// none where no way the music was heard has a chord before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// How many fifths lie between the reading's root and `before` (`PROGRESSION`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fifths: Option<u32>,
    /// The note sounding lowest at the onset of the moment's beat (`BASS`); none where no note sounds there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowest: Option<String>,
    /// The reading's bass (`BASS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
    /// The keys a fifth away, in the same mode, over which a dominant seventh resolving to the tonic of the reading's
    /// key settled that key last, the settling still in force at the report point (`KEY_DOMINANT`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settles: Vec<Settled>,
    /// The reading's key, as its tonic's pitch class and its mode (`KEY_DOMINANT`).
    #[serde(skip)]
    pub key: Option<(u8, Mode)>,
}

impl Standing {
    /// A comparison's standing with nothing found yet.
    fn of(comparison: &Comparison, kind: &'static str) -> Standing {
        Standing {
            comparison: comparison.id,
            kind,
            notes: vec![],
            outside: vec![],
            apparent: vec![],
            missing: vec![],
            fit: None,
            bars: None,
            before: None,
            fifths: None,
            lowest: None,
            bass: None,
            settles: vec![],
            key: None,
        }
    }
}

/// A key that a dominant seventh resolving to the tonic of a reading's key settled the reading's key over
/// (`KEY_DOMINANT`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Settled {
    /// The other key, a fifth away in the same mode.
    pub over: String,
    /// The notes of the dominant seventh, one spelling for each pitch class, in the order first heard.
    pub dominant: Vec<String>,
    /// When the dominant seventh began and when the tonic triad arrived, in quarter notes.
    pub span: (f64, f64),
    /// The notes of the other key's scale that the reading's key lacks: one of them struck after the tonic arrives
    /// would end the settling.
    pub lapse: Vec<String>,
    /// The other key, as its tonic's pitch class and its mode.
    #[serde(skip)]
    key: (u8, Mode),
}

/// The notes a moment's readings are compared on: those sounding in the moment's beat, from its onset to its end
/// or the report point, one spelling for each pitch class, in the order first heard, and the note sounding lowest at
/// the beat's onset, where more than one pitch class sounds there.
pub struct BeatNotes {
    notes: Vec<Tpc>,
    lowest: Option<Tpc>,
    /// Those of `notes` that sound in the beat only as passing or neighbour notes (`is_ornament`).
    ornaments: Vec<Tpc>,
}

impl BeatNotes {
    pub fn of(heard: &Heard) -> BeatNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
        let end = (now + 1..=heard.last())
            .find(|&i| slices[i].metric_level >= BEAT_LEVEL)
            .unwrap_or(heard.last() + 1);
        let mut notes: Vec<Tpc> = Vec::new();
        for slice in &slices[onset..end] {
            for note in &slice.notes {
                if !notes.iter().any(|&seen| pitch_class(seen) == pitch_class(note.tpc)) {
                    notes.push(note.tpc);
                }
            }
        }
        // A single line, or a line in octaves, has no bass under it: its lowest note may be a melody note.
        let lowest = (!slices[onset].is_single_line()).then(|| slices[onset].bass()).flatten();
        let ornaments =
            notes.iter().copied().filter(|&note| is_ornament(slices, (onset, end), note)).collect();
        BeatNotes { notes, lowest: lowest.map(|note| note.tpc), ornaments }
    }

    /// The notes given, as if they sounded on the moment's beat in this order, the first lowest at its onset with the
    /// others: for tests.
    pub fn of_notes(notes: &[Tpc]) -> BeatNotes {
        let mut distinct: Vec<Tpc> = Vec::new();
        for &note in notes {
            if !distinct.iter().any(|&seen| pitch_class(seen) == pitch_class(note)) {
                distinct.push(note);
            }
        }
        let lowest = if distinct.len() > 1 { notes.first().copied() } else { None };
        BeatNotes { notes: distinct, lowest, ornaments: vec![] }
    }

    /// The notes given, with those of `ornaments` sounding only as passing or neighbour notes: for tests.
    pub fn with_ornaments(notes: &[Tpc], ornaments: &[Tpc]) -> BeatNotes {
        BeatNotes { ornaments: ornaments.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    fn is_ornament(&self, pc: u8) -> bool {
        self.ornaments.iter().any(|&note| pitch_class(note) == pc)
    }
}

/// Whether the pitch class of `note` sounds in the beat `slices[beat.0..beat.1]` only as a passing or neighbour note,
/// the kind of ornament that "the ornamental dissonance rule" prefers (Temperley 2001, p. 154): it does not sound at
/// the beat's onset, so that it is metrically weak, and each time it is struck in the beat it is reached by step from
/// the note before it in its line and followed in its line by a note a step away, among the slices heard.
fn is_ornament(slices: &[crate::score::slicing::Slice], (onset, end): (usize, usize), note: Tpc) -> bool {
    use crate::score::slicing::SliceNote;
    let pc = pitch_class(note);
    if slices[onset].notes.iter().any(|n| pitch_class(n.tpc) == pc) {
        return false;
    }
    let is_step = |a: i32, b: i32| (1..=2).contains(&(a - b).abs());
    let mut struck = false;
    for at in onset..end {
        for n in slices[at].notes.iter().filter(|n| n.attacked && pitch_class(n.tpc) == pc) {
            struck = true;
            let line = |other: &&SliceNote| other.part == n.part && other.voice == n.voice;
            let reached = slices[..at]
                .iter()
                .rev()
                .map(|s| s.notes.iter().filter(line).collect::<Vec<_>>())
                .find(|v| !v.is_empty());
            if !reached.is_some_and(|before| before.iter().any(|b| is_step(b.midi, n.midi))) {
                return false;
            }
            let followed = slices[at + 1..]
                .iter()
                .map(|s| {
                    s.notes.iter().filter(line).filter(|a| a.attacked && a.midi != n.midi).collect::<Vec<_>>()
                })
                .find(|v| !v.is_empty());
            if !followed.is_some_and(|after| after.iter().any(|a| is_step(a.midi, n.midi))) {
                return false;
            }
        }
    }
    struck
}

/// What a moment's readings are compared on: the notes of its beat, the fit of each key to the bars heard, and the
/// chords heard before the moment's chords.
pub struct Moment {
    pub notes: BeatNotes,
    pub dominants: Dominants,
    pub keys: KeyFits,
    pub before: ChordsBefore,
}

impl Moment {
    pub fn of(heard: &Heard) -> Moment {
        Moment {
            notes: BeatNotes::of(heard),
            dominants: Dominants::of(heard),
            keys: KeyFits::of(heard),
            before: ChordsBefore::of(heard),
        }
    }
}

/// A dominant seventh resolving to its tonic triad (`KEY_DOMINANT`).
#[derive(Clone, Debug, PartialEq)]
struct Resolution {
    /// The first slice of the dominant seventh, and the slice where the tonic triad arrives.
    slices: (usize, usize),
    /// The notes of the dominant seventh, one spelling for each pitch class, in the order first heard.
    dominant: Vec<Tpc>,
}

/// The pitch classes of a key's scale as a bit set: the major scale, or in minor the natural minor scale with the
/// raised sixth and seventh degrees (`Key::is_scale_tone`).
fn scale(tonic: u8, mode: Mode) -> u16 {
    let degrees: &[u8] = match mode {
        Mode::Major => &[0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => &[0, 2, 3, 5, 7, 8, 9, 10, 11],
    };
    degrees.iter().fold(0, |set, degree| set | 1 << ((tonic + degree) % 12))
}

/// For each key, the last dominant seventh heard resolving to its tonic triad, up to the report point, and for each
/// pitch class, the last slice heard in which it is struck: what `KEY_DOMINANT` compares.
#[derive(Default)]
pub struct Dominants {
    last: Vec<Option<Resolution>>,
    struck: [Option<usize>; 12],
    starts: Vec<f64>,
}

impl Dominants {
    pub fn of(heard: &Heard) -> Dominants {
        Dominants::of_slices(heard.slices())
    }

    /// What `KEY_DOMINANT` compares once the slices given have been heard.
    pub fn of_slices(slices: &[crate::score::slicing::Slice]) -> Dominants {
        let present: Vec<u16> = slices
            .iter()
            .map(|slice| slice.notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc)))
            .collect();
        let mut struck = [None; 12];
        for (at, slice) in slices.iter().enumerate() {
            for note in slice.notes.iter().filter(|note| note.attacked) {
                struck[usize::from(pitch_class(note.tpc))] = Some(at);
            }
        }
        let last = (0..KEYS)
            .map(|key| {
                let (tonic, mode) = ((key / 2) as u8, if key % 2 == 1 { Mode::Minor } else { Mode::Major });
                Dominants::last_resolution(slices, &present, tonic, mode)
            })
            .collect();
        Dominants { last, struck, starts: slices.iter().map(|slice| slice.start).collect() }
    }

    /// The last dominant seventh of the key heard resolving to its tonic triad: a run of slices whose notes all
    /// belong to the dominant seventh, the first holding at least three of its notes, among them its root and the
    /// leading note, the run holding its seventh, followed at once by a slice whose notes belong to the tonic triad,
    /// holding its root and third, with its root lowest.
    fn last_resolution(
        slices: &[crate::score::slicing::Slice],
        present: &[u16],
        tonic: u8,
        mode: Mode,
    ) -> Option<Resolution> {
        let pc = |interval: u8| 1u16 << ((tonic + interval) % 12);
        let dominant = pc(7) | pc(11) | pc(2) | pc(5);
        let third = pc(if mode == Mode::Minor { 3 } else { 4 });
        let triad = pc(0) | third | pc(7);
        let within = |set: u16, of: u16| set & !of == 0;
        let mut found = None;
        let mut at = 0;
        while at < present.len() {
            let first = present[at];
            if first.count_ones() < 3 || !within(first, dominant) || !within(pc(7) | pc(11), first) {
                at += 1;
                continue;
            }
            let mut end = at;
            let mut heard = 0;
            while end < present.len() && present[end] != 0 && within(present[end], dominant) {
                heard |= present[end];
                end += 1;
            }
            let resolves = end < present.len()
                && within(present[end], triad)
                && within(pc(0) | third, present[end])
                && slices[end].bass().is_some_and(|bass| pitch_class(bass.tpc) == tonic)
                && heard & pc(5) != 0;
            if resolves {
                let mut notes: Vec<Tpc> = Vec::new();
                for note in slices[at..end].iter().flat_map(|slice| &slice.notes) {
                    if !notes.iter().any(|&seen| pitch_class(seen) == pitch_class(note.tpc)) {
                        notes.push(note.tpc);
                    }
                }
                found = Some(Resolution { slices: (at, end), dominant: notes });
            }
            at = end.max(at + 1);
        }
        found
    }

    /// The keys a fifth away from `key` in the same mode over which the last dominant seventh resolving to the tonic of
    /// either settled `key`, where no note of the other key's scale that `key`'s lacks is struck after the tonic
    /// arrives.
    fn settles(&self, key: crate::theory::key::Key) -> Vec<Settled> {
        use crate::theory::key::Key;
        let (tonic, mode) = (pitch_class(key.tonic), key.mode);
        let Some(mine) = self.last.get(key_index(tonic, mode)).and_then(Option::as_ref) else {
            return vec![];
        };
        [1, -1]
            .into_iter()
            .filter_map(|fifths| {
                let other = Key::new(key.tonic + fifths, mode);
                let theirs = self.last[key_index(pitch_class(other.tonic), mode)].as_ref();
                if theirs.is_some_and(|theirs| theirs.slices.1 > mine.slices.1) {
                    return None;
                }
                let lacks = scale(pitch_class(other.tonic), mode) & !scale(tonic, mode);
                let lapsed = (0..12u8)
                    .filter(|pc| lacks & 1 << pc != 0)
                    .any(|pc| self.struck[usize::from(pc)].is_some_and(|at| at > mine.slices.1));
                if lapsed {
                    return None;
                }
                let lapse = (1..=7u8)
                    .flat_map(|number| {
                        let raised = mode == Mode::Minor && matches!(number, 6 | 7);
                        let forms: &[i8] = if raised { &[0, 1] } else { &[0] };
                        forms.iter().map(move |&alteration| crate::theory::key::Degree { number, alteration })
                    })
                    .map(|degree| other.tpc_of(degree))
                    .filter(|&note| lacks & 1 << pitch_class(note) != 0)
                    .map(crate::pitch::tpc_name)
                    .collect();
                Some(Settled {
                    over: other.name(),
                    dominant: mine.dominant.iter().map(|&note| crate::pitch::tpc_name(note)).collect(),
                    span: (self.starts[mine.slices.0], self.starts[mine.slices.1]),
                    lapse,
                    key: (pitch_class(other.tonic), mode),
                })
            })
            .collect()
    }
}

/// The roots of the chords heard just before each reading of the moment: in each way the music was heard up to the
/// report point that the readings are offered from (`OfferPool::for_offers`), the root of the chord before the one it
/// hears at the moment.
#[derive(Default)]
pub struct ChordsBefore {
    /// Each reading heard at the moment, with the roots heard before it, each once.
    readings: Vec<(Label, Vec<Tpc>)>,
    /// Each root heard at the moment, as a pitch class, with the roots heard before it, each once: for a reading that
    /// no way heard holds, such as another answer to a question the notes leave open.
    roots: Vec<(u8, Vec<Tpc>)>,
    /// The roots heard before the moment's chord in any way the music was heard, each once: for a reading whose root
    /// no way heard hears at the moment, such as another spelling of a chord heard.
    any: Vec<Tpc>,
}

impl ChordsBefore {
    pub fn of(heard: &Heard) -> ChordsBefore {
        let Some(pool) = OfferPool::for_order(heard) else { return ChordsBefore::default() };
        let now = heard.now();
        let mut before = ChordsBefore::default();
        for (&hypothesis, reading) in pool.hypotheses.iter().zip(&pool.readings) {
            let Some(label) = reading else { continue };
            let Some(segment) = heard.segment_covering(hypothesis, now) else { continue };
            let Some(first) = segment.slices.0.checked_sub(1) else { continue };
            let Some(previous) = heard.segment_covering(hypothesis, first) else { continue };
            before.add(*label, previous.label.root);
        }
        before
    }

    /// Records that a way the music was heard hears the chord with root `root` just before hearing `label` at the
    /// moment.
    pub fn add(&mut self, label: Label, root: Tpc) {
        fn record<K: PartialEq>(list: &mut Vec<(K, Vec<Tpc>)>, key: K, root: Tpc) {
            match list.iter_mut().find(|(heard, _)| *heard == key) {
                Some((_, roots)) if roots.contains(&root) => {}
                Some((_, roots)) => roots.push(root),
                None => list.push((key, vec![root])),
            }
        }
        record(&mut self.readings, label, root);
        record(&mut self.roots, pitch_class(label.root), root);
        if !self.any.contains(&root) {
            self.any.push(root);
        }
    }

    /// The root heard before the reading that lies closest to its root on the line of fifths, with the number of
    /// fifths between them; of roots equally close, the first heard. The roots heard before the reading count; where
    /// no way heard holds it, those heard before its root; where no way hears its root at the moment, those heard
    /// before the moment's chord in any way.
    fn closest(&self, label: &Label) -> Option<(Tpc, u32)> {
        let held = self.readings.iter().find(|(heard, _)| heard == label).map(|(_, roots)| roots);
        let rooted =
            || self.roots.iter().find(|(heard, _)| *heard == pitch_class(label.root)).map(|(_, roots)| roots);
        let roots = held.or_else(rooted).unwrap_or(&self.any);
        roots.iter().map(|&before| (before, before.abs_diff(label.root))).min_by_key(|&(_, fifths)| fifths)
    }
}

/// The Kostka-Payne key-profiles: for each scale degree above the tonic, in semitones, the probability that it is
/// present in a segment of a major and of a minor key (Temperley 2007, table 6.1, p. 86).
const MAJOR_PROFILE: [f64; 12] =
    [0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057, 0.400];
const MINOR_PROFILE: [f64; 12] =
    [0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133, 0.330];

/// The probability of not modulating from one segment to the next (Temperley 2007, table 6.2, p. 90); a change
/// goes to each of the other 23 keys alike (p. 87).
const STAY: f64 = 0.998;

/// The 24 keys, a key's index being twice its tonic's pitch class, plus one for minor.
const KEYS: usize = 24;

fn key_index(tonic: u8, mode: Mode) -> usize {
    usize::from(tonic) * 2 + usize::from(mode == Mode::Minor)
}

/// For each key and pitch class, the log probabilities that the key's profile generates the pitch class in a
/// segment and that it does not.
static PROFILE_LOGS: std::sync::LazyLock<[[(f64, f64); 12]; KEYS]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|key| {
        let profile = if key % 2 == 1 { &MINOR_PROFILE } else { &MAJOR_PROFILE };
        let tonic = key / 2;
        std::array::from_fn(|pc| {
            let p = profile[(pc + 12 - tonic) % 12];
            (p.ln(), (1.0 - p).ln())
        })
    })
});

/// For each key, the log probability of the likeliest analysis of the music heard, bar by bar, that puts that key
/// at the moment's bar (Temperley 2007, pp. 83–89): each bar is a segment, whose pitch classes present a key
/// generates with the probabilities of its profile (eq. 6.3), and the key stays from one bar to the next with
/// probability `STAY`. The analysis takes in the bars heard up to the report point, the last only so far.
pub struct KeyFits {
    fits: [f64; KEYS],
    bars: (usize, usize),
}

impl KeyFits {
    pub fn of(heard: &Heard) -> KeyFits {
        crate::engine::unscored::touched("key fit");
        let slices = heard.slices();
        let moment = slices[heard.now()].measure;
        let mut bars: Vec<u16> = Vec::new();
        let mut at = 0;
        let mut last_measure = None;
        for slice in slices {
            if last_measure != Some(slice.measure) {
                bars.push(0);
                last_measure = Some(slice.measure);
            }
            if slice.measure == moment {
                at = bars.len() - 1;
            }
            let present = bars.last_mut().expect("a bar");
            for note in &slice.notes {
                *present |= 1 << pitch_class(note.tpc);
            }
        }
        KeyFits::of_bars(&bars, at)
    }

    /// The fits given the pitch classes present in each bar heard, as bit sets, the moment's bar being `at`.
    pub fn of_bars(bars: &[u16], at: usize) -> KeyFits {
        let (stay, change) = (STAY.ln(), ((1.0 - STAY) / (KEYS - 1) as f64).ln());
        let terms = &*PROFILE_LOGS;
        let generated = |present: u16| -> [f64; KEYS] {
            std::array::from_fn(|key| {
                (0..12)
                    .map(|pc| {
                        let (is, is_not) = terms[key][pc];
                        if present & (1 << pc) != 0 { is } else { is_not }
                    })
                    .sum()
            })
        };
        let step = |before: &[f64; KEYS], here: &[f64; KEYS]| -> [f64; KEYS] {
            let best = before.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            std::array::from_fn(|key| here[key] + (before[key] + stay).max(best + change))
        };
        let mut forward = generated(bars[0]);
        for &present in &bars[1..=at] {
            forward = step(&forward, &generated(present));
        }
        let mut backward = [0.0; KEYS];
        for &present in bars[at + 1..].iter().rev() {
            let ahead = generated(present);
            let through: [f64; KEYS] = std::array::from_fn(|key| ahead[key] + backward[key]);
            backward = step(&through, &[0.0; KEYS]);
        }
        KeyFits { fits: std::array::from_fn(|key| forward[key] + backward[key]), bars: (at + 1, bars.len()) }
    }

    fn of_key(&self, label: &Label) -> f64 {
        self.fits[key_index(pitch_class(label.key.tonic), label.key.mode)]
    }
}

/// Finds how likely the analysis of the bars heard that puts the reading's key at the moment's bar is: the finding
/// and the quantity by which `KEY_FIT` decides, from the same code.
pub fn key_fit(keys: &KeyFits, label: &Label) -> Standing {
    Standing { fit: Some(keys.of_key(label)), bars: Some(keys.bars), ..Standing::of(&KEY_FIT, "key_fit") }
}

/// Finds the keys a fifth away over which a dominant seventh resolving to its tonic settled the reading's key last:
/// the finding by which `KEY_DOMINANT` decides, from the same code.
pub fn key_dominant(dominants: &Dominants, label: &Label) -> Standing {
    Standing {
        settles: dominants.settles(label.key),
        key: Some((pitch_class(label.key.tonic), label.key.mode)),
        ..Standing::of(&KEY_DOMINANT, "key_dominant")
    }
}

/// Finds which notes of the beat the reading hears outside its chord: the finding and the quantity by which
/// `CHORD_TONES` decides, from the same code.
pub fn chord_tones(notes: &BeatNotes, label: &Label) -> Standing {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let outside = notes.notes.iter().filter(|&&note| !members.contains(&pitch_class(note)));
    // A seventh chord whose root sounds only as a passing or neighbour note, and whose seventh does not, is only an
    // apparent one: its root counts as a note outside it.
    let apparent = match members[..] {
        [root, _, _, seventh] if notes.is_ornament(root) && !notes.is_ornament(seventh) => {
            notes.notes.iter().find(|&&note| pitch_class(note) == root)
        }
        _ => None,
    };
    Standing {
        notes: notes.notes.iter().map(|&n| crate::pitch::tpc_name(n)).collect(),
        outside: outside.map(|&n| crate::pitch::tpc_name(n)).collect(),
        apparent: apparent.map(|&n| crate::pitch::tpc_name(n)).into_iter().collect(),
        ..Standing::of(&CHORD_TONES, "chord_tones")
    }
}

/// Finds which members of the reading's chord no note of the beat sounds: the finding and the quantity by which
/// `COMPLETE` decides, from the same code.
pub fn complete(notes: &BeatNotes, label: &Label) -> Standing {
    let sounding: Vec<u8> = notes.notes.iter().map(|&n| pitch_class(n)).collect();
    let missing = label.chord().members().filter(|&member| !sounding.contains(&pitch_class(member)));
    Standing { missing: missing.map(crate::pitch::tpc_name).collect(), ..Standing::of(&COMPLETE, "complete") }
}

/// Finds the root of the chord heard just before the reading's chord that lies closest to its root, and how many
/// fifths lie between them: the finding and the quantity by which `PROGRESSION` decides, from the same code.
pub fn progression(before: &ChordsBefore, label: &Label) -> Standing {
    let closest = before.closest(label);
    Standing {
        before: closest.map(|(root, _)| crate::pitch::tpc_name(root)),
        fifths: closest.map(|(_, fifths)| fifths),
        ..Standing::of(&PROGRESSION, "progression")
    }
}

/// Finds the note sounding lowest at the onset of the beat and the reading's bass: the finding and the quantity by
/// which `BASS` decides, from the same code.
pub fn bass(notes: &BeatNotes, label: &Label) -> Standing {
    Standing {
        lowest: notes.lowest.map(crate::pitch::tpc_name),
        bass: Some(crate::pitch::tpc_name(label.bass())),
        ..Standing::of(&BASS, "bass")
    }
}

/// Whether the reading's bass is the note sounding lowest at the beat's onset, where one sounds there.
fn on_the_bass(standing: &Standing) -> bool {
    let pc = |name: &Option<String>| name.as_deref().and_then(crate::pitch::tpc_from_name).map(pitch_class);
    standing.lowest.is_none() || pc(&standing.lowest) == pc(&standing.bass)
}

/// How a reading stands on each comparison, in the order they decide.
pub fn standings(moment: &Moment, label: &Label) -> Vec<Standing> {
    vec![
        chord_tones(&moment.notes, label),
        key_dominant(&moment.dominants, label),
        key_fit(&moment.keys, label),
        complete(&moment.notes, label),
        progression(&moment.before, label),
        bass(&moment.notes, label),
    ]
}

/// Which of two standings on one comparison it prefers: `Less` where the first comes first.
fn prefers(a: &Standing, b: &Standing) -> std::cmp::Ordering {
    match (a.kind, a.fit, b.fit) {
        (_, Some(a), Some(b)) => b.total_cmp(&a),
        ("complete", ..) => a.missing.len().cmp(&b.missing.len()),
        // A reading whose key was settled over the other's comes first; keys not a fifth apart are not compared.
        ("key_dominant", ..) => {
            let over =
                |a: &Standing, b: &Standing| b.key.is_some_and(|key| a.settles.iter().any(|s| s.key == key));
            over(b, a).cmp(&over(a, b))
        }
        ("bass", ..) => on_the_bass(b).cmp(&on_the_bass(a)),
        // A reading with no chord heard before it comes after those with one.
        ("progression", ..) => a.fifths.unwrap_or(u32::MAX).cmp(&b.fifths.unwrap_or(u32::MAX)),
        _ => (a.outside.len() + a.apparent.len()).cmp(&(b.outside.len() + b.apparent.len())),
    }
}

/// Which of two readings the comparisons put first, from their standings: the first comparison that tells them
/// apart decides; `Equal` where none does.
pub fn compare(a: &[Standing], b: &[Standing]) -> std::cmp::Ordering {
    a.iter()
        .zip(b)
        .map(|(a, b)| prefers(a, b))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// The comparison that puts `a` before or after `b`, where one tells them apart.
pub fn deciding<'s>(a: &'s [Standing], b: &[Standing]) -> Option<&'s Standing> {
    a.iter().zip(b).find(|(a, b)| prefers(a, b).is_ne()).map(|(a, _)| a)
}

/// Puts the readings offered at the moment heard in order by their ranks (`ranks`), keeping the order in which they
/// were found within a rank. Every reading given is returned.
pub fn ordered<T>(heard: &Heard, offered: Vec<T>, label: impl Fn(&T) -> Label) -> Vec<T> {
    if offered.len() < 2 {
        return offered;
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let standing: Vec<Vec<Standing>> = offered.iter().map(|item| standings(&moment, &label(item))).collect();
    let mut ranked: Vec<(usize, T)> = ranks(&standing).into_iter().zip(offered).collect();
    ranked.sort_by_key(|&(rank, _)| rank);
    ranked.into_iter().map(|(_, item)| item).collect()
}

/// The rank of each reading already put in order (`ordered`), counted from 0. Within a rank the order is the search's,
/// which expresses no preference.
pub fn tied_groups(heard: &Heard, ordered: &[Label]) -> Vec<usize> {
    if ordered.len() < 2 {
        return vec![0; ordered.len()];
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let standing: Vec<Vec<Standing>> = ordered.iter().map(|label| standings(&moment, label)).collect();
    ranks(&standing)
}

/// The rank of each reading, counted from 0, from the comparisons between each two (`compare`): the first rank holds
/// the readings that no other puts before them, the next those that no other left puts before them, and so on.
/// `KEY_DOMINANT` compares only keys a fifth apart, so the comparisons can put A before B, B before C and C before A.
/// Where every reading left is put after another, the readings in such a cycle share the next rank, where each reading
/// left that leads to them through readings put before one another is one they also lead to.
pub fn ranks(standing: &[Vec<Standing>]) -> Vec<usize> {
    let count = standing.len();
    let before: Vec<Vec<bool>> = (0..count)
        .map(|a| (0..count).map(|b| a != b && compare(&standing[a], &standing[b]).is_lt()).collect())
        .collect();
    let mut rank = vec![0; count];
    let mut left: Vec<usize> = (0..count).collect();
    let mut number = 0;
    while !left.is_empty() {
        let mut first: Vec<usize> =
            left.iter().copied().filter(|&b| !left.iter().any(|&a| before[a][b])).collect();
        if first.is_empty() {
            let reach = reaches(&before, &left);
            first = left
                .iter()
                .enumerate()
                .filter(|&(j, _)| (0..left.len()).all(|i| !reach[i][j] || reach[j][i]))
                .map(|(_, &b)| b)
                .collect();
        }
        for &reading in &first {
            rank[reading] = number;
        }
        left.retain(|reading| !first.contains(reading));
        number += 1;
    }
    rank
}

/// For the readings `left`, whether each is put before each other through a chain of readings among them, by
/// position in `left`.
fn reaches(before: &[Vec<bool>], left: &[usize]) -> Vec<Vec<bool>> {
    let count = left.len();
    let mut reach: Vec<Vec<bool>> =
        left.iter().map(|&a| left.iter().map(|&b| before[a][b]).collect()).collect();
    for via in 0..count {
        for from in 0..count {
            if reach[from][via] {
                for to in 0..count {
                    if reach[via][to] {
                        reach[from][to] = true;
                    }
                }
            }
        }
    }
    reach
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    fn label(root: &str, quality: Quality, bass: &str) -> Label {
        Label::new(Key::new(tpc("G"), Mode::Major), None, Chord::new(tpc(root), quality), tpc(bass))
    }

    /// Bach's chorale 1, m. 1, beat 3: F♯, A and D sound. V6 takes in all three, iii64 hears A outside it, and IV6
    /// hears all three outside it.
    #[test]
    fn readings_that_take_in_more_notes_as_chord_tones_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D"), tpc("D")]);
        let four = label("C", Quality::Major, "E");
        let three = label("B", Quality::Minor, "F#");
        let five = label("D", Quality::Major, "F#");
        let readings = [four, three, five];
        let standing: Vec<Vec<Standing>> = readings.iter().map(|l| vec![chord_tones(&notes, l)]).collect();
        assert_eq!(standing[0][0].outside, ["F#", "A", "D"]);
        assert_eq!(standing[1][0].outside, ["A"]);
        assert!(standing[2][0].outside.is_empty());
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| compare(&standing[a], &standing[b]));
        assert_eq!(order, [2, 1, 0]);
        assert_eq!(deciding(&standing[2], &standing[1]).map(|s| s.comparison), Some(CHORD_TONES.id));
    }

    /// Bars of C major, then G major's dominant seventh, then C major again: C major fits best at the second bar,
    /// heard in the light of the third, though D, F and B alone fit G major too; heard up to the second bar alone,
    /// C major still comes first, since the key stays unless the notes call for a change.
    #[test]
    fn the_key_that_best_accounts_for_the_bars_heard_comes_first() {
        let bar = |names: &[&str]| names.iter().fold(0u16, |set, n| set | 1 << pitch_class(tpc(n)));
        let (c, g7) = (bar(&["C", "E", "G"]), bar(&["G", "B", "D", "F"]));
        let in_key = |tonic: &str, mode: Mode| {
            Label::new(Key::new(tpc(tonic), mode), None, Chord::new(tpc("G"), Quality::Major), tpc("G"))
        };
        let (c_major, g_major, a_minor) =
            (in_key("C", Mode::Major), in_key("G", Mode::Major), in_key("A", Mode::Minor));
        for fits in [KeyFits::of_bars(&[c, g7, c], 1), KeyFits::of_bars(&[c, g7], 1)] {
            let stand = |l: &Label| vec![key_fit(&fits, l)];
            assert_eq!(compare(&stand(&c_major), &stand(&g_major)), std::cmp::Ordering::Less);
            assert_eq!(compare(&stand(&c_major), &stand(&a_minor)), std::cmp::Ordering::Less);
        }
        assert_eq!(KeyFits::of_bars(&[c, g7, c], 1).bars, (2, 3));
    }

    /// The chord tones decide before the key: a reading in the likelier key that hears more notes outside its chord
    /// comes after one in a less likely key that hears fewer.
    #[test]
    fn the_chord_tones_decide_before_the_key() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D")]);
        let fits = KeyFits::of_bars(&[1 << pitch_class(tpc("G")) | 1 << pitch_class(tpc("D"))], 0);
        let moment =
            Moment { notes, dominants: Dominants::default(), keys: fits, before: ChordsBefore::default() };
        let five = label("D", Quality::Major, "F#");
        let four = label("C", Quality::Major, "E");
        let in_d =
            Label::new(Key::new(tpc("D"), Mode::Major), None, Chord::new(tpc("D"), Quality::Major), tpc("D"));
        assert_eq!(compare(&standings(&moment, &five), &standings(&moment, &four)), std::cmp::Ordering::Less);
        let (a, b) = (standings(&moment, &five), standings(&moment, &in_d));
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(KEY_FIT.id));
    }

    /// G, B and D sound: I in G and vi⁷ in G (E, G, B, D) both take in all three as chord tones, in the same key,
    /// but vi⁷ lacks its root, E, so I comes first, decided by the chord that sounds complete.
    #[test]
    fn readings_whose_chord_sounds_complete_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("G"), tpc("B"), tpc("D")]);
        let fits = KeyFits::of_bars(&[notes.notes.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment =
            Moment { notes, dominants: Dominants::default(), keys: fits, before: ChordsBefore::default() };
        let one = label("G", Quality::Major, "G");
        let six_seven = label("E", Quality::MinorSeventh, "G");
        let (a, b) = (standings(&moment, &one), standings(&moment, &six_seven));
        assert!(a[3].missing.is_empty());
        assert_eq!(b[3].missing, ["E"]);
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(COMPLETE.id));
        let four = label("C", Quality::Major, "C");
        assert_eq!(
            compare(&standings(&moment, &six_seven), &standings(&moment, &four)),
            std::cmp::Ordering::Less
        );
    }

    /// A reading of G major heard after a chord on D, one fifth away, comes before a reading of E minor heard after a
    /// chord on F, five fifths away; of the roots heard before a reading, the closest counts; for a reading that no
    /// way heard holds, those heard before its root count, and for a root that no way heard hears at the moment, those
    /// heard before the moment's chord in any way; a reading with no chord heard before it comes after one with a
    /// chord before it.
    #[test]
    fn readings_whose_root_lies_closer_to_the_chord_before_come_first() {
        let one = label("G", Quality::Major, "G");
        let six = label("E", Quality::Minor, "E");
        let mut before = ChordsBefore::default();
        before.add(one, tpc("D"));
        before.add(six, tpc("F"));
        let (a, b) = (progression(&before, &one), progression(&before, &six));
        assert_eq!((a.before.as_deref(), a.fifths), (Some("D"), Some(1)));
        assert_eq!((b.before.as_deref(), b.fifths), (Some("F"), Some(5)));
        assert_eq!(compare(std::slice::from_ref(&a), std::slice::from_ref(&b)), std::cmp::Ordering::Less);
        assert_eq!(
            deciding(std::slice::from_ref(&a), std::slice::from_ref(&b)).map(|s| s.comparison),
            Some(PROGRESSION.id)
        );
        before.add(six, tpc("B"));
        let closer = progression(&before, &six);
        assert_eq!((closer.before.as_deref(), closer.fifths), (Some("B"), Some(1)));
        assert_eq!(
            compare(std::slice::from_ref(&a), std::slice::from_ref(&closer)),
            std::cmp::Ordering::Equal
        );
        let six_seven = label("E", Quality::MinorSeventh, "E");
        let answer = progression(&before, &six_seven);
        assert_eq!((answer.before.as_deref(), answer.fifths), (Some("B"), Some(1)));
        let other = progression(&before, &label("C", Quality::Major, "C"));
        assert_eq!((other.before.as_deref(), other.fifths), (Some("F"), Some(1)));
        let opening = progression(&ChordsBefore::default(), &label("C", Quality::Major, "C"));
        assert_eq!((opening.before.as_deref(), opening.fifths), (None, None));
        assert_eq!(compare(&[a], &[opening]), std::cmp::Ordering::Less);
    }

    /// G sounds lowest at the beat's onset, then B and D: I in G, whose bass is G, comes before I⁶ in G, whose bass is
    /// B, the chord tones, the key, the chord's notes sounding and the chord before alike; where no note sounds at the
    /// onset, or a single line, the bass does not tell them apart.
    #[test]
    fn readings_whose_bass_sounds_lowest_at_the_beats_onset_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("G"), tpc("B"), tpc("D")]);
        let fits = KeyFits::of_bars(&[notes.notes.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment =
            Moment { notes, dominants: Dominants::default(), keys: fits, before: ChordsBefore::default() };
        let one = label("G", Quality::Major, "G");
        let six = label("G", Quality::Major, "B");
        let (a, b) = (standings(&moment, &one), standings(&moment, &six));
        assert_eq!((a[5].lowest.as_deref(), a[5].bass.as_deref()), (Some("G"), Some("G")));
        assert_eq!(b[5].bass.as_deref(), Some("B"));
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(BASS.id));
        let silent = BeatNotes { notes: vec![], lowest: None, ornaments: vec![] };
        assert_eq!(prefers(&bass(&silent, &one), &bass(&silent, &six)), std::cmp::Ordering::Equal);
        let line = BeatNotes::of_notes(&[tpc("B")]);
        assert_eq!(prefers(&bass(&line, &one), &bass(&line, &six)), std::cmp::Ordering::Equal);
    }

    /// Bach's chorale 14, m. 3, beats 3 to 4: G, B, D and B are struck on beat 3; on its second half the tenor moves
    /// B–C and the alto D–E, and on beat 4 they go on to D and F♯. C and E come after the beat's onset and move by
    /// step on both sides, so they are passing notes; D, struck at the onset, is not.
    #[test]
    fn notes_after_the_onset_that_move_by_step_on_both_sides_are_ornaments() {
        use crate::score::slicing::{Slice, SliceNote};
        let note = |name: &str, midi: i32, attacked: bool, voice: u16| SliceNote {
            tpc: tpc(name),
            midi,
            attacked,
            onset_level: 1,
            part: 0,
            voice,
            melody: false,
        };
        let slice = |start: f64, level: u8, notes: Vec<SliceNote>| Slice {
            start,
            duration: 0.5,
            notes,
            measure: 0,
            metric_level: level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        let slices = [
            slice(10.5, 1, vec![note("F#", 42, true, 4), note("A", 57, true, 3), note("E", 64, true, 2)]),
            slice(11.0, 3, vec![note("G", 43, true, 4), note("B", 59, true, 3), note("D", 62, true, 2)]),
            slice(11.5, 1, vec![note("G", 43, false, 4), note("C", 60, true, 3), note("E", 64, true, 2)]),
            slice(12.0, 2, vec![note("F#", 42, true, 4), note("D", 62, true, 3), note("F#", 66, true, 2)]),
        ];
        assert!(is_ornament(&slices, (1, 3), tpc("C")));
        assert!(is_ornament(&slices, (1, 3), tpc("E")));
        assert!(!is_ornament(&slices, (1, 3), tpc("D")));
        assert!(!is_ornament(&slices[..3], (1, 3), tpc("C")), "where the step after it is not yet heard");
    }

    /// The same beat: G, B, D, C and E sound, C and E as passing notes. IV⁷ in G (C, E, G, B) takes in four of the
    /// notes, but its root, C, sounds only as a passing note while its seventh, B, does not: the dissonance comes from
    /// the passing note, so the chord is only an apparent seventh chord and C counts as a note outside it, with D.
    #[test]
    fn a_seventh_chord_whose_root_only_passes_is_apparent() {
        let notes = BeatNotes::with_ornaments(
            &[tpc("G"), tpc("B"), tpc("D"), tpc("C"), tpc("E")],
            &[tpc("C"), tpc("E")],
        );
        let four = chord_tones(&notes, &label("C", Quality::MajorSeventh, "G"));
        assert_eq!(
            (four.outside.as_slice(), four.apparent.as_slice()),
            (&["D".to_string()][..], &["C".to_string()][..])
        );
        let five_four = chord_tones(&notes, &label("C", Quality::Major, "G"));
        assert_eq!(five_four.outside, ["B", "D"]);
        assert!(five_four.apparent.is_empty(), "a triad keeps a passing root as a chord tone");
        assert_eq!(
            compare(
                std::slice::from_ref(&four),
                std::slice::from_ref(&chord_tones(&notes, &label("G", Quality::Major, "G")))
            ),
            std::cmp::Ordering::Equal,
            "IV⁷ and I each hear two notes outside their chord"
        );
    }

    /// A seventh that passes from the octave (8–7) makes a real seventh chord: over G, B and D, F passes, and V⁷ hears
    /// every note as a chord tone. Where the seventh passes as well as the root, the chord is not counted apparent.
    #[test]
    fn a_passing_seventh_is_a_real_seventh() {
        let notes = BeatNotes::with_ornaments(&[tpc("G"), tpc("B"), tpc("D"), tpc("F")], &[tpc("F")]);
        let seven = chord_tones(&notes, &label("G", Quality::DominantSeventh, "G"));
        assert!(seven.outside.is_empty() && seven.apparent.is_empty());
        let both =
            BeatNotes::with_ornaments(&[tpc("B"), tpc("D"), tpc("G"), tpc("F")], &[tpc("G"), tpc("F")]);
        assert!(chord_tones(&both, &label("G", Quality::DominantSeventh, "B")).apparent.is_empty());
    }

    /// A note enharmonic with a member counts as that member, and readings no comparison tells apart keep their order.
    #[test]
    fn enharmonic_notes_are_members_and_ties_keep_their_order() {
        let notes = BeatNotes::of_notes(&[tpc("Gb"), tpc("D"), tpc("A")]);
        let five = label("D", Quality::Major, "D");
        let found = chord_tones(&notes, &five);
        assert!(found.outside.is_empty());
        let same = [vec![found.clone()], vec![found]];
        assert_eq!(compare(&same[0], &same[1]), std::cmp::Ordering::Equal);
        assert!(deciding(&same[0], &same[1]).is_none());
    }

    /// Readings in order fall into groups of consecutive readings that no comparison tells apart.
    #[test]
    fn readings_no_comparison_tells_apart_form_a_group() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D")]);
        let five = label("D", Quality::Major, "F#");
        let three = label("B", Quality::Minor, "F#");
        let standing: Vec<Vec<Standing>> =
            [five, five, three, three, three].iter().map(|l| vec![chord_tones(&notes, l)]).collect();
        assert_eq!(ranks(&standing), [0, 0, 1, 1, 1]);
    }

    /// Slices of whole notes, each with the notes named struck, the first lowest.
    fn struck(chords: &[&[&str]]) -> Vec<crate::score::slicing::Slice> {
        use crate::score::slicing::{Slice, SliceNote};
        chords
            .iter()
            .enumerate()
            .map(|(at, names)| Slice {
                start: 4.0 * at as f64,
                duration: 4.0,
                notes: names
                    .iter()
                    .enumerate()
                    .map(|(line, name)| SliceNote {
                        tpc: tpc(name),
                        midi: 48 + 12 * line as i32 + i32::from(pitch_class(tpc(name))),
                        attacked: true,
                        onset_level: 4,
                        part: 0,
                        voice: line as u16,
                        melody: false,
                    })
                    .collect(),
                measure: at,
                metric_level: 4,
                phrase: 0,
                key_signature: None,
                replaces_ending: None,
            })
            .collect()
    }

    fn in_key(tonic: &str, mode: Mode) -> Label {
        Label::new(Key::new(tpc(tonic), mode), None, Chord::new(tpc("G"), Quality::Major), tpc("G"))
    }

    /// C major's tonic, then D⁷ resolving to G: G major, settled last by its dominant seventh, comes before C major,
    /// over which it was settled, though C major's tonic was heard; once F, which G major's scale lacks, is struck
    /// again, the settling lapses. Keys not a fifth apart, such as G major and A major, are not compared.
    #[test]
    fn a_key_settled_by_its_dominant_seventh_comes_before_the_key_a_fifth_away() {
        let (c, g, a) = (in_key("C", Mode::Major), in_key("G", Mode::Major), in_key("A", Mode::Major));
        let heard = struck(&[&["C", "E", "G"], &["D", "F#", "A", "C"], &["G", "B", "D"]]);
        let dominants = Dominants::of_slices(&heard);
        let (in_g, in_c) = (key_dominant(&dominants, &g), key_dominant(&dominants, &c));
        let over: Vec<&str> = in_g.settles.iter().map(|s| s.over.as_str()).collect();
        assert_eq!(over, ["D", "C"], "over both keys a fifth away");
        let settled = &in_g.settles[1];
        assert_eq!(
            (settled.over.as_str(), settled.dominant.as_slice()),
            ("C", &["D", "F#", "A", "C"].map(String::from)[..])
        );
        assert_eq!((settled.span, settled.lapse.as_slice()), ((4.0, 8.0), &["F".to_string()][..]));
        assert!(in_c.settles.is_empty());
        assert_eq!(prefers(&in_g, &in_c), std::cmp::Ordering::Less);
        assert_eq!(in_g.settles[0].lapse, ["C#"]);
        assert_eq!(prefers(&in_g, &key_dominant(&dominants, &a)), std::cmp::Ordering::Equal);
        let lapsed = struck(&[&["C", "E", "G"], &["D", "F#", "A", "C"], &["G", "B", "D"], &["F", "A", "D"]]);
        let dominants = Dominants::of_slices(&lapsed);
        assert_eq!(
            prefers(&key_dominant(&dominants, &g), &key_dominant(&dominants, &c)),
            std::cmp::Ordering::Equal
        );
    }

    /// A triad of the dominant, without its seventh, or a tonic triad not in root position settles nothing.
    #[test]
    fn a_dominant_without_its_seventh_or_an_inverted_tonic_settles_nothing() {
        let g = in_key("G", Mode::Major);
        for heard in [
            struck(&[&["D", "F#", "A"], &["G", "B", "D"]]),
            struck(&[&["D", "F#", "A", "C"], &["B", "D", "G"]]),
        ] {
            assert!(key_dominant(&Dominants::of_slices(&heard), &g).settles.is_empty());
        }
    }

    /// C major settled over G major puts the reading in C before the one in G; the reading in G fits the bars better
    /// than the one in E, which fits better than the one in C: A before B, B before C, C before A. The three share the
    /// first rank, and a reading in F♯, which fits worst, comes after them.
    #[test]
    fn readings_in_a_cycle_share_a_rank() {
        let settled = |over: (u8, Mode)| Settled {
            over: String::new(),
            dominant: vec![],
            span: (0.0, 0.0),
            lapse: vec![],
            key: over,
        };
        let reading = |key: (u8, Mode), settles: Vec<Settled>, fit: f64| {
            vec![
                Standing { settles, key: Some(key), ..Standing::of(&KEY_DOMINANT, "key_dominant") },
                Standing { fit: Some(fit), ..Standing::of(&KEY_FIT, "key_fit") },
            ]
        };
        let standing = [
            reading((6, Mode::Major), vec![], -9.0),
            reading((0, Mode::Major), vec![settled((7, Mode::Major))], -3.0),
            reading((7, Mode::Major), vec![], -1.0),
            reading((4, Mode::Major), vec![], -2.0),
        ];
        assert_eq!(ranks(&standing), [1, 0, 0, 0]);
    }
}
