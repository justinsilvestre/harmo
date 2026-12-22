//! The order of the readings offered at a moment (docs/design/listener-state.md, "The order of the readings
//! offered").
//!
//! The search decides which readings are offered and computes no score; the order is decided after, by
//! comparisons between the readings offered, each a preference that a source states between two hearings of the
//! same notes. A comparison looks at one thing in each reading, such as the notes it hears as chord tones, and
//! prefers the reading that stands better on it. A reading goes ahead of another only where it stands at least as
//! well on every comparison and better on at least one; where the comparisons disagree, neither goes ahead, unless a
//! source says which consideration wins in that situation (`PRECEDENCES`). The ranks follow (`ranks`): the first holds
//! the readings that nothing goes ahead of, and each later rank those that only readings of the ranks before go ahead
//! of. Within a rank the readings keep the order in which they were found, which expresses no preference. Ordering
//! removes nothing: the readings offered are the same in any order.
//!
//! Each comparison decides through one function that also says what it found, and `sides` says on which comparisons
//! each of two readings stands better, so that `harmo explain` reports the reason from the same code that decides.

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
    summary: "Prefers the readings whose chord takes in more of the notes sounding on the moment's beat, up to the \
              report point, as chord tones: a reading that hears fewer of those notes as notes outside its chord \
              stands better than one that hears more. A seventh chord whose root sounds on the beat only as a passing \
              or neighbour note, while its seventh does not, is only an apparent one: its root counts as a note \
              outside it. Such a note does not sound at the beat's onset, and each time it is struck it is reached by \
              step from the note before it in its line and followed in its line by a note a step away, as heard by the \
              report point. Notes are counted once for each pitch class, and a note enharmonic with a member counts as \
              that member.",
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
                   outside it, so the reading that takes in more of the notes on the beat stands better.",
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

/// The key that best accounts for the music heard so far, bar by bar, with the key changing only where the notes
/// call for it.
pub const KEY_FIT: Comparison = Comparison {
    id: "order.key_fit",
    summary: "Prefers the readings whose key gives the likelier analysis of the music heard up to the report point: \
              Temperley's polyphonic key-finding model takes each bar as a segment and the pitch classes present in \
              it, and of the analyses that give each bar a key, those that put the reading's key at the moment's bar \
              are compared by the likeliest among them. A key's profile gives the probability of each scale degree \
              being present in a bar (the Kostka-Payne profiles), and the key stays the same from one bar to the next \
              with probability .998 and moves to each other key with probability .002/23.",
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
               notes give strong and persistent reason to leave it, so readings in that key stand better.",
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
    summary: "Prefers the readings whose chord has fewer of its members missing from the notes sounding in the \
              moment's beat, up to the report point: the members of a chord are usually all present. A member counts \
              as present where a note of its pitch class sounds.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 82 (\"all members of the triad are usually present\"; in three parts \"complete triads are \
                  commonly used; however, the 5th of the triad is often omitted\"); p. 121 (\"inverted triads are \
                  usually complete in three-part writing\")",
    }],
    principles: &[Principle {
        about: "complete",
        text: "A chord is usually heard with all its notes present, so a reading whose chord sounds complete \
               stands better than one that leaves some of its chord's notes unheard.",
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
    summary: "Prefers the readings whose chord's root lies closer on the line of fifths to the root of the chord \
              heard just before it: in each way the music was heard, up to the report point, that holds the reading at \
              the moment, the chord heard before the reading's chord, the closest root counting. For a reading no way \
              holds, such as another answer to a question the notes leave open, the ways that hear its root at the \
              moment count, and for a root no way hears, such as another spelling of a chord heard, every way. A \
              reading with no chord heard before it, at the opening, stands worse than the others.",
    citations: &[Citation {
        source: TEMPERLEY_2001,
        locator: "p. 152 (HPR 3, the harmonic variance rule: \"prefer roots that are close to the roots of nearby \
                  segments on the line of fifths\"); p. 157 (the roots of the segments heard before)",
    }],
    principles: &[Principle {
        about: "progression",
        text: "Listeners prefer to hear a chord whose root lies close, counted in fifths, to the root of the chord \
               before it, so the reading whose root moves the fewest fifths stands better.",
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
    summary: "Prefers the readings whose bass is the note sounding lowest at the onset of the moment's beat: which \
              note is the real bass depends on metric placement, and the note at the beat's onset is the metrically \
              strong one. A bass enharmonic with that note counts as that note. Where no note sounds at the beat's \
              onset, or only one line, in unison or octaves, whose lowest note may be a melody note with no bass under \
              it, it tells no readings apart.",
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
               bass, so the reading whose bass is that note stands better.",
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

/// Every comparison. The order in which they are listed decides nothing: a reading goes ahead of another only where
/// it stands at least as well on each and better on one (`sides`).
pub const COMPARISONS: &[Comparison] = &[CHORD_TONES, KEY_FIT, COMPLETE, PROGRESSION, BASS];

/// Where a source says which consideration wins: at an authentic cadence, the tonic in the bass over V's notes.
pub const CADENCE_BASS: Comparison = Comparison {
    id: "order.cadence_bass",
    summary: "Where V or V7 of a key was heard just before and the key's tonic sounds lowest at the onset of the \
              moment's beat, while V or V7 in that key takes in more of the beat's notes as chord tones than the key's \
              tonic triad in root position, the tonic triad goes ahead of V or V7, though V also has more of its notes \
              sounding or lies closer to the chord before: in an authentic cadence, the notes of V that sound over the \
              tonic in the bass are suspensions and retardations, and the bass is not an anticipation. It decides only \
              between those two readings, and only where the bass and the key leave them alike or favour the tonic.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 211 (\"In authentic cadences, the notes of the V or V7 chord sometimes recur over the tonic \
                  pitch in the bass ... Here, and in similar situations, it is better to analyze the upper notes as \
                  suspensions and retardations, rather than analyzing the bass note as a pedal point or as an \
                  anticipation.\")",
    }],
    principles: &[Principle {
        about: "cadence_bass",
        text: "At a cadence the bass often reaches the tonic while notes of the dominant chord are still held above \
               it. Those notes are then suspensions that resolve into the tonic chord, so the tonic chord is heard \
               rather than the dominant chord over a bass that arrives early.",
        citation: 0,
        pages: "p. 211",
    }],
    provenance: "stated by the source; not measured",
};

/// Every rule by which a source says which consideration wins in a stated situation (`sides`).
pub const PRECEDENCES: &[Comparison] = &[CADENCE_BASS];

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
    /// The reading's part in an authentic cadence whose tonic sounds lowest under notes of V (`CADENCE_BASS`): `tonic`
    /// for the tonic triad in root position over that bass, after V of its key; `dominant` for V or V7 of the key whose
    /// tonic that bass is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<&'static str>,
    /// The key of the cadence (`CADENCE_BASS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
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
    pub keys: KeyFits,
    pub before: ChordsBefore,
}

impl Moment {
    pub fn of(heard: &Heard) -> Moment {
        Moment { notes: BeatNotes::of(heard), keys: KeyFits::of(heard), before: ChordsBefore::of(heard) }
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
    /// The keys whose V or V7 a way the music was heard hears just before the chord it hears at the moment, each once
    /// (`CADENCE_BASS`).
    dominants: Vec<crate::theory::key::Key>,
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
            before.add_previous(&previous.label);
        }
        before
    }

    /// Records that a way the music was heard hears `previous` just before the chord it hears at the moment.
    pub fn add_previous(&mut self, previous: &Label) {
        if is_dominant(previous) && !self.dominants.contains(&previous.key) {
            self.dominants.push(previous.key);
        }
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
        self.roots_before(label)
            .iter()
            .map(|&before| (before, before.abs_diff(label.root)))
            .min_by_key(|&(_, fifths)| fifths)
    }

    /// The roots heard before the reading: those heard before it where a way heard holds it; else those heard before
    /// its root; else those heard before the moment's chord in any way.
    fn roots_before(&self, label: &Label) -> &[Tpc] {
        let held = self.readings.iter().find(|(heard, _)| heard == label).map(|(_, roots)| roots);
        let rooted =
            || self.roots.iter().find(|(heard, _)| *heard == pitch_class(label.root)).map(|(_, roots)| roots);
        held.or_else(rooted).unwrap_or(&self.any)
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
    Standing {
        comparison: KEY_FIT.id,
        kind: "key_fit",
        notes: vec![],
        outside: vec![],
        apparent: vec![],
        missing: vec![],
        fit: Some(keys.of_key(label)),
        bars: Some(keys.bars),
        before: None,
        fifths: None,
        lowest: None,
        bass: None,
        role: None,
        key: None,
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
        comparison: CHORD_TONES.id,
        kind: "chord_tones",
        notes: notes.notes.iter().map(|&n| crate::pitch::tpc_name(n)).collect(),
        outside: outside.map(|&n| crate::pitch::tpc_name(n)).collect(),
        apparent: apparent.map(|&n| crate::pitch::tpc_name(n)).into_iter().collect(),
        missing: vec![],
        fit: None,
        bars: None,
        before: None,
        fifths: None,
        lowest: None,
        bass: None,
        role: None,
        key: None,
    }
}

/// Finds which members of the reading's chord no note of the beat sounds: the finding and the quantity by which
/// `COMPLETE` decides, from the same code.
pub fn complete(notes: &BeatNotes, label: &Label) -> Standing {
    let sounding: Vec<u8> = notes.notes.iter().map(|&n| pitch_class(n)).collect();
    let missing = label.chord().members().filter(|&member| !sounding.contains(&pitch_class(member)));
    Standing {
        comparison: COMPLETE.id,
        kind: "complete",
        notes: vec![],
        outside: vec![],
        apparent: vec![],
        missing: missing.map(crate::pitch::tpc_name).collect(),
        fit: None,
        bars: None,
        before: None,
        fifths: None,
        lowest: None,
        bass: None,
        role: None,
        key: None,
    }
}

/// Finds the root of the chord heard just before the reading's chord that lies closest to its root, and how many
/// fifths lie between them: the finding and the quantity by which `PROGRESSION` decides, from the same code.
pub fn progression(before: &ChordsBefore, label: &Label) -> Standing {
    let closest = before.closest(label);
    Standing {
        comparison: PROGRESSION.id,
        kind: "progression",
        notes: vec![],
        outside: vec![],
        apparent: vec![],
        missing: vec![],
        fit: None,
        bars: None,
        before: closest.map(|(root, _)| crate::pitch::tpc_name(root)),
        fifths: closest.map(|(_, fifths)| fifths),
        lowest: None,
        bass: None,
        role: None,
        key: None,
    }
}

/// Finds the note sounding lowest at the onset of the beat and the reading's bass: the finding and the quantity by
/// which `BASS` decides, from the same code.
pub fn bass(notes: &BeatNotes, label: &Label) -> Standing {
    Standing {
        comparison: BASS.id,
        kind: "bass",
        notes: vec![],
        outside: vec![],
        apparent: vec![],
        missing: vec![],
        fit: None,
        bars: None,
        before: None,
        fifths: None,
        lowest: notes.lowest.map(crate::pitch::tpc_name),
        bass: Some(crate::pitch::tpc_name(label.bass())),
        role: None,
        key: None,
    }
}

/// Finds the reading's part in an authentic cadence whose tonic sounds lowest at the onset of the beat under notes
/// of V (Kostka, Payne and Almén 2023, p. 211): the tonic triad of its key in root position, its bass that lowest
/// note; or V or V7 of that key; in either case only where a way the music was heard hears V or V7 of that key just
/// before the chord it hears at the moment. The finding by which `CADENCE_BASS` decides, from the same code.
pub fn cadence_bass(moment: &Moment, label: &Label) -> Standing {
    use crate::theory::chord::Quality;
    let lowest = moment.notes.lowest;
    let tonic = label.key.tonic;
    let plain = label.tonicized.is_none() && label.secondary.is_none();
    let triad = match label.key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    let on_tonic = lowest.is_some_and(|low| pitch_class(low) == pitch_class(tonic));
    let after_dominant = moment.before.dominants.contains(&label.key);
    let role = if !plain || !on_tonic || !after_dominant {
        None
    } else if label.root == tonic && label.quality == triad && pitch_class(label.bass()) == pitch_class(tonic)
    {
        Some("tonic")
    } else if is_dominant(label) {
        Some("dominant")
    } else {
        None
    };
    Standing {
        comparison: CADENCE_BASS.id,
        kind: "cadence_bass",
        notes: vec![],
        outside: vec![],
        apparent: vec![],
        missing: vec![],
        fit: None,
        bars: None,
        before: None,
        fifths: None,
        lowest: role.and(lowest).map(crate::pitch::tpc_name),
        bass: None,
        role,
        key: role
            .map(|_| crate::pitch::tpc_name(tonic) + if label.key.mode == Mode::Minor { "m" } else { "" }),
    }
}

/// Whether the reading is V or V7 of its key, with nothing tonicized.
fn is_dominant(label: &Label) -> bool {
    use crate::theory::chord::Quality;
    label.tonicized.is_none()
        && label.secondary.is_none()
        && label.root == label.key.tonic + 1
        && matches!(label.quality, Quality::Major | Quality::DominantSeventh)
}

/// Whether the reading's bass is the note sounding lowest at the beat's onset, where one sounds there.
fn on_the_bass(standing: &Standing) -> bool {
    let pc = |name: &Option<String>| name.as_deref().and_then(crate::pitch::tpc_from_name).map(pitch_class);
    standing.lowest.is_none() || pc(&standing.lowest) == pc(&standing.bass)
}

/// How a reading stands on each comparison, and its part in the situations of `PRECEDENCES`.
pub fn standings(moment: &Moment, label: &Label) -> Vec<Standing> {
    vec![
        chord_tones(&moment.notes, label),
        key_fit(&moment.keys, label),
        complete(&moment.notes, label),
        progression(&moment.before, label),
        bass(&moment.notes, label),
        cadence_bass(moment, label),
    ]
}

/// Which of two standings on one comparison it prefers: `Less` where the first stands better.
fn prefers(a: &Standing, b: &Standing) -> std::cmp::Ordering {
    match (a.kind, a.fit, b.fit) {
        // A rule of precedence is not a comparison: it decides in `sides`.
        ("cadence_bass", ..) => std::cmp::Ordering::Equal,
        (_, Some(a), Some(b)) => b.total_cmp(&a),
        ("complete", ..) => a.missing.len().cmp(&b.missing.len()),
        ("bass", ..) => on_the_bass(b).cmp(&on_the_bass(a)),
        // A reading with no chord heard before it stands worse than those with one.
        ("progression", ..) => a.fifths.unwrap_or(u32::MAX).cmp(&b.fifths.unwrap_or(u32::MAX)),
        _ => (a.outside.len() + a.apparent.len()).cmp(&(b.outside.len() + b.apparent.len())),
    }
}

/// How two readings stand against each other: the comparisons on which each stands better than the other.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sides {
    /// The ids of the comparisons on which the first reading stands better.
    pub better: Vec<&'static str>,
    /// The ids of the comparisons on which the second reading stands better.
    pub worse: Vec<&'static str>,
    /// The rule of `PRECEDENCES` that decides between the two, where one does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<&'static str>,
    /// The comparisons that the rule sets aside, on which the reading it puts behind stands better.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overruled: Vec<&'static str>,
}

impl Sides {
    /// Whether the first reading goes ahead of the second: it stands at least as well on every comparison and better
    /// on at least one.
    pub fn ahead(&self) -> bool {
        !self.better.is_empty() && self.worse.is_empty()
    }

    /// Whether the comparisons disagree: each reading stands better on at least one.
    pub fn disagree(&self) -> bool {
        !self.better.is_empty() && !self.worse.is_empty()
    }
}

/// How two readings stand against each other, from their standings: the finding by which `ranks` decides, from the
/// same code.
pub fn sides(a: &[Standing], b: &[Standing]) -> Sides {
    let mut sides = Sides::default();
    for (a, b) in a.iter().zip(b) {
        match prefers(a, b) {
            std::cmp::Ordering::Less => sides.better.push(a.comparison),
            std::cmp::Ordering::Greater => sides.worse.push(a.comparison),
            std::cmp::Ordering::Equal => {}
        }
    }
    // At an authentic cadence whose tonic sounds lowest under notes of V, the tonic triad goes ahead of V in its key,
    // whatever the chord tones, the members sounding and the chord before say (`CADENCE_BASS`).
    let role = |standing: &[Standing]| {
        standing.iter().find(|s| s.comparison == CADENCE_BASS.id).and_then(|s| s.role.zip(s.key.clone()))
    };
    let set_aside = [CHORD_TONES.id, COMPLETE.id, PROGRESSION.id];
    let (lost, kept) = match (role(a), role(b)) {
        (Some(("tonic", x)), Some(("dominant", y))) if x == y => (&mut sides.worse, &sides.better),
        (Some(("dominant", x)), Some(("tonic", y))) if x == y => (&mut sides.better, &sides.worse),
        _ => return sides,
    };
    // The situation is V's notes sounding over the tonic: V takes in more of them as chord tones.
    let overruled: Vec<&'static str> = lost.iter().copied().filter(|id| set_aside.contains(id)).collect();
    if !overruled.contains(&CHORD_TONES.id) || !kept.contains(&BASS.id) {
        return sides;
    }
    lost.retain(|id| !set_aside.contains(id));
    sides.overruled = overruled;
    sides.rule = Some(CADENCE_BASS.id);
    sides
}

/// Whether reading `a` goes ahead of reading `b`: it stands at least as well on every comparison and better on at
/// least one.
pub fn ahead(a: &[Standing], b: &[Standing]) -> bool {
    sides(a, b).ahead()
}

/// The rank of each reading, from 0. A reading goes ahead of another only where it stands at least as well on every
/// comparison and better on at least one; where the comparisons disagree, or find the two alike, neither goes ahead.
/// The first rank holds the readings that no reading goes ahead of; each later rank, those that only readings of the
/// ranks before it go ahead of. So no reading goes ahead of another of its own rank or of a rank before it, and each
/// reading after the first rank has a reading of the rank just before it that goes ahead of it.
pub fn ranks(standing: &[Vec<Standing>]) -> Vec<usize> {
    let n = standing.len();
    let behind: Vec<Vec<usize>> =
        (0..n).map(|b| (0..n).filter(|&a| a != b && ahead(&standing[a], &standing[b])).collect()).collect();
    let mut rank: Vec<Option<usize>> = vec![None; n];
    let mut placed = 0;
    let mut current = 0;
    while placed < n {
        let front: Vec<usize> = (0..n)
            .filter(|&b| rank[b].is_none())
            .filter(|&b| behind[b].iter().all(|&a| rank[a].is_some()))
            .collect();
        assert!(!front.is_empty(), "going ahead is a strict partial order");
        for &b in &front {
            rank[b] = Some(current);
        }
        placed += front.len();
        current += 1;
    }
    rank.into_iter().map(|r| r.expect("every reading ranked")).collect()
}

/// Puts the readings offered at the moment heard in order of their ranks (`ranks`), keeping the order in which they
/// were found within a rank, which expresses no preference. Every reading given is returned.
pub fn ordered<T>(heard: &Heard, offered: Vec<T>, label: impl Fn(&T) -> Label) -> Vec<T> {
    if offered.len() < 2 {
        return offered;
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let standing: Vec<Vec<Standing>> = offered.iter().map(|item| standings(&moment, &label(item))).collect();
    let mut ranked: Vec<(usize, T)> = ranks(&standing).into_iter().zip(offered).collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, item)| item).collect()
}

/// The rank of each reading given (`ranks`), from 0, readings that no comparison puts ahead of one another sharing
/// one. For readings already put in order (`ordered`), the ranks rise along the list.
pub fn tied_groups(heard: &Heard, ordered: &[Label]) -> Vec<usize> {
    if ordered.len() < 2 {
        return vec![0; ordered.len()];
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard);
    let standing: Vec<Vec<Standing>> = ordered.iter().map(|label| standings(&moment, label)).collect();
    ranks(&standing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    /// `Less` where `a` goes ahead of `b`, `Greater` where `b` goes ahead of `a`, and `Equal` where neither does.
    fn compare(a: &[Standing], b: &[Standing]) -> std::cmp::Ordering {
        match (ahead(a, b), ahead(b, a)) {
            (true, _) => std::cmp::Ordering::Less,
            (_, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }
    }

    /// The one comparison that tells `a` and `b` apart, where only one does.
    fn deciding(a: &[Standing], b: &[Standing]) -> Option<&'static str> {
        let sides = sides(a, b);
        match (&sides.better[..], &sides.worse[..]) {
            ([one], []) | ([], [one]) => Some(*one),
            _ => None,
        }
    }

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
        assert_eq!(deciding(&standing[2], &standing[1]), Some(CHORD_TONES.id));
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

    /// F♯, A and D sound, in bars that fit G major better than D major. V⁶ in G stands better than I in D on the key
    /// and on the bass, and as well on the rest, so it goes ahead; IV⁶ in G stands better than I in D on the key but
    /// worse on the chord tones, so the comparisons disagree and neither goes ahead: the two share a rank.
    #[test]
    fn readings_the_comparisons_disagree_on_share_a_rank() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D")]);
        let fits = KeyFits::of_bars(&[1 << pitch_class(tpc("G")) | 1 << pitch_class(tpc("D"))], 0);
        let moment = Moment { notes, keys: fits, before: ChordsBefore::default() };
        let five = standings(&moment, &label("D", Quality::Major, "F#"));
        let four = standings(&moment, &label("C", Quality::Major, "E"));
        let in_d = standings(
            &moment,
            &Label::new(
                Key::new(tpc("D"), Mode::Major),
                None,
                Chord::new(tpc("D"), Quality::Major),
                tpc("D"),
            ),
        );
        assert_eq!(sides(&five, &in_d), Sides { better: vec![KEY_FIT.id, BASS.id], ..Sides::default() });
        assert!(ahead(&five, &in_d));
        let disagree = sides(&four, &in_d);
        assert!(disagree.disagree());
        assert!(disagree.better.contains(&KEY_FIT.id) && disagree.worse.contains(&CHORD_TONES.id));
        assert_eq!(compare(&four, &in_d), std::cmp::Ordering::Equal);
        assert_eq!(ranks(&[four, in_d, five]), [1, 1, 0]);
    }

    /// An authentic cadence in C: after G⁷, C sounds lowest at the beat's onset while G, B, D and F are held above
    /// it. V⁷ takes in more of the notes as chord tones, sounds complete and keeps the chord before, I stands better
    /// only on the bass; the source's rule for this situation puts I ahead (KPA p. 211). Without V⁷ in C heard
    /// before, the rule does not hold and the two share a rank.
    #[test]
    fn at_an_authentic_cadence_the_tonic_in_the_bass_goes_ahead_of_v() {
        let notes = BeatNotes::of_notes(&[tpc("C"), tpc("G"), tpc("B"), tpc("D"), tpc("F")]);
        let in_c = |root: &str, quality: Quality, bass: &str| {
            Label::new(Key::new(tpc("C"), Mode::Major), None, Chord::new(tpc(root), quality), tpc(bass))
        };
        let (one, seven) = (in_c("C", Quality::Major, "C"), in_c("G", Quality::DominantSeventh, "G"));
        let fits = KeyFits::of_bars(&[bar_of(&["C", "E", "G", "B", "D", "F"])], 0);
        let mut before = ChordsBefore::default();
        before.add(one, tpc("G"));
        before.add(seven, tpc("D"));
        before.add_previous(&seven);
        let moment = Moment { notes, keys: fits, before };
        let (a, b) = (standings(&moment, &one), standings(&moment, &seven));
        let found = sides(&a, &b);
        assert_eq!(found.rule, Some(CADENCE_BASS.id));
        assert_eq!(found.overruled, [CHORD_TONES.id, COMPLETE.id]);
        assert!(ahead(&a, &b) && !ahead(&b, &a));
        assert_eq!(sides(&b, &a).rule, Some(CADENCE_BASS.id));
        let unprepared = Moment {
            notes: BeatNotes::of_notes(&[tpc("C"), tpc("G"), tpc("B"), tpc("D"), tpc("F")]),
            keys: KeyFits::of_bars(&[bar_of(&["C", "E", "G", "B", "D", "F"])], 0),
            before: ChordsBefore::default(),
        };
        let (a, b) = (standings(&unprepared, &one), standings(&unprepared, &seven));
        assert_eq!(sides(&a, &b).rule, None);
        assert_eq!(ranks(&[a, b]), [0, 0]);
    }

    fn bar_of(names: &[&str]) -> u16 {
        names.iter().fold(0u16, |set, n| set | 1 << pitch_class(tpc(n)))
    }

    /// Going ahead is not passed on through a shared rank: A goes ahead of B, and C, which shares a rank with A, is
    /// not put ahead of B for that; each reading is ranked one after the latest rank that holds a reading going ahead
    /// of it.
    #[test]
    fn ranks_follow_from_going_ahead() {
        let on = |outside: usize, missing: usize| {
            let names: Vec<String> = (0..outside).map(|_| "C".to_string()).collect();
            let gaps: Vec<String> = (0..missing).map(|_| "E".to_string()).collect();
            vec![
                Standing {
                    outside: names,
                    ..chord_tones(&BeatNotes::of_notes(&[]), &label("G", Quality::Major, "G"))
                },
                Standing {
                    missing: gaps,
                    ..complete(&BeatNotes::of_notes(&[]), &label("G", Quality::Major, "G"))
                },
            ]
        };
        // A: 0 outside, 1 missing; B: 1 outside, 1 missing (A goes ahead); C: 2 outside, 0 missing (disagrees with
        // both); D: 2 outside, 1 missing (A, B and C go ahead of it).
        let (a, b, c, d) = (on(0, 1), on(1, 1), on(2, 0), on(2, 1));
        assert!(ahead(&a, &b) && !ahead(&a, &c) && !ahead(&c, &a) && !ahead(&c, &b) && !ahead(&b, &c));
        assert!(ahead(&b, &d) && ahead(&c, &d));
        assert_eq!(ranks(&[d, c, b, a]), [2, 0, 1, 0]);
    }

    /// G, B and D sound: I in G and vi⁷ in G (E, G, B, D) both take in all three as chord tones, in the same key,
    /// but vi⁷ lacks its root, E, so I comes first, decided by the chord that sounds complete.
    #[test]
    fn readings_whose_chord_sounds_complete_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("G"), tpc("B"), tpc("D")]);
        let fits = KeyFits::of_bars(&[notes.notes.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment = Moment { notes, keys: fits, before: ChordsBefore::default() };
        let one = label("G", Quality::Major, "G");
        let six_seven = label("E", Quality::MinorSeventh, "G");
        let (a, b) = (standings(&moment, &one), standings(&moment, &six_seven));
        assert!(a[2].missing.is_empty());
        assert_eq!(b[2].missing, ["E"]);
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b), Some(COMPLETE.id));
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
        assert_eq!(deciding(std::slice::from_ref(&a), std::slice::from_ref(&b)), Some(PROGRESSION.id));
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
        let moment = Moment { notes, keys: fits, before: ChordsBefore::default() };
        let one = label("G", Quality::Major, "G");
        let six = label("G", Quality::Major, "B");
        let (a, b) = (standings(&moment, &one), standings(&moment, &six));
        assert_eq!((a[4].lowest.as_deref(), a[4].bass.as_deref()), (Some("G"), Some("G")));
        assert_eq!(b[4].bass.as_deref(), Some("B"));
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b), Some(BASS.id));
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
}
