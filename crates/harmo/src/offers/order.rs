//! The order of the readings offered at a moment (docs/design/listener-state.md, "The order of the readings
//! offered").
//!
//! The search decides which readings are offered and computes no score; the order is decided after, by
//! comparisons between the readings offered, each a preference that a source states between two hearings of the
//! same notes. A comparison looks at one thing in each reading, such as the notes it hears as chord tones, and
//! prefers the reading that stands better on it. What they find against each reading is added up, and the reading with the
//! least against it comes first (`least_cost`). Where two readings come out equal, the first of the other comparisons that
//! tells them apart decides, and readings that none tells
//! apart keep the order in which they were found, which expresses no preference. Ordering removes nothing; `cost` then
//! leaves out the readings that cost too much to believe beside the cheapest, whatever their order.
//!
//! Each comparison decides through one function that also says what it found, so that `harmo explain` reports the
//! reason from the same code that decides.

pub mod against;
pub mod applied_to;
pub mod bare_root;
pub mod by_resolution;
mod chords;
mod closes;
pub mod cost;
pub mod goes_on;
pub mod least_cost;
pub mod led_to;
pub mod look_back;
pub mod over_its_root;
pub mod preparing;
pub mod real_bass;
mod resolution;
pub mod returning;
pub mod roots_held;
pub mod six_fours;
mod spans;

use self::against::Against;
use self::chords::{ChordInKey, HeardChord};
use self::least_cost::{LEAST_COST, WholeCost, by_list, least_cost};
use self::look_back::{ArrivalAhead, LookBack};
use self::over_its_root::OverItsRoot;
use self::returning::Returning;
use self::six_fours::SixFours;
use self::spans::Spans;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::rule::{Citation, Principle};
use crate::heard::Heard;
use crate::offers::beat::{BEAT_LEVEL, Unit, unit};
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::tonic_pedal;
use crate::offers::offered::before_look_back::{goes_on_over_root, leading, returning_around};
use crate::offers::offered::kept_key::{KeptKey, WhyKept, kept_key};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function::vocabulary::reads_as_diatonic;
use crate::rules::key::group_boundary::{LOOK_AHEAD, begins_group};
use crate::rules::key::sign::is_dominant_of;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, KRUMHANSL_1990,
    LERDAHL_2001, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::score::lines::{Adjacent, is_same_line, next_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, QUALITIES, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use serde::Serialize;
use std::sync::Arc;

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
              note outside it. Such a note does not sound at the beat's onset, and each time it is struck it is not \
              held onto a later beat, and is \
              reached by step from the note before it in its line and followed in its line by a note a step away, \
              as heard by the report point. A seventh chord other than a dominant or leading-tone one whose seventh \
              sounds on the beat only so, or each time moves on up by step, or never sounds there together with the \
              root, one line stepping from one to the other, is likewise only apparent: its seventh \
              counts as a note outside the triad, and of readings that hear as many notes outside their chord, one with \
              such a seventh comes later. A minor, major, minor-major or half-diminished seventh chord of which any member \
              does not sound on the beat counts one more note outside it, and comes later in the same way, unless its \
              root or seventh already counts so; not where it is a minor or half-diminished seventh chord in root \
              position that lacks only its fifth, and its seventh sounded just before the beat. A minor, major or \
              half-diminished seventh chord that does not come later so counts one more note outside it where its seventh \
              is heard to go on, but not down by step: in the lines that last sound the seventh on the beat, the next \
              other note heard by the report point is in none of them a semitone or a tone lower. Such a chord does not \
              come later among readings that then hear as many notes outside their chord. A note that stands for a \
              member of the chord does not count as outside it, as a suspension or an appoggiatura does: it sounds as the \
              beat begins; in one of the lines that last sound it on the beat, the next other note heard by the report point is that member, a \
              semitone or a tone away; no note of the beat sounds the member; the member comes over the same bass \
              note, where nothing outside the chord sounds, and on no stronger beat than the one the beat's notes are \
              counted from; the beat sounds the chord's root or two of its members; and it is the only such note, or one of \
              two over the chord's root. \
              Notes are counted once for each pitch class, and a note enharmonic with a \
              member counts as that member. Where the beat holds more than one chord, only the part of it in which the \
              moment falls, half a beat or a third, counts, here and in the comparisons after: where no one chord takes \
              in the beat's notes apart from its passing and neighbour notes, and the notes of the part itself make up \
              a complete chord, other than a six-four; or where one chord could take them in so, but the part and the \
              beat's other part each make up a complete chord, over different bass notes, and three notes or more are \
              struck together as the part begins. Where a chord is broken up over more than the beat, the whole unit \
              above it, the half bar where a bar has an even number of beats and more than two, else the bar, counts in the \
              same way: no more than two notes are struck together in the beat, one chord takes in all the unit's notes, and \
              no complete triad is struck at once in it after the beat; where the beat already holds a triad, the unit must \
              hold no other major or minor one.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 153–154 (HPR 4: \"there is always a preference for considering events as chord-tones\"; \
                      \"Prefer ornamental dissonances that are (a) closely followed by an event a step or half-step \
                      away in pitch height, and (b) metrically weak\"); pp. 150–151 (HPR 2: \"Prefer chord-spans that \
                      start on strong beats of the meter\"; spans of one eighth note \"will generally be avoided, \
                      although they may occasionally arise if there is no good alternative\"); p. 149 (HPR 1: the chord-tone relations \
                      to a root are 1, 5, 3, ♭3, ♭7, ♭5 and ♭9, not the major seventh); p. 161 (\"when three or \
                      more ornamental tones are combined, there is a strong tendency to hear them as a harmony\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 7 (tones given \"one after the other\" make a \"broken chord or arpeggio\", since \"our ear and memory \
                      can group the tones into a unit\"); p. 127 (\"the ear tends to hear the repeated chord as an extension of \
                      the preceding one\"); p. 100 (\"Root-position seventh chords frequently omit the chordal 5th and double the root. \
                      Inversions of seventh chords are usually complete, with exceptions occurring even less often than \
                      with inversions of triads\"); p. 451 (an \"apparent seventh chord\": \"complexes of tones that appear to be seventh chords \
                      but that in fact are not, since the dissonance is not caused by a 7th above the root\"; in the \
                      Tristan example \"the dissonance is caused by the passing tone G, not by the F\"); pp. 452–453 \
                      (apparent 4/3 and 4/2 chords made by a passing or neighbouring note over a stationary bass); \
                      pp. 451–452 (triads with an added 6th, most often IV: \"the (ii⁶₅) is really a IV with added \
                      6th\", and \"the addition of a 4th turns a 6/3 chord\" into an apparent 4/3); \
                      pp. 334–336 (over 1 or 5 in the bass, a 6th that \"decorates the 5th\", as in Chopin's op. 62 \
                      no. 2, makes an apparent vi⁶ or iii⁶: \"the chords function as tonics, not submediants\"); p. 184 \
                      (the cadential six-four \"resolves over a stationary bass\", from the strong part of a beat to a \
                      weaker one where it resolves within the beat); p. 342 (accented six-fours \"resolve (over a \
                      stationary bass) from a stronger to a weaker beat\" and \"delay the arrival of an expected melodic \
                      or harmonic event\"); \
                      p. 57 (a 7th that passes from the octave is the origin of the real seventh chord); p. 209 (the \
                      7th of ii⁷ and IV⁷ is mostly prepared as a common tone and accented; where it is not, it \
                      \"generally functions as a passing tone (8–7) within an extended ii or IV\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 247 (\"The chord 7th could be analyzed as an NCT, as is frequently the case with seventh chords \
                      of all types\", a decision influenced by \"its suspension into the next chord\"); p. 219 (\"the 7th of the chord almost always resolves down by step\"); p. 231 (the \
                      7th of V⁴₃ moving up, an exception of the dominant); p. 197 (a sixth suspended into a fifth is \
                      not a chord of its own: it \"would not be correct to analyze Example 12-16 as viiø⁶₅–vi⁶–I\"); \
                      pp. 195–197 (a suspension \"holds on to, or suspends, a chord tone after other parts have moved on \
                      to the next chord\"; but for the 9–8, \"the note of resolution should not be present anywhere in the \
                      texture when a suspension occurs\"; \"consonant suspensions do occur\"); p. 198 (the retardation, \"a \
                      suspension with an upward resolution\"); p. 205 (appoggiaturas are accented and left by step); \
                      p. 210 (a pedal point \"becomes an NCT as the harmonies around it change\"); pp. 419–420 (\"the 6th above \
                      the root is substituted for the 5th\" in a dominant in root position); \
                      p. 237 (\"Incomplete chords must contain at least the root and the 7th\"); p. 133 (\"the instability of the \
                      six-four\", \"not used as a substitute for the more stable root-position or first-inversion \
                      sonorities\"); p. 137 (the passing six-four \"usually falls on a weak beat\", and has a \"weak \
                      harmonic function\")",
        },
    ],
    principles: &[
        Principle {
            about: "chord_tones",
            text: "Listeners prefer to hear the notes that sound as belonging to the chord rather than as decorations \
                   outside it, so each note that a reading leaves outside its chord speaks against it.",
            citation: 0,
            pages: "pp. 153–154",
        },
        Principle {
            about: "part_of_beat",
            text: "Listeners prefer to hear a chord last from one strong beat to the next, but where no single chord can \
                   account for the notes of a beat, and three or more of them sound together as a chord of their own, \
                   they hear the chord change within the beat.",
            citation: 0,
            pages: "pp. 150–151, 161",
        },
        Principle {
            about: "apparent",
            text: "A seventh chord is dissonant because of the seventh above its root. Where the note that would be \
                   the root is itself a passing or neighbour note, the dissonance comes from that note, and the chord \
                   is only an apparent seventh chord.",
            citation: 1,
            pages: "pp. 451–453",
        },
        Principle {
            about: "apart",
            text: "A seventh chord is heard by the seventh that sounds against its root. Where one line steps from the \
                   root to the seventh, or back, and the two never sound together, one of them decorates the other, and \
                   the chord is the triad around them.",
            citation: 1,
            pages: "p. 451",
        },
        Principle {
            about: "decorating",
            text: "The seventh of a chord that is not a dominant is usually held over from the chord before, sounds on \
                   the beat and moves down by step. One that only passes by, or moves up, is better heard as a note \
                   that decorates the triad.",
            citation: 2,
            pages: "pp. 219, 247",
        },
        Principle {
            about: "unresolved",
            text: "The seventh of a chord almost always moves down by step. Where it is heard to go on in another way, the \
                   same notes may be a triad with a note added to it, so taking in all of them as a seventh chord counts \
                   for no more than hearing the triad and one note outside it.",
            citation: 2,
            pages: "p. 219",
        },
        Principle {
            about: "stands_for",
            text: "A suspension or an appoggiatura sounds in place of a note of the chord and then moves on to it by step, \
                   while the bass stays. The chord is the one heard when that note arrives, so the note that delays it \
                   does not count against that chord.",
            citation: 2,
            pages: "pp. 195–198",
        },
        Principle {
            about: "substituted_sixth",
            text: "In a dominant chord in root position, the sixth above the root may decorate the fifth or take its place. The \
                   notes are then those of the mediant triad in first inversion, but the chord works as a dominant.",
            citation: 2,
            pages: "pp. 419–423",
        },
        Principle {
            about: "pedal",
            text: "A tonic that stays in the bass while the chords above it change is a pedal point. It is a nonchord tone of \
                   the dominant and leading-tone chords above it, but it need not move on by step, and it is not \
                   their bass.",
            citation: 2,
            pages: "p. 210",
        },
        Principle {
            about: "incomplete",
            text: "Seventh chords other than dominants are usually heard complete, above all in inversion; in root position \
                   the fifth is often left out. So a note of such a chord that does not sound \
                   speaks against hearing it.",
            citation: 1,
            pages: "p. 100",
        },
    ],
    provenance: "measured by the order figures against main e253fb2d on tune, 975 pieces: an acceptable whole \
                 reading among the first one offered at 58.0% of the music against 38.4%, among the first two at \
                 71.7% against 53.2%, and 1.21 doubtful readings before the first acceptable one a moment against 2.38; \
                 every order figure better in every set and collection, and the readings offered the same at every \
                 moment; the seventh that only decorates, measured against main \
                 53c14dd2: an acceptable whole reading first at 72.8% against 72.0%, the key alone 89.1% against \
                 88.9%, the chord alone 81.4% against 81.1%, the key among the first three 95.59% against \
                 95.62%; the part of a beat that holds two chords, measured against main 39a77f0a: an \
                 acceptable whole reading first at 73.9% against 73.3%, the chord alone 82.0% against 81.4%, \
                 every expected figure better or unchanged in every set and collection but the key alone \
                 first in Beethoven's quartets and the OpenScore songs, 0.04 and 0.08 points lower; \
                 the root and seventh that never sound together, measured against main 93d39b5d: an acceptable whole \
                 reading first at 74.0% against 73.9%, among the first two at 81.9% against 81.7%, every expected \
                 figure better or unchanged in every set and collection but the key alone first in the early \
                 chorales, 0.02 points lower; the seventh chord that lacks a member, against main \
                 206a3535: an acceptable whole reading first at 75.92% against 75.39%, among the first two at 82.98% \
                 against 82.23%, the key alone among the first two at 94.39% against 93.97%, every expected figure \
                 better or unchanged in every set and collection; the seventh that goes on another way than down by \
                 step, against main 4ad8b36c: an acceptable whole reading first at 76.74% against 76.59%, the \
                 chord alone first at 84.09% against 83.99%, every expected figure better or unchanged in every set and \
                 collection; the note that stands for the member it moves on to, here and in order.complete, against main \
                 50b50b77: an acceptable whole reading first at 76.91% against 76.74%, among the first two at 83.77% \
                 against 83.47%, the chord alone first at 84.25% against 84.09%, every expected figure better or \
                 unchanged in every set and collection; in a blind sample of 30 places, two judges each, the reading \
                 put first was more apt than the one displaced at 9, less apt at 3 and alike at 17; the half bar or bar over \
                 which a chord is broken up, against main c69dc1be: an acceptable whole reading first at 78.32% against \
                 78.13%, among the first two at 85.01% against 84.92%, the chord alone first at 85.45% against 85.28%, every \
                 expected figure better or unchanged in every set and collection; in a blind sample of 30 places, two \
                 judges each, the reading put first was more apt than the one displaced at 18, less apt at 9 and alike at 3; \
                 the part of a beat struck as a chord of its own, against that: an acceptable whole reading first at 78.44% \
                 against 78.32%, the chord alone first at 85.58% against 85.45%, no expected figure worse in any set or \
                 collection; in a blind sample of 30 places, two judges each, the reading put first was more apt than the one \
                 displaced at 19, less apt at 6 and alike at 5",
};

/// The key that best accounts for the notes and chords heard so far, half bar by half bar, with the key changing only where the
/// notes call for it.
pub const KEY_FIT: Comparison = Comparison {
    id: "order.key_fit",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose key gives the \
              likelier analysis of the music heard up to the report point: Temperley's polyphonic key-finding model \
              divides the music into segments, each the metrical unit above the beat (the half bar where a bar has \
              an even number of beats and more than two, else the bar), takes the pitch classes present in each, and \
              of the analyses that give each segment a key, those that put the reading's key at the moment's \
              segment are compared by the likeliest among them. A key's profile gives the probability of each scale \
              degree being present in a segment (the Kostka-Payne profiles). The chords count too, on each beat where one comes in: the \
              triad or seventh chord that sounds complete there, once any notes that lean on others have moved on by step \
              within the beat over the same bass; a chord that goes on, or is struck again, says nothing new. A chord speaks \
              for a key by its pull to the tonic, a third as much for each step it lies further from it: the tonic triad, \
              where the pull comes to rest; one step, a chord of the key in which the leading tone is unsettled, as a \
              third, a seventh or part of a tritone (V, V⁷, vii°); two, a chord of the key without the leading tone (ii, IV, \
              vi); three, one where it is settled, the fifth of the chord (iii). The dominant or leading-tone chord of a \
              major or minor triad of the key lies a step beyond that triad, and any other chord a step beyond the \
              farthest of these. The tonic triad of a minor key with its third raised is the tonic too, and that third counts as \
              the third degree, where the key's dominant or leading-tone chord goes to the triad in root position and the last \
              third heard above the tonic before was the minor one. Once the music goes on to a chord on another root, it \
              stays so only where it ended a phrase: a new phrase has begun since, or it was reached by an authentic cadence \
              and the minor third or sixth has sounded since, before the major third sounds again. The seventh of a \
              diminished seventh chord applied to another triad doesn't count. The key stays the same from one \
              segment to the next with probability .998 and moves to each other key with probability .002/23. A key \
              in which the music has closed comes just before the key closely related to it that would come first by \
              that model, where the close is the last heard in either key up to the moment, holds a note foreign to \
              the other key, and has been followed only by notes of its own key, the scale or, in minor, the harmonic \
              scale. A close is a dominant, three or more notes of V⁷ with its root and the leading tone, that \
              moves to its tonic triad, both in root position, the tonic arriving at the start of a half bar or bar. \
              In the same way a key into which \
              the music is resolving comes just before the first of the keys closely related to it that would come before it: of \
              the two, its dominant is the next heard to reach its tonic, up to the end of the moment's phrase as far as heard, \
              and the last note that belongs to only one of them, passing and neighbour notes aside, belongs to it, both at \
              the moment and at the end of what is heard. Two keys are closely related where their key signatures differ by no more than one sharp or flat. \
              The key of a cadence to which the moment leads comes before every other, and nothing speaks against it. A cadence \
              is heard, up to the report point, where the tonic triad of a key, in root position, arrives at the start of a half \
              bar or bar and has as little against it as the reading ranked first there, and just before it, in the same phrase, V or V⁷ of \
              the key in root position is offered, its chord as well heard as that of the reading ranked first, the root of each \
              sounding there or held as the bass. The key \
              can then be heard before the cadence too, as far back in the phrase as the likeliest analysis that has it at the \
              cadence stays in it, from the first chord on that belongs to it and not to the key which that analysis has before; where \
              the analysis has the key from the start of the phrase, from there. \
              The key of a half cadence comes first in the same way. One is heard where the music comes to rest on the dominant triad \
              of a key in root position: a new group begins right after it, its root and the leading tone sound, no note but a passing \
              or neighbour note lies outside it, and its chord is as well heard as that of the reading ranked first. \
              So does the key of a dominant or leading-tone chord that goes to its tonic on a beat, in the same phrase, each in any \
              position but a six-four on the tonic or a tonic over the held fifth of the key, and each as well heard. It is then heard \
              up to the beat of the next note struck that belongs to only one of the two keys, the key and the one in which the moment \
              is heard first, or to the first note the key lacks; that next note must belong to the key. In both cases the last note up to \
              there that belongs to only one of the two keys must belong to the key, and the music must not go straight back: of the \
              two, the key heard first must not be the next whose dominant goes to its tonic in the phrase, with a note that only it has, \
              unless a cadence in another key comes before that. The key begins with the chord before the first that belongs to it alone, \
              if it has that chord too, as a chord of its scale or otherwise, or else with that first one; it reaches back past no note that only the key heard first \
              has, and only as far as the same analysis stays in the key after going into it within the phrase, but always over the \
              dominant itself. Where the key heard first is that of its dominant, and the tonic of that key has just been reached in root \
              position from its own dominant, that tonic stays one, and the key begins after it. \
              Where the key heard first has the same tonic in the other mode, the tonic's mode decides for the \
              dominant and the tonic, if the last note before the tonic to tell the two modes apart is of that mode too; but a major \
              tonic belongs to the minor key, its third raised, where it ends the group or \
              where the next note to tell the two apart is the minor key's. \
              A chord that leads to a \
              dominant or leading-tone chord and its tonic, both ranked first in their key, can be heard in that key in the same way \
              where the key has it too, though the music doesn't go on in the key, unless it is the tonic of the key in which it is \
              heard first. It is the one chord before the first that is ranked first in that key, or any chord between two such places in the phrase. Besides the chords of its scale, a key has the Neapolitan, the augmented sixth chords and those borrowed \
              from its parallel minor. For these, and for every chord that leads to a dominant so, three limits hold: the two keys \
              must not be a major key and its parallel minor; the chord must not be applied to the dominant; and it must not be a \
              six-four. The chords are those of the readings \
              ranked first, and all this is judged as the readings were ranked before going back from any arrival. \
              The key in which a moment was first heard, two bars after it, comes before all these, whatever is heard later, where \
              it had shown itself in the stay around the moment, the music that was first heard in it without a break: its V or V⁷ \
              goes to its tonic triad, both in root position, at the moment or after it. Whether the music \
              moves to that key or only touches on it stays open: readings in both keys go on being offered.",
    citations: &[
        Citation {
            source: TEMPERLEY_2007,
            locator: "pp. 83–90 (a segment as \"the shortest metrical unit that was greater than 1 second\", p. 84; \
                      the key-profiles of table 6.1, p. 86; the probability of a segment's pitch classes given a key, \
                      eq. 6.3, and of staying in a key, p. 87; the analysis built left to right, \"just as a listener \
                      would\", and revised in light of what follows, pp. 88–89, \"changing one's initial interpretation of a segment based on \
                      subsequent events\", p. 89; the probability of not modulating, \
                      .998, table 6.2, p. 90)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 188 (\"key has inertia: we prefer to remain in the key we are in, unless there is strong and \
                      persistent evidence to the contrary\"; segments of one to two seconds)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 98 (\"The ultimate harmonic goal of any tonal piece is the tonic triad\"); p. 101 (iii, \"far removed \
                      from the tonic triad\"); p. 145 (the authentic cadence, \"a tonic triad preceded by some form of V or vii°\", most final \
                      \"with both the V and I in root position\"); p. 256 (a chord that is tonicized gets \"special emphasis\", but \"a change of tonic has not taken place\"); p. 304 (a new \
                      key begins at \"the first chord that seems to be functioning more naturally in the second key than in the first one\"); \
                      p. 63 (VII in minor, \"sounding like the V in the key of the relative major\", and the minor v, which \"does not have a \
                      dominant function\"); p. 299 (what convinces the listener of a new key, \
                      among it \"the consistent use of accidentals that distinguish the second key from the first \
                      key\"); p. 300 (closely related keys; a move to the parallel key is \"change of mode, or mode mixture\" and no \
                      modulation); p. 304 (\"Back up one chord\"); pp. 133–138 (the six-four, \"a much less stable sonority\", and its uses); pp. 357–364, 382 (borrowed \
                      chords, the Neapolitan and augmented sixth chords); pp. 256–257 (\"only major and minor triads can be \
                      tonicized by secondary dominants\"); p. 273 (\"any chord that can be tonicized by a V(7) can also \
                      be tonicized by a vii°(7)\"); p. 359 (\"either viiø7/ or vii°7/ may be used to tonicize a major triad\"); pp. 357, 381 (the raised third in the tonic triad of a minor key, \"the Picardy third\", \
                      \"the only case in which a chord is 'borrowed' from the major mode for use in minor\")",
        },
        Citation {
            source: KRUMHANSL_1990,
            locator: "p. 56 (overtones taken to weaken as 1, 1/2, 1/3, after Hutchinson and Knopoff: the root of the \
                      dominant is the third overtone of the tonic; that each further step weighs as much is our inference)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 27 (composers tend \"to end pieces on unisons or octaves\"; where \"we hear the bare 5th F-C, we understand \
                      F as the root\"); pp. 99–100 (a triad without its 3rd lacks \"major or minor quality\"); \
                      p. 31 (the tritone's resolution to 1 and 3 \"creates a strong drive toward the tonic triad\"); p. 270 \
                      (in iii the leading tone lies a fifth above the bass, \"an exceptionally stable interval. This \
                      stability helps to diminish the intense upward drive of 7\"); p. 127 (\"the ear tends to hear the \
                      repeated chord as an extension of the preceding one\"); p. 248 (\"the continuation makes us reinterpret in retrospect\"); p. 249 (the chord to reinterpret is likely \"the chord just before the first dominant in the new key\"); p. 584 (a major key and its parallel minor \"share the same dominant\"); p. 488 (iv–V6–i in G minor in Bach's chorale 201, m. 2, though the music goes on in E-flat major); p. 251 (\"Most modulations and many of the more extensive \
                      tonicizations confirm the new tonic by means of an authentic cadence\"); p. 252 (the return from the key of the \
                      dominant, by restoring the fourth degree); pp. 184, 376 (accented notes that move on by step)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 399 (a minor key's tonic triad with its third raised \"at the end of a phrase\"; in the middle of one, it \
                      \"usually forms part of an applied chord to IV\")",
        },
        Citation {
            source: LERDAHL_2001,
            locator: "p. 202 (keys are \"provisionally settled upon at phrase boundaries\", and revising one there later \"is \
                      jolting, for it means changing what was already fixed\"; that two bars settle it, and that a dominant going to its \
                      tonic does, is our inference)",
        },
    ],
    principles: &[
        Principle {
            about: "key_fit",
            text: "Listeners hear the key that best accounts for the notes and chords heard half bar by half bar, and \
                   stay in a key unless these give strong and persistent reason to leave it, so the less well a \
                   key fits, the more speaks against the readings in it.",
            citation: 0,
            pages: "pp. 84–89",
        },
        Principle {
            about: "chords",
            text: "The leading tone pulls to the tonic where it is unsettled in its chord, as the third of the dominant or \
                   part of a tritone, and comes to rest in the tonic triad. As the fifth of its chord it is settled and hardly \
                   pulls. So a chord speaks most for the key in which it is the tonic, then for one in which it pulls to the \
                   tonic.",
            citation: 4,
            pages: "pp. 31, 270",
        },
        Principle {
            about: "closed",
            text: "When a dominant moves to its tonic, both in root position, and the music goes on with the notes of \
                   that key, listeners hear that key, even where the notes heard over a longer stretch would fit a \
                   closely related key better.",
            citation: 2,
            pages: "pp. 145, 299–300",
        },
        Principle {
            about: "bare_close",
            text: "A bare octave or fifth can stand for the tonic at the end of a phrase: it is the most stable of sounds, and \
                   listeners take the lower note of a fifth for the root. Only its third would say whether it is major or \
                   minor, so its mode has to be heard from what came before.",
            citation: 4,
            pages: "pp. 27, 99–100",
        },
        Principle {
            about: "cadence",
            text: "Most modulations, and many of the longer tonicizations, confirm their tonic with an authentic cadence. Once it is \
                   heard, listeners can understand the chords that led to it in its key too, whichever of the two they take it for.",
            citation: 4,
            pages: "pp. 248, 251",
        },
        Principle {
            about: "dominant",
            text: "Listeners needn't wait for a cadence to hear a new key: its dominant announces it, and the chord before that \
                   dominant can then be understood in the new key too. Where the notes of the old key return at once, the dominant was \
                   only borrowed.",
            citation: 4,
            pages: "pp. 248–249, 252",
        },
        Principle {
            about: "leading",
            text: "Where a dominant and its tonic are heard in a key, listeners can understand a chord that leads there in that key \
                   too, if it belongs to that key as well as to the one before.",
            citation: 4,
            pages: "pp. 248–249",
        },
        Principle {
            about: "mode",
            text: "A major key and the minor key on the same tonic share their dominant, so only the tonic that follows tells \
                   listeners to which of the two it belongs.",
            citation: 4,
            pages: "p. 584",
        },
        Principle {
            about: "resolving",
            text: "What tells two related keys apart is the note that belongs to only one of them, and which of their dominants \
                   goes to its tonic. Where both point to the same key, listeners hear the music resolving into it.",
            citation: 2,
            pages: "pp. 145, 299",
        },
        Principle {
            about: "kept",
            text: "Listeners settle on a key as the music goes, and changing one already settled is jolting. So a key that has \
                   shown itself keeps its chords, though later music would fit another key better.",
            citation: 6,
            pages: "p. 202",
        },
    ],
    provenance: "measured by the order figures against order.chord_tones alone on tune, 975 pieces: an acceptable \
                 whole reading first at 68.5% of the music against 58.0%, the key alone first at 88.7% against \
                 70.5%; the half bar as the segment, by the expected order figures against the bar, main ca876c1d: \
                 an acceptable whole reading first at 73.3% of the music against 72.8%, the key alone first at \
                 89.9% against 89.1% and among the first three at 95.8% against 95.6%, and 0.168 doubtful keys before \
                 the first acceptable one a moment against 0.188; every expected figure better or unchanged in \
                 every set and collection but one, the chord alone first in the Mozart and Beethoven \
                 variations, 0.03 points lower; the key the music last closed in, against main 4892116d: an \
                 acceptable whole reading first at 74.13% against 73.99%, the key alone first at 90.21% against \
                 89.91%, every expected figure better or unchanged in every set and collection; the chords heard, \
                 against main 1e54f96e: an acceptable whole reading first at 76.59% against 75.92%, the key \
                 alone first at 91.36% against 90.26%, every expected figure better or unchanged in every set and \
                 collection; the readings offered the same at every moment; \
                 the chords by their pull to the tonic in place of a count of how common they are, and the key the music \
                 is resolving into, against main 679a59c6: an acceptable whole reading first at 77.13% against 77.09%, \
                 the key alone first at 91.58% against 91.46%; three collections lose a little on other figures; in a \
                 blind sample of 30 places, two judges each, the reading put first was more apt than the one displaced \
                 at 9, less apt at 9 and alike at 9; the raised third of a minor key's tonic, against main 563d4b7d: an \
                 acceptable whole reading first at 79.61% against 79.21% and among the first two at 87.14% against \
                 86.91%, the key alone first at 91.92% against 91.60%, the doubtful readings offered 5.045 a moment \
                 against 5.051, no figure worse in any set or collection; the major mode heard to go on where the major third \
                 comes back first, and applied diminished sevenths left out of the signs of minor: of the frames of `tune` where \
                 the raised third put the parallel minor before the experts' major, 281 left of 481; the chords that lead to \
                 a cadence, against main d4c9bad6: an acceptable whole reading expected first at 80.03% against 79.77%, the \
                 readings offered the same at every moment, no order figure worse in any set or collection; a close on a tonic without its third, against main 2c8993cc: an \
                 acceptable whole reading expected first at 80.31% against 80.28%, no figure worse in any set or collection; \
                 in a blind sample of 40 places, two judges each, the reading put first was more apt than the one displaced at \
                 27, less apt at 8 and alike at 5; \
                 the chords before a \
                dominant and its tonic heard in their key, and chords outside the scale where the key begins one chord back, against main 2c8993cc: \
                an acceptable whole reading expected first at 80.31% against 80.28%, within chance, and among the first two at \
                87.60% against 87.58%; no collection worse; in a first blind sample of 40 places, two judges each, the reading \
                put first was preferred at 23 and the one displaced at 13, which missed the bar set beforehand, and in a second, \
                after the limits it suggested, at 30 against 8",
};

/// Notes outside the chord that behave as nonchord tones: weak, or moving on by step.
pub const NONCHORD_TONES: Comparison = Comparison {
    id: "order.nonchord_tones",
    summary: "Of readings that the comparisons before do not tell apart, lists first those with fewer notes outside \
              the chord that are unconvincing as nonchord tones: a note that sounds at the onset of the moment's beat, \
              where it is metrically strong, and that does not move on in its line to a note a step away each time it \
              sounds in the beat, as heard by the report point. A note outside the chord that comes only after the \
              onset, or that each time moves on by step, as a passing note or a suspension does, is not counted. \
              Notes are counted once for each pitch class.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 153–154 (HPR 4: \"Prefer ornamental dissonances that are (a) closely followed by an event a \
                      step or half-step away in pitch height, and (b) metrically weak\"; in m. 18 of Bach's Gavotte the \
                      most plausible root takes in fewer of the notes than another, since under it \"the chord-tones \
                      emerge as metrically strong, and the ornamental tones as metrically weak\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 186 (the kinds of nonchord tone by how they are approached and left); p. 195 \
                      (\"Suspensions almost always fall on accented beats or accented portions of beats\", and are left \
                      by step); p. 205 (appoggiaturas \"are accented\" and left by step); p. 207 (escape tones, left by \
                      leap, are usually \"unaccented\")",
        },
    ],
    principles: &[Principle {
        about: "nonchord_tones",
        text: "A note outside the chord is easiest to hear as a decoration where it is weak, or where its line moves on \
               by step, so a strong note left outside the chord without such a step speaks against a reading.",
        citation: 0,
        pages: "pp. 153–154",
    }],
    provenance: "measured by the expected order figures against main 6308db07 on tune, 975 pieces: an acceptable whole \
                 reading first at 72.0% of the music against 71.4%, among the first two at 80.7% against 80.5%, the \
                 chord alone first at 81.1% against 80.5%, and 0.671 doubtful readings before the first acceptable one a \
                 moment against 0.684; every expected figure better or unchanged in every set and collection, and the \
                 readings offered the same at every moment",
};

/// A chord whose members all sound rather than one that lacks some of them.
pub const COMPLETE: Comparison = Comparison {
    id: "order.complete",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose chord has fewer of \
              its members missing from the notes sounding in the moment's beat, up to the report point: the \
              members of a chord are usually all present. A member counts as present where a note of its pitch \
              class sounds, unless order.chord_tones finds that it only decorates the chord, and also where \
              order.chord_tones finds that a note outside the chord stands for it, moving on to it by step, if that is \
              the only such note. Where two or more notes stand for members, as in a cadential six-four, those members \
              count as missing. The fifth of a major or minor triad or a dominant seventh chord doesn't count as missing, \
              on the beat or around it, where the root, the tonic or fifth degree of the key or of the key the chord is applied to, \
              is the lowest note as the beat begins, the fifth doesn't sound in the beat, and the minor or major sixth above \
              the root comes in after the beat has begun. The sixth is told by its sound, so a raised fifth \
              is one too, and it still counts as a note outside the chord.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 82 (\"all members of the triad are usually present\"; in three parts \"complete triads are \
                      commonly used; however, the 5th of the triad is often omitted\"); p. 121 (\"inverted triads are \
                      usually complete in three-part writing\"); pp. 195–196 (a suspension \"holds on to, or suspends, a \
                      chord tone\", which \"should not be present anywhere in the texture\" meanwhile); p. 135 (\"much \
                      debate\" over what symbols to use for the cadential six-four, I⁶₄ or V⁶₄–⁵₃)",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 334–336 (6/3 chords \"can embellish or substitute for\" 5/3 chords \"on any degree of the scale\", \
                      \"most significant in connection with the tonic and dominant degrees\", whose \"harmonic force can be \
                      felt even when they do not support a 5/3 chord\"; over the tonic \"the 6th above the bass decorates the \
                      5th\" or \"substitutes for the 5th\", p. 334; over the dominant a passing sixth makes \"not a iii⁶ but, \
                      rather, part of an expanded dominant\", p. 335). They tell it of triads and ask for no moment at which the \
                      sixth comes in: in Brahms's op. 15 it is there from the start. That it comes in after the beat has begun, \
                      that the dominant may have its seventh, that an applied chord counts alike and that the absent fifth then \
                      counts for nothing are our inferences",
        },
    ],
    principles: &[
        Principle {
            about: "complete",
            text: "A chord is usually heard with all its notes present, so each note of its chord that is \
                   not heard speaks against a reading. A single chord note that is only \
                   delayed, by a note that moves on to it by step, counts as present.",
            citation: 0,
            pages: "pp. 82, 121, 195–196",
        },
        Principle {
            about: "in_place_of_fifth",
            text: "The tonic and the dominant are such strong degrees that their chords can be heard over them even without the \
                   fifth. A sixth above the bass can decorate the fifth or take its place.",
            citation: 1,
            pages: "pp. 334–336",
        },
    ],
    provenance: "measured by the expected order figures against order.chord_tones and order.key_fit on tune, 975 \
                 pieces: an acceptable whole reading first at 69.4% of the music against 66.1%, among the first two \
                 at 79.5% against 78.4%, the chord alone first at 78.5% against 75.4%, and 0.76 doubtful readings \
                 before the first acceptable one a moment against 0.83; every expected figure better or unchanged in \
                 every set and collection, and the readings offered the same at every moment; the sixth in place of the \
                 fifth, against main 2c8993cc: an acceptable whole reading first at 80.31% against 80.28%, among the first \
                 two at 87.61% against 87.58%, the chord alone first at 87.74% against 87.72%; in a blind sample of 40 places, \
                 two judges each, the reading put first was more apt than the one displaced at 33, less apt at 5 and split at 2",
};

/// A chord in a stable position rather than a six-four outside its recognised uses, or rather than a six-three over the
/// fifth degree or the tonic that the notes do not set apart from a six-four.
pub const SIX_FOUR: Comparison = Comparison {
    id: "order.six_four",
    summary: "Of readings that the comparisons before do not tell apart, lists later those whose chord is a six-four, a \
              triad over its fifth: a triad in second inversion is much less stable than in root position or first \
              inversion. A major or minor six-four in one of its recognised uses is not listed later, where its root and \
              third sound in the beat. A pedal six-four's fifth stays in the bass from a triad in root position on that \
              note, one or more beats before. A cadential six-four is on the tonic, of the key or of the key it is \
              applied to, and its bass stays until the dominant on it follows, on a beat no stronger. A triad \
              in first inversion over the fifth degree or the tonic, such as iii⁶ or vi⁶, comes as late as a six-four, \
              unless its own fifth sounds on the beat and the note a fourth above the bass, the root of the six-four on \
              the same bass, does not.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 133 (\"the second inversion of a triad is considered to be a much less stable sonority than \
                      either of the other two bass positions\"; a six-four outside its few uses \"would probably be \
                      considered an incorrect usage in this style\"; a diminished six-four has a dissonance above the \
                      bass too, \"a +4\"); pp. 135–136 (the cadential six-four \"does not represent a tonic\" but \
                      delays the V, and \"occurs either on a stronger beat than the V ... or on a stronger portion of \
                      the beat\", in triple metre also on the second beat before a V on the third); p. 137 (the passing \
                      six-four has a \"weak harmonic function\"); pp. 139–140 (the pedal six-four: \"One way of \
                      elaborating a static root-position triad is to move the 3rd and 5th of the triad up by step and then back down by step to their \
                      original positions. The sonority that results is a six-four chord\"; \"either a I–(IV64)–I \
                      progression or a V–(I64)–V progression\"); p. 420 (a dominant whose fifth is replaced by a sixth \
                      has the notes of iii⁶, \"but the function is clearly dominant\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 334–336 (6/3 chords \"can embellish or substitute for\" 5/3 chords, above all on the tonic and the \
                      dominant, \"such strong scale degrees that their harmonic force can be felt even when they do not \
                      support a 5/3 chord\": vi⁶ \"is often a variant of I rather than an inversion of vi\", and iii⁶ \"can \
                      function as a decoration of or substitute for V\"); that such a chord is heard as itself where its \
                      fifth sounds without the root of the six-four is our inference",
        },
    ],
    principles: &[
        Principle {
            about: "six_four",
            text: "A triad over its fifth, a six-four, sounds much less stable than the same triad over its root or its \
               third, so being one speaks against a reading. This does \
               not count against a six-four over a bass that stays from a triad in root position on the same note, or \
               on the tonic before the dominant that it delays over the same bass, where such a chord is expected.",
            citation: 0,
            pages: "pp. 133, 135–136, 139–140",
        },
        Principle {
            about: "apparent_six_three",
            text: "Over the fifth degree or the tonic, a sixth above the bass often only decorates or replaces the fifth of \
               the chord on that bass, so a triad in first inversion there is no more stable than a six-four.",
            citation: 1,
            pages: "pp. 334–336",
        },
    ],
    provenance: "measured by the expected order figures against main fae6bd1e on tune, 975 pieces: an acceptable whole \
                 reading first at 74.7% of the music against 74.1%, among the first two at 82.1% against 81.9%, the \
                 chord alone first at 82.7% against 82.2%, and 0.602 doubtful readings before the first acceptable one a \
                 moment against 0.613; every expected figure better or unchanged in every set and collection but one, \
                 the key alone first in the first movements of Beethoven's sonatas, 0.03 points lower; the readings \
                 offered the same at every moment. A pedal six-four not listed later: \
                 against main 398d42fd the chord alone first at 82.72% against 82.70%, the whole reading among the \
                 first two at 82.13% against 82.11%; every expected figure better or unchanged in every set and \
                 collection. A six-three over the fifth degree or the tonic listed as late as a six-four: against main \
                 f98e1657 an acceptable whole reading first at 78.02% against 77.95%, among the first two at 84.73% \
                 against 84.69%, the chord alone first at 85.19% against 85.11%; every expected figure better or \
                 unchanged in every set and collection; in a blind sample of 30 places, two judges each, the reading \
                 put first was more apt than the one displaced at 22, less apt at 2 and alike at 6. A cadential \
                 six-four not listed later: against main 563d4b7d an acceptable whole reading first more often by 0.03 \
                 points (95% interval 0.01 to 0.05), the key alone by 0.02 and the chord alone by 0.02, and 0.0006 fewer \
                 doubtful readings before the first acceptable one a moment; no expected figure worse in any set or \
                 collection",
};

/// A chord that takes in the beat's essential notes, those left without its passing and neighbour notes, where they make up a
/// triad.
pub const ESSENTIAL_NOTES: Comparison = Comparison {
    id: "order.essential_notes",
    summary: "Of readings that the comparisons before do not tell apart, lists later those whose chord leaves outside \
              it one of the beat's essential notes, where these make up a chord by themselves: the notes left when \
              those that sound on the beat only as passing or neighbour notes, as order.chord_tones finds them, are \
              set aside, where there are such notes and those left are the three notes of a major, minor, diminished \
              or augmented triad, other than a major or minor six-four over the note sounding lowest at the beat's \
              onset. Where D, F and A sound on the beat and C only passes, IV in C, which takes in C and leaves D \
              outside, comes after ii. A reading does not come later where each essential note outside its chord is an \
              appoggiatura or a suspension to it: its bass is the note sounding lowest at the beat's onset, unless no \
              note or only one line sounds there, and in one of the lines that last sound the note on the beat, the \
              next other note heard by the report point is a member of the chord, a semitone or a tone lower, or a \
              semitone higher where the note lies outside the reading's key. The notes of a key are those \
              order.near_tonic takes.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 154 (HPR 4: \"Prefer ornamental dissonances that are (a) closely followed by an event a step or \
                      half-step away in pitch height, and (b) metrically weak\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 369 (\"Passing tones are usually dissonant, although a 5-6 or 6-5 progression can produce a \
                      consonant passing tone\"; they \"normally occur on unaccented beats or parts of the beat\"); p. 95 (in \
                      a chorale by Bach, an accented passing tone: \"the A in the tenor, not the B, is the actual chord \
                      tone\"); p. 376 (accented incomplete neighbours, or appoggiaturas, \"metrically strong nonchord \
                      tones\": \"the resolution is almost always down unless the accented neighbor happens to be a leading \
                      tone\"); p. 377 (chromatic lower neighbours \"produce the melodically active effect of leading tones\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 185 (nonchord tones have an \"embellishing quality\", \"in contrast to chord tones, which are \
                      structurally more important\"); p. 195 (a suspension \"holds on to, or suspends, a chord tone\"; a \
                      chromatic lower neighbour \"acts as a leading tone to the tone it ornaments\"); p. 205 (appoggiaturas \
                      are, as a very general rule, \"accented\" and \"left by descending step\"); p. 133 (\"the instability of \
                      the six-four\")",
        },
    ],
    principles: &[Principle {
        about: "essential_notes",
        text: "A weak note that only passes by step between other notes decorates the chord, even where it is consonant with \
               them. So where the notes of the beat without such decorations make up a triad, a reading that leaves one of \
               these three notes outside its chord has more against it, unless that note leans on a note of its chord as an \
               appoggiatura or a suspension does.",
        citation: 1,
        pages: "pp. 95, 369, 376",
    }],
    provenance: "the condition on the bass is an inference; measured by the expected order figures against main \
                 6aef9b17 on tune, 975 pieces: an acceptable whole reading first at 77.09% of the music against 76.91%, \
                 the chord alone first at 84.44% against 84.25%, every expected figure better or unchanged in every set \
                 and collection, and the readings offered the same at every moment; in a blind sample of 30 places, two \
                 judges each, the reading put first was more apt than the one displaced at 14, less apt at 2 and alike \
                 at 11",
};

/// A chord close to the tonic of the key, counted in fifths from its root, or from its farthest note where it holds a note
/// outside the key.
pub const NEAR_TONIC: Comparison = Comparison {
    id: "order.near_tonic",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose chord lies fewer \
              fifths, up or down the line of fifths, from the tonic of the reading's key: the chords of a key are \
              placed by how many falling fifths lead from them back to its tonic. A chord whose notes all belong to the \
              key counts by its root; one with a note outside the key counts by its member that lies farthest from \
              the tonic. The notes of a major key are its scale, those of a minor key the natural minor scale with \
              the raised sixth and seventh degrees as well. An applied chord is counted from the tonic of the key too, \
              not from the root of the chord it is applied to.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 95–105 (the chords of a key placed by the circle of fifths, back from the tonic); p. 98 (\"The \
                  ultimate harmonic goal of any tonal piece is the tonic triad\"); p. 101 (the iii chord is \"far \
                  removed from the tonic triad\"; \"When 3̂ is found in a major-mode bass line, the chord above it is \
                  almost always a I6 rather than a iii\"); p. 103 (the IV chord \"lies a P5 below the tonic\")",
    }],
    principles: &[Principle {
        about: "near_tonic",
        text: "The chords of a key lead back to its tonic by falling fifths, and a chord whose root lies many fifths \
               away, such as iii, is far removed from the tonic. A chord with a note from outside the key is as far \
               removed as its farthest note. Where the notes can be heard as more than one chord, the one that lies the \
               fewest fifths from the tonic is listed first.",
        citation: 0,
        pages: "pp. 95–105",
    }],
    provenance: "measured by the expected order figures on tune, 975 pieces, against the preference it replaced, for a root \
                 close to that of the chord before: an acceptable whole reading first at 75.39% of the music against \
                 74.93%, the chord alone first at 83.40% against 82.96%, and 0.591 doubtful readings before the first \
                 acceptable one a moment against 0.598; every expected figure better or unchanged in every set and \
                 collection but the key alone, first 0.01 points less often on tune, where the key ranked first is \
                 already another than the expert's; the readings offered the same at every moment",
};

/// The note sounding lowest at the beat's onset as the bass.
pub const BASS: Comparison = Comparison {
    id: "order.bass",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose bass is the note \
              sounding lowest at the onset of the moment's beat: which note is the real bass depends on metric \
              placement, and the note at the beat's onset is the metrically strong one. A bass enharmonic with that \
              note counts as that note. Where no note sounds at the beat's onset, or only one line, in unison or \
              octaves, whose lowest note may be a melody note with no bass under it, it tells no readings apart. It \
              comes before the preference against six-fours, which weighs a position the bass has decided. Where \
              the fifth of a chord is lowest and the bass has gone on to it from a lower note on a stronger beat of the \
              bar, the chord taking in every bass since, that note counts as the bass of the beat too. Where the lowest \
              note lies a fifth or more above such a note, it belongs to the voices that fill in a broken chord, and only that \
              note counts as the bass of a chord offered over it, also where one line sounds alone. Where two or more notes \
              sound at the moment, and the same chord is named over the lowest of them and over another note that only the music \
              around the moment shows as its bass (offer.real_bass), the lowest of them counts for both names.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 43 (an inversion \"is determined only by what member of the chord is in the \
                      bass\"); p. 134 (\"your analysis of the 'real' bass note will depend on the context, taking into \
                      account such factors as metric placement, duration, and register\"); p. 115 (in a bass \
                      arpeggiation, the note at the start of the bar is \"the primary bass note\"; the other notes of \
                      a fast figure, \"inner voices that are simply filling in the chords\", \"are not part of the bass \
                      line\" and don't create inversions); p. 134 (six-fours \"may come about through a bass \
                      arpeggiation involving a root position triad\")",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "p. 47 (Lerdahl and Jackendoff's metrical preference rule: \"prefer a metrically stable bass\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 75 (\"large leaps (5ths, 6ths, and octaves) establish a new point of departure for the line in a \
                      different register\")",
        },
    ],
    principles: &[
        Principle {
            about: "bass",
            text: "Listeners hear the note sounding lowest at the start of the beat, where the beat is strong, as the \
                   bass, so another bass speaks against a reading.",
            citation: 0,
            pages: "pp. 115, 134",
        },
        Principle {
            about: "beneath",
            text: "Where a chord is broken up, the bass is the low note with which it begins. The higher notes that follow only fill \
                   in the chord, so it does not change its position when one of them is the lowest for a while.",
            citation: 0,
            pages: "p. 115",
        },
    ],
    provenance: "measured by the expected order figures against order.chord_tones, order.key_fit, order.complete \
                 and the preference then in place of order.near_tonic, for a root close to that of the chord before, on tune, 975 pieces: an acceptable whole reading first at 70.8% of the music \
                 against 70.3%, among the first two at 79.9% against 79.8%, the chord alone first at 79.9% against \
                 79.5%, and 0.729 doubtful readings before the first acceptable one a moment against 0.737; every \
                 expected figure better or unchanged in every set and collection, and the readings offered the same \
                 at every moment; the low note beneath a broken chord, against joined-changes 1b9a2dd8: an acceptable \
                 whole reading first at 80.72% against 80.63%, the chord alone first at 87.93% against 87.88%, no \
                 collection worse",
};

/// A chord in root position rather than one in inversion.
pub const POSITION: Comparison = Comparison {
    id: "order.position",
    summary: "Of readings that the comparisons before do not tell apart, lists first those whose chord is in root \
              position, its root in the bass: where a chord in root position and one in inversion can both be heard, \
              the one in root position is usually the principal one. The tonic of a cadential six-four, as \
              order.six_four knows it, is listed first over its fifth instead: it belongs to the dominant on that bass \
              and stands for no tonic in root position. It decides last, since rhythm and melody can \
              make the inversion the principal one, mostly where the beat begins without a bass.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 138 (\"In most cases where the 6/3 and 5/3 positions of a chord appear together or in close \
                      conjunction, 5/3 is the principal chord, because of the stability of its perfect 5th. However, \
                      rhythmic and melodic factors may cause the reverse to be true\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential six-four \"does not represent a tonic triad, even though it contains all the \
                      notes\"); pp. 143–144 (it \"should not be thought of as a substitute for a tonic triad in root \
                      position\")",
        },
    ],
    principles: &[Principle {
        about: "position",
        text: "A chord is most stable in root position, so where nothing else tells the readings apart, one whose \
               chord has its root in the bass is listed before one whose chord is inverted.",
        citation: 0,
        pages: "p. 138",
    }],
    provenance: "measured by the expected order figures against the comparisons before it alone on tune, 975 pieces: an \
                 acceptable whole reading first at 74.93% of the music against 74.69%, the chord alone first at 82.96% \
                 against 82.72%, and 0.598 doubtful readings before the first acceptable one a moment against 0.602; every \
                 expected figure better or unchanged in every set and collection, and the readings offered the same at \
                 every moment",
};

/// A chord's own numeral in the key rather than its name by way of a degree.
pub const NUMERAL: Comparison = Comparison {
    id: "order.numeral",
    summary: "Of readings of one chord in one key that the comparisons before do not tell apart, lists first the one that gives the \
              chord its own numeral in the key, then the one that names it as the dominant or leading-tone chord of a degree, then \
              one that names it by way of a degree otherwise: I before IV/V, and vii°/IV before ii°/ii. The names of a \
              chord outside the key's scale that has a numeral of its own, such as ♭VII and IV/IV, stay together. So do VII and \
              V/III in minor, since that chord is mostly heard as the dominant of III.",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 257 (in minor, \"V/VI ... would usually be analyzed as III instead of as a secondary dominant\", while V/III is \
                  \"usable\", because VII \"usually function[s]\" as the dominant of III anyway); p. 297 (\"Secondary functions other \
                  than V, vii°, and vi also occur occasionally\")",
    }],
    principles: &[Principle {
        about: "numeral",
        text: "A chord of the key's own scale is usually named by its numeral there, and not by way of another degree, so where \
               nothing else tells the two names apart, its own numeral is listed first.",
        citation: 0,
        pages: "p. 257",
    }],
    provenance: "docs/design/listener-state.md, \"The comparisons\"",
};

/// Every comparison, in the order in which they decide: the first that tells two readings apart decides. The first adds up
/// what the others find.
pub const COMPARISONS: &[Comparison] = &[
    LEAST_COST,
    CHORD_TONES,
    KEY_FIT,
    NONCHORD_TONES,
    COMPLETE,
    BASS,
    SIX_FOUR,
    ESSENTIAL_NOTES,
    NEAR_TONIC,
    POSITION,
    NUMERAL,
];

/// A note outside a reading's chord that sounds in place of a member of it and moves on to that member (`stand_ins`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StandIn {
    pub note: String,
    /// The member, as the chord spells it.
    pub member: String,
    /// Whether the note is the sixth above a dominant's root, which takes the place of its fifth without having to move there
    /// (`substituted_sixth`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_sixth: bool,
}

/// What a comparison found in one reading.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Standing {
    /// The comparison's id.
    pub comparison: &'static str,
    /// What it found, the `about` of its principle.
    pub kind: &'static str,
    /// What the reading costs to believe, all told (`LEAST_COST`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<WholeCost>,
    /// All that speaks against the reading's chord, thing by thing, which adds up to `WholeCost::chord` (`LEAST_COST`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub against: Vec<Against>,
    /// The notes it looked at, one spelling for each pitch class, in the order first heard: those of the beat
    /// (`CHORD_TONES`), or those left without `ornaments` where they make up a triad, and else none (`ESSENTIAL_NOTES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Whether `notes` are those of only the part of the beat in which the moment falls, since the beat holds more than
    /// one chord (`chord_window`; `CHORD_TONES`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_part: bool,
    /// Whether that part counts because it is struck as a chord of its own, though one chord could take in the beat's notes
    /// (`is_struck_over_its_own_bass`; `CHORD_TONES`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_struck: bool,
    /// Whether `notes` are those of the whole half bar or bar around the beat, since the beat is part of a chord broken up
    /// over it (`broken_chord_window`; `CHORD_TONES`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_broken: bool,
    /// The notes that sound on the beat only as passing or neighbour notes, where those left make up a triad
    /// (`ESSENTIAL_NOTES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ornaments: Vec<String>,
    /// Those of `notes` that the reading hears outside its chord (`CHORD_TONES`, `ESSENTIAL_NOTES`), or those notes of the
    /// beat outside it that are unconvincing as nonchord tones (`NONCHORD_TONES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<String>,
    /// The root of the reading's seventh chord where it sounds on the beat only as a passing or neighbour note and the
    /// seventh does not: the chord is only an apparent seventh chord (`apparent_member`). It counts as a note outside
    /// the chord (`CHORD_TONES`) and as a member that does not sound (`COMPLETE`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apparent: Vec<String>,
    /// The seventh of the reading's chord where it only decorates the triad (`apparent_member`); it counts as
    /// `apparent` does.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub decorating: Vec<String>,
    /// Whether that seventh sounds only before or after the chord's root, never with it, a line stepping from one to the
    /// other (`successions`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_apart: bool,
    /// Whether the reading's chord is a seventh chord, neither a dominant nor a fully diminished one, of which some member
    /// does not sound (`is_incomplete`): it counts as one more note outside the chord (`CHORD_TONES`). `COMPLETE` says which
    /// members are missing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_incomplete: bool,
    /// The seventh of the reading's minor, major or half-diminished seventh chord where it is heard to go on, but not down
    /// by step, and the reading does not come later already (`CHORD_TONES`). It counts as one more note outside the chord,
    /// though it sounds as a member (`COMPLETE`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<String>,
    /// Those of `outside` that stand for a member of the reading's chord, to which they move on, so that they do not count as
    /// outside it (`CHORD_TONES`); or, where only one note does, that note, so that its member does not count as missing
    /// though `missing` names it (`COMPLETE`); or all of `outside`, where each is an appoggiatura or a suspension to the
    /// chord, so that the reading does not come later (`ESSENTIAL_NOTES`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stands_for: Vec<StandIn>,
    /// Those of `outside` that each time move on at once by step to a member of the reading's chord, and stand for none
    /// (`CHORD_TONES`). They count as outside it, but cost less than other notes (`LEAST_COST`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ornamental: Vec<String>,
    /// The sixth that comes in later in the beat in place of the chord's fifth, which does not sound, over the tonic or the
    /// dominant (`later_sixth`; `CHORD_TONES`, `COMPLETE`). It still counts as outside the chord, but the fifth does not count
    /// as missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_place_of_fifth: Option<StandIn>,
    /// The members of the reading's chord that no note of the beat sounds (`COMPLETE`), in the chord's order: root,
    /// third, fifth, seventh; one that sounds without counting as a member is in `apparent` or `decorating`. Empty
    /// where every member sounds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// Whether the reading's chord is a triad over its fifth (`SIX_FOUR`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_six_four: bool,
    /// Whether that six-four is a pedal one, over a bass that stays from a triad in root position on it
    /// (`six_fours`); it does not come later (`SIX_FOUR`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_pedal: bool,
    /// Whether that six-four is on the tonic and delays the dominant that follows over the same bass (`six_fours`); it does
    /// not come later (`SIX_FOUR`). For `POSITION`, whether the reading's chord makes such a six-four there, over whatever
    /// bass the reading has it: it is listed first over its fifth.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_cadential: bool,
    /// Whether the reading's chord is a triad in first inversion over the fifth degree or the tonic that the notes do not
    /// set apart from the six-four over the same bass (`is_apparent_six_three`); it comes as late as a six-four
    /// (`SIX_FOUR`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_apparent_six_three: bool,
    /// The natural logarithm of the probability of the likeliest analysis of the music heard that puts the
    /// reading's key at the moment's segment (`KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<f64>,
    /// How many of the 24 keys come before the reading's (`KeyFits::compare`; `KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_rank: Option<usize>,
    /// The closely related key just before which the reading's key comes, since the music last closed in the reading's key
    /// (`closes::displaced`; `KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub displaces: Option<String>,
    /// Where the tonic of that close arrived without its third, the third degree heard last before it, which tells the mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub third_before: Option<String>,
    /// The closely related key just before which the reading's key comes, since the music is resolving into the reading's key
    /// (`resolution::resolving`; `KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolves_before: Option<String>,
    /// The cadence to which the moment leads in the reading's key, where the key comes before others that fit the music better
    /// because of it (`look_back`; `KEY_FIT`). Nothing then speaks against the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leads_to: Option<ArrivalAhead>,
    /// The slice of the tonic to which the dominant of the reading's key goes, where the key comes before every other because the
    /// moment was first heard in it and keeps it (`kept_key`; `KEY_FIT`). Nothing then speaks against the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_by: Option<WhyKept>,
    /// The segments heard that the analysis takes in, the moment's segment first counted from 1 (`KEY_FIT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segments: Option<(usize, usize)>,
    /// What the chords that come in in the moment's segment, or else the last before it that goes on there, are in the reading's key, in the order
    /// heard (`chords::in_key`; `KEY_FIT`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chords: Vec<ChordInKey>,
    /// The note by which the reading's chord is placed (`NEAR_TONIC`): its root, or where a member lies outside the key
    /// (`is_chromatic`), the member that lies farthest from the tonic of the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_by: Option<String>,
    /// Whether the reading's chord holds a note outside its key, so that `placed_by` is its farthest member and not
    /// always its root (`NEAR_TONIC`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_chromatic: bool,
    /// How many fifths lie between `placed_by` and the tonic of the reading's key (`NEAR_TONIC`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fifths: Option<u32>,
    /// The note sounding lowest at the onset of the moment's beat (`BASS`); none where no note sounds there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowest: Option<String>,
    /// The note of an earlier, stronger beat of the bar that goes on as the bass of the reading's chord beneath the moment, though a
    /// higher note is the lowest now (`going_on_beneath`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beneath: Option<String>,
    /// The note in the bass at the moment, where two or more notes sound, and one chord is named both over it and over another note that only
    /// the music around the moment shows as its bass (`sounding_beside`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sounding: Option<String>,
    /// The reading's bass (`BASS`).
    /// The tonic that stays in the bass as a pedal point under the reading's chord (`BeatNotes::pedal_under`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bass: Option<String>,
    /// Whether the bass has only moved on from the reading's bass through the notes of its chord, within the bar (`BASS`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_arpeggiated: bool,
    /// Whether the reading's chord is in inversion, another note than its root in the bass (`POSITION`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_inverted: bool,
    /// How the reading names its chord by way of a degree, where another reading names the same chord in the same key (`NUMERAL`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_way: Option<ByWay>,
}

/// How a chord is named by way of a degree of the key, the name that comes first before the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ByWay {
    /// As the degree's dominant or leading-tone chord.
    Dominant,
    /// As another chord in the degree's key.
    Other,
}

impl Standing {
    /// How many members of the reading's chord sound without counting as chord tones.
    fn not_counted(&self) -> usize {
        self.apparent.len() + self.decorating.len()
    }

    /// How many members of the reading's chord count as missing from the notes of the beat (`COMPLETE`).
    fn missing_members(&self) -> usize {
        self.missing.len() - self.stands_for.len() - usize::from(self.in_place_of_fifth.is_some())
            + self.not_counted()
    }

    /// How many notes count as outside the reading's chord, and whether it comes later among readings that hear as many,
    /// since its seventh only decorates or its seventh chord lacks a member (`CHORD_TONES`).
    fn outside_chord(&self) -> (usize, bool) {
        let count = self.outside.len() - self.stands_for.len()
            + self.not_counted()
            + usize::from(self.is_incomplete)
            + self.unresolved.len();
        (count, !self.decorating.is_empty() || self.is_incomplete)
    }

    /// Whether the reading's chord is no more stable than a six-four, and so comes later (`SIX_FOUR`).
    fn is_unstable(&self) -> bool {
        let is_in_use = self.is_pedal || self.is_cadential;
        self.is_six_four && !is_in_use || self.is_apparent_six_three
    }

    /// Whether the reading leaves outside its chord an essential note of the beat that does not stand for a member of it
    /// (`ESSENTIAL_NOTES`).
    fn leaves_essential_notes(&self) -> bool {
        self.outside.len() > self.stands_for.len()
    }
}

/// The notes a moment's readings are compared on: those sounding in the moment's beat, from its onset to its end
/// or the report point, or in the part of the beat in which the moment falls where the beat holds more than one chord, or in
/// the half bar or bar around it where a chord is broken up over that (`chord_window`; "the beat" in what follows is the
/// stretch that counts), one spelling for each pitch class, in the order first heard, and the note sounding lowest at
/// the beat's onset, where more than one pitch class sounds there.
#[derive(Clone)]
pub struct BeatNotes {
    notes: Vec<Tpc>,
    /// Whether they are those of only a part of the beat (`chord_window`).
    is_part: bool,
    /// Whether that part is struck as a chord of its own (`is_struck_over_its_own_bass`).
    is_struck: bool,
    /// Whether they are those of the half bar or bar around the beat (`broken_chord_window`).
    is_broken: bool,
    lowest: Option<Tpc>,
    /// The note in the bass at the moment itself, where more than one pitch class sounds.
    sounding: Option<Tpc>,
    /// The notes sounding lowest at the onsets of stronger beats of the bar before this one, and below its own lowest
    /// (`primary_basses`).
    primary: Vec<PrimaryBass>,
    /// Where the lowest note at the onset lies in another register than the bass of a stronger beat of the bar, that note, and those
    /// basses (`far_basses`).
    far: Option<(Tpc, Vec<PrimaryBass>)>,
    /// The note that stays in the bass from before the beat to its end, held or struck again (`staying_bass`).
    staying: Option<Tpc>,
    /// Those of `notes` that sound in the beat only as passing or neighbour notes (`is_ornament`).
    ornaments: Vec<Tpc>,
    /// Those of `notes` that are not among `ornaments`, where there are ornaments and the others make up a triad
    /// (`essential_triad`); else none.
    essential: Vec<Tpc>,
    /// The steps by which `essential` move on, as an appoggiatura or a suspension may (`leans_on`).
    leans: Vec<Lean>,
    /// Those of `notes` that each time they sound in the beat move on up by step.
    rising: Vec<Tpc>,
    /// Those of `notes` that are heard to go on, but not down by step (`goes_on_but_not_down`).
    unresolved: Vec<Tpc>,
    /// The steps by which `notes` move on over the same bass to notes that do not sound in the beat (`steps_on`).
    steps: Vec<StepOn>,
    /// Those of `notes` that would be unconvincing as nonchord tones (`is_unconvincing`).
    unconvincing: Vec<Tpc>,
    /// For each of `notes` that each time it sounds in the beat moves on at once by step, the pitch classes it moves to, as a bit
    /// set (`onward`).
    onward: Vec<(Tpc, u16)>,
    /// The pairs of pitch classes that sound in the beat only one after the other, a line stepping from the first to
    /// the second (`successions`).
    successions: Vec<(u8, u8)>,
    /// Those of `notes` that do not sound as the beat begins.
    later: Vec<Tpc>,
    /// The notes sounding just before the beat; none at the opening.
    before: Vec<Tpc>,
}

/// A note of the beat that moves on by step over the same bass (`steps_on`).
#[derive(Clone)]
struct StepOn {
    note: Tpc,
    /// The pitch class it moves to.
    to: u8,
    /// The pitch classes sounding where it arrives.
    sounding: u16,
}

/// A note of the beat that moves on down by step or up by a semitone (`leans_on`).
#[derive(Clone)]
struct Lean {
    note: Tpc,
    /// The pitch class it moves to.
    to: u8,
    is_up: bool,
}

impl BeatNotes {
    pub fn of(heard: &Heard) -> BeatNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let (window, extent) = chord_window(slices, now);
        let is_struck = extent == Extent::Struck;
        let (is_part, is_broken) = (is_struck || extent == Extent::Part, extent == Extent::Broken);
        let sounding = (!slices[now].is_single_line()).then(|| slices[now].bass()).flatten();
        let sounding = sounding.map(|note| note.tpc);
        BeatNotes { is_part, is_struck, is_broken, sounding, ..BeatNotes::in_window(slices, window) }
    }

    /// The pedal point above which the reading's chord is heard, if it is: the bass stays on the tonic of its key, or of the
    /// key it is applied to, and the chord is
    /// the dominant seventh or a leading-tone chord. A pedal point "becomes an NCT as the harmonies around it change" (Kostka,
    /// Payne and Almén 2023, p. 210). It counts as a note outside the chord, but unlike other nonchord tones it need not move on by
    /// step, since it ends by staying until the harmony agrees with it again, and it is not the chord's bass.
    fn pedal_under(&self, label: &Label) -> Option<Tpc> {
        self.staying.filter(|&bass| tonic_pedal::is_pedal_of(label, bass))
    }

    /// The notes of the beat, or part of it, `slices[onset..end]`, given the slices heard.
    fn in_window(slices: &[Slice], beat: Unit) -> BeatNotes {
        let (onset, end) = beat.window();
        let notes = sounding(&slices[onset..end]);
        // A single line, or a line in octaves, has no bass under it: its lowest note may be a melody note.
        let lowest = (!slices[onset].is_single_line()).then(|| slices[onset].bass()).flatten();
        let ornaments: Vec<Tpc> =
            notes.iter().copied().filter(|&note| is_ornament(slices, (onset, end), note)).collect();
        let essential = essential_triad(&notes, &ornaments, slices[onset].bass().map(|note| note.tpc));
        let leans = essential.iter().flat_map(|&note| leans_on(slices, (onset, end), note)).collect();
        let rising =
            notes.iter().copied().filter(|&note| moves_up_by_step(slices, (onset, end), note)).collect();
        let unconvincing =
            notes.iter().copied().filter(|&note| is_unconvincing(slices, (onset, end), note)).collect();
        let onward =
            notes.iter().filter_map(|&note| Some((note, onward(slices, (onset, end), note)?))).collect();
        let unresolved =
            notes.iter().copied().filter(|&note| goes_on_but_not_down(slices, (onset, end), note)).collect();
        let steps = notes.iter().flat_map(|&note| steps_on(slices, beat, note)).collect();
        let successions = successions(&slices[..end], onset);
        let primary = lowest.map(|note| primary_basses(slices, beat, note)).unwrap_or_default();
        let far = slices[onset].bass().and_then(|lowest| {
            let far = far_basses(slices, beat, lowest);
            (!far.is_empty()).then_some((lowest.tpc, far))
        });
        let at_onset = pitch_classes(&sounding(&slices[onset..=onset]));
        let later = notes.iter().copied().filter(|&note| at_onset & 1 << pitch_class(note) == 0).collect();
        let lowest = lowest.map(|note| note.tpc);
        let staying = staying_bass(slices, beat);
        let before = if beat.is_held_into { Some(onset) } else { onset.checked_sub(1) };
        let before = before.map(|at| sounding(&slices[at..=at])).unwrap_or_default();
        BeatNotes {
            notes,
            is_part: false,
            is_struck: false,
            is_broken: false,
            lowest,
            sounding: None,
            primary,
            far,
            staying,
            ornaments,
            essential,
            leans,
            rising,
            unresolved,
            steps,
            unconvincing,
            onward,
            successions,
            later,
            before,
        }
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
        BeatNotes {
            notes: distinct,
            is_part: false,
            is_struck: false,
            is_broken: false,
            lowest,
            sounding: None,
            primary: vec![],
            far: None,
            staying: None,
            ornaments: vec![],
            essential: vec![],
            leans: vec![],
            rising: vec![],
            unresolved: vec![],
            steps: vec![],
            unconvincing: vec![],
            onward: vec![],
            successions: vec![],
            later: vec![],
            before: vec![],
        }
    }

    /// The notes given, with those of `ornaments` sounding only as passing or neighbour notes: for tests.
    pub fn with_ornaments(notes: &[Tpc], ornaments: &[Tpc]) -> BeatNotes {
        BeatNotes { ornaments: ornaments.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    /// The notes given, with those of `rising` each time moving on up by step: for tests.
    pub fn with_rising(notes: &[Tpc], rising: &[Tpc]) -> BeatNotes {
        BeatNotes { rising: rising.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    /// The notes given, with those of `unresolved` heard to go on, but not down by step: for tests.
    pub fn with_unresolved(notes: &[Tpc], unresolved: &[Tpc]) -> BeatNotes {
        BeatNotes { unresolved: unresolved.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    /// The notes given, with those of `unconvincing` strong and not moving on by step: for tests.
    pub fn with_unconvincing(notes: &[Tpc], unconvincing: &[Tpc]) -> BeatNotes {
        BeatNotes { unconvincing: unconvincing.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    /// The notes given, with those of `successions` sounding only one after the other, by step: for tests.
    pub fn with_successions(notes: &[Tpc], successions: &[(Tpc, Tpc)]) -> BeatNotes {
        let successions = successions.iter().map(|&(a, b)| (pitch_class(a), pitch_class(b))).collect();
        BeatNotes { successions, ..BeatNotes::of_notes(notes) }
    }

    /// The notes given, with those of `before` sounding just before the beat: for tests.
    pub fn with_before(notes: &[Tpc], before: &[Tpc]) -> BeatNotes {
        BeatNotes { before: before.to_vec(), ..BeatNotes::of_notes(notes) }
    }

    /// Whether the two pitch classes sound only one after the other, a line stepping from one to the other.
    fn are_successive(&self, a: u8, b: u8) -> bool {
        self.successions.contains(&(a, b)) || self.successions.contains(&(b, a))
    }

    fn is_ornament(&self, pc: u8) -> bool {
        self.ornaments.iter().any(|&note| pitch_class(note) == pc)
    }

    fn is_rising(&self, pc: u8) -> bool {
        self.rising.iter().any(|&note| pitch_class(note) == pc)
    }
}

/// The notes sounding in the slices, one spelling for each pitch class, in the order first heard.
fn sounding(slices: &[Slice]) -> Vec<Tpc> {
    let mut notes: Vec<Tpc> = Vec::new();
    for note in slices.iter().flat_map(|slice| &slice.notes) {
        if !notes.iter().any(|&seen| pitch_class(seen) == pitch_class(note.tpc)) {
            notes.push(note.tpc);
        }
    }
    notes
}

/// Which stretch around a moment its readings are compared on (`chord_window`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extent {
    /// The moment's beat.
    Beat,
    /// The part of the beat in which the moment falls, since no one chord takes in the beat's notes.
    Part,
    /// The part of the beat in which the moment falls, since it is struck as a chord of its own.
    Struck,
    /// The half bar or bar around the beat, over which a chord is broken up.
    Broken,
}

/// The slices whose notes a moment's readings are compared on, and which stretch they are: the part of the moment's beat
/// that holds a chord of its own (`part_with_its_own_chord`), or the half bar or bar around the beat over which a chord is
/// broken up (`broken_chord_window`), or else the beat.
fn chord_window(slices: &[Slice], now: usize) -> (Unit, Extent) {
    let beat = unit(slices, now, BEAT_LEVEL);
    if let Some(part) = part_with_its_own_chord(slices, now, beat) {
        return part;
    }
    match broken_chord_window(slices, now, beat) {
        Some(wider) => (wider, Extent::Broken),
        None => (beat, Extent::Beat),
    }
}

/// The part of the beat, half of it or a third, in which slice `now` falls, where the beat holds more than one
/// chord. A chord that changes on a weak part of a beat is heard only "if there is no good alternative" (Temperley
/// 2001, p. 150): where no one chord takes in the beat's notes apart from its passing and neighbour notes
/// (`is_ornament`), and the notes of the part itself make up a complete chord, since tones that could be ornamental one
/// by one are heard "as a harmony" when three or more of them sound together (p. 161). A six-four is no such chord:
/// its harmonic function is weak, and it usually passes on a weak beat between two others (Kostka, Payne and Almén,
/// pp. 133, 137). Where one chord could take in the beat's notes so, the part still holds a chord of its own where it is struck
/// as one over another bass note than the other part's chord (`is_struck_over_its_own_bass`).
fn part_with_its_own_chord(slices: &[Slice], now: usize, beat: Unit) -> Option<(Unit, Extent)> {
    let part = unit(slices, now, BEAT_LEVEL - 1);
    if part.window() == beat.window() {
        return None;
    }
    let notes = sounding(&slices[beat.onset..beat.end]);
    let essential: Vec<Tpc> =
        notes.into_iter().filter(|&note| !is_ornament(slices, beat.window(), note)).collect();
    if !states_a_chord(slices, part) {
        None
    } else if !is_within_one_chord(&essential) {
        Some((part, Extent::Part))
    } else {
        is_struck_over_its_own_bass(slices, part, beat).then_some((part, Extent::Struck))
    }
}

/// Whether the notes of the unit make up a complete chord, other than a six-four.
fn states_a_chord(slices: &[Slice], unit: Unit) -> bool {
    let notes = sounding(&slices[unit.onset..unit.end]);
    let bass = slices[unit.onset].bass().map(|note| note.tpc);
    is_within_one_chord(&notes)
        && holds_a_triad(&notes)
        && !bass.is_some_and(|bass| is_six_four(&notes, bass))
}

/// Whether three or more notes are struck together as the part of the beat begins, over another bass note than that of the
/// beat's first part, or, for the first part, of the one after it, which states a chord too (`states_a_chord`). A note that
/// moves by step over a held bass is only figuration (Aldwell, Schachter and Cadwallader 2019, p. 366), while three or more
/// ornamental notes together tend to be heard "as a harmony" (Temperley 2001, p. 161).
fn is_struck_over_its_own_bass(slices: &[Slice], part: Unit, beat: Unit) -> bool {
    let other = if part.onset == beat.onset { part.end } else { beat.onset };
    if other >= beat.end {
        return false;
    }
    let bass = |at: usize| slices[at].bass().map(|bass| pitch_class(bass.tpc));
    let struck = slices[part.onset].notes.iter().filter(|note| note.attacked).count();
    struck >= 3
        && bass(part.onset) != bass(other)
        && states_a_chord(slices, unit(slices, other, BEAT_LEVEL - 1))
}

/// The metrical unit above the beat, over which its chord is broken up: "because our ear and memory can group the tones into
/// a unit, we still hear a chord" where they come "one after the other" (Aldwell, Schachter and Cadwallader 2019, p. 7).
/// Listeners "prefer chord-spans that start on strong beats" (Temperley 2001, p. 151), so the unit is the half bar where the bar has an
/// even number of beats and more than two, else the bar. No more than two notes are struck together in the beat, one chord
/// takes in all the unit's notes, and no complete triad is struck at once in it after the beat, which would be a chord of its
/// own. Where the beat's notes already hold a triad, the unit's notes must hold no other major or minor one, since the two may
/// be two chords one after the other, such as I and vi, whose notes together make up a seventh chord.
fn broken_chord_window(slices: &[Slice], now: usize, beat: Unit) -> Option<Unit> {
    let wider = unit(slices, now, BEAT_LEVEL + 1);
    if wider.window() == beat.window() {
        return None;
    }
    let struck =
        |slice: &Slice| slice.notes.iter().filter(|n| n.attacked).map(|n| n.tpc).collect::<Vec<Tpc>>();
    let is_broken = slices[beat.onset..beat.end].iter().all(|slice| struck(slice).len() <= 2);
    let changes = slices[beat.end..wider.end].iter().any(|slice| holds_a_triad(&struck(slice)));
    let notes = sounding(&slices[wider.onset..wider.end]);
    let is_one_chord = is_within_one_chord(&notes)
        && (!holds_a_triad(&sounding(&slices[beat.onset..beat.end])) || consonant_triads(&notes) < 2);
    (is_broken && !changes && is_one_chord).then_some(wider)
}

/// The chords of a quality on each of the twelve pitch classes, each as a bit set of the pitch classes of its members.
fn chords_of(quality: Quality) -> impl Iterator<Item = u16> {
    (0..12).map(move |root| {
        Chord::new(root, quality).members().fold(0, |set, note| set | 1 << pitch_class(note))
    })
}

fn pitch_classes(notes: &[Tpc]) -> u16 {
    notes.iter().fold(0, |set, &note| set | 1 << pitch_class(note))
}

/// Whether one chord takes in every note.
fn is_within_one_chord(notes: &[Tpc]) -> bool {
    let sounding = pitch_classes(notes);
    QUALITIES.iter().any(|&quality| chords_of(quality).any(|chord| sounding & !chord == 0))
}

/// The major, minor, diminished and augmented triads, each as a bit set of the pitch classes of its members.
fn triads() -> impl Iterator<Item = u16> {
    [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented].into_iter().flat_map(chords_of)
}

/// Whether every member of some triad is among the notes.
fn holds_a_triad(notes: &[Tpc]) -> bool {
    let sounding = pitch_classes(notes);
    triads().any(|triad| triad & !sounding == 0)
}

/// How many major and minor triads have every member among the notes.
fn consonant_triads(notes: &[Tpc]) -> usize {
    let sounding = pitch_classes(notes);
    let triads = [Quality::Major, Quality::Minor].into_iter().flat_map(chords_of);
    triads.filter(|triad| triad & !sounding == 0).count()
}

/// The notes left without `ornaments`, the passing and neighbour notes, where there are some and the notes left make up
/// exactly a triad; else none. A major or minor six-four over `lowest`, the lowest note at the beat's onset, does not count,
/// because of "the instability of the six-four" (Kostka, Payne and Almén 2023, p. 133).
fn essential_triad(notes: &[Tpc], ornaments: &[Tpc], lowest: Option<Tpc>) -> Vec<Tpc> {
    let decorating = pitch_classes(ornaments);
    let left: Vec<Tpc> =
        notes.iter().copied().filter(|&note| decorating & 1 << pitch_class(note) == 0).collect();
    let is_a_triad = triads().any(|triad| triad == pitch_classes(&left));
    let is_unstable = lowest.is_some_and(|bass| is_six_four(&left, bass));
    if decorating != 0 && is_a_triad && !is_unstable { left } else { vec![] }
}

/// Whether the notes make up a major or minor triad over its fifth, `bass`.
fn is_six_four(notes: &[Tpc], bass: Tpc) -> bool {
    let triad = |quality| pitch_classes(&Chord::new(bass - 1, quality).members().collect::<Vec<_>>());
    [Quality::Major, Quality::Minor].into_iter().any(|quality| pitch_classes(notes) == triad(quality))
}

/// Whether the pitch class of `note` sounds in the beat `slices[beat.0..beat.1]` only as a passing or neighbour note,
/// the kind of ornament that "the ornamental dissonance rule" prefers (Temperley 2001, p. 154): it does not sound at
/// the beat's onset and is not held onto a later one, so that it is metrically weak, and each time it is struck in the beat it is reached by step from
/// the note before it in its line and followed in its line by a note a step away, among the slices heard.
fn is_ornament(slices: &[Slice], (onset, end): (usize, usize), note: Tpc) -> bool {
    let pc = pitch_class(note);
    if slices[onset].notes.iter().any(|n| pitch_class(n.tpc) == pc) {
        return false;
    }
    let is_step = |a: i32, b: i32| (1..=2).contains(&(a - b).abs());
    let mut struck = false;
    for at in onset..end {
        for n in slices[at].notes.iter().filter(|n| n.attacked && pitch_class(n.tpc) == pc) {
            struck = true;
            if is_held_onto_a_beat(slices, at, n) {
                return false;
            }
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

/// Whether the note struck in slice `at` is held onto a later beat. Struck off the beat, it is then a syncopation, which has a
/// rhythmic accent of its own, "because the beginning of a note is heard as stronger than its continuation" (Aldwell,
/// Schachter and Cadwallader 2019, p. 39), and is no weak note.
fn is_held_onto_a_beat(slices: &[Slice], at: usize, note: &SliceNote) -> bool {
    let is_held = |slice: &&Slice| {
        slice.notes.iter().any(|n| !n.attacked && n.midi == note.midi && is_same_line(n, note))
    };
    let mut after = slices[at + 1..].iter().take_while(is_held);
    slices[at].is_held_over(BEAT_LEVEL)
        || after.any(|slice| slice.metric_level >= BEAT_LEVEL || slice.is_held_over(BEAT_LEVEL))
}

/// The bass note that sounds, held or struck again, from the slice before the beat to the beat's end, if one does.
fn staying_bass(slices: &[Slice], beat: Unit) -> Option<Tpc> {
    let (onset, end) = beat.window();
    let before = if beat.is_held_into { onset } else { onset.checked_sub(1)? };
    let bass = slices[onset].bass()?;
    let stays = |slice: &Slice| slice.bass().is_some_and(|other| other.midi == bass.midi);
    slices[before..end].iter().all(stays).then_some(bass.tpc)
}

/// Whether every note of the pitch class of `note` that sounds in the beat `slices[beat.0..beat.1]` is followed at once in
/// its line by a note a step higher, among the slices heard.
fn moves_up_by_step(slices: &[Slice], beat: (usize, usize), note: Tpc) -> bool {
    departures(slices, beat, note).iter().all(|departure| departure.is_some_and(|by| (1..=2).contains(&by)))
}

/// How a line goes on from a note (`goings_on`).
struct Going<'s> {
    /// The slice in which the beat last sounds the note.
    from: usize,
    /// The slice in which the line first sounds another pitch, and that note.
    at: usize,
    to: &'s SliceNote,
    /// By how many semitones the line moves.
    by: i32,
}

/// How the pitch class of `note` goes on after the beat `slices[beat.0..beat.1]` last sounds it, in each line that sounds it
/// there: to the first other pitch in the line, the nearest where it sounds several, among the slices heard. A line that is
/// not heard to go on is left out.
fn goings_on(slices: &[Slice], (onset, end): (usize, usize), note: Tpc) -> Vec<Going<'_>> {
    let is_note = |n: &&SliceNote| pitch_class(n.tpc) == pitch_class(note);
    let Some(from) = (onset..end).rev().find(|&at| slices[at].notes.iter().any(|n| is_note(&n))) else {
        return vec![];
    };
    let goes_on = |n: &SliceNote| {
        (from + 1..slices.len()).find_map(|at| {
            let line = slices[at].notes.iter().filter(|other| is_same_line(other, n));
            let to = line.min_by_key(|other| (other.midi - n.midi).abs())?;
            (to.midi != n.midi).then_some(Going { from, at, to, by: to.midi - n.midi })
        })
    };
    slices[from].notes.iter().filter(is_note).filter_map(goes_on).collect()
}

/// Whether the pitch class of `note` is heard to go on after the beat last sounds it, and in none of the lines that sound
/// it there down by step (`goings_on`). A line that is not heard to go on tells nothing, so at least one must be.
fn goes_on_but_not_down(slices: &[Slice], beat: (usize, usize), note: Tpc) -> bool {
    let goings = goings_on(slices, beat, note);
    !goings.is_empty() && !goings.iter().any(|going| (-2..=-1).contains(&going.by))
}

/// The steps by which the pitch class of `note` moves on, in the lines that last sound it in the beat
/// `slices[beat.0..beat.1]` (`goings_on`), as a suspension or an appoggiatura does: accented, so that it sounds at the
/// beat's onset (Kostka, Payne and Almén 2023, pp. 195, 205), and to a note that does not sound in the beat, since "the note of resolution should not be present anywhere in the texture when a suspension occurs" (p. 196),
/// over the same bass note, in any octave, and on no stronger beat than the one the beat
/// begins on (Aldwell, Schachter and Cadwallader 2019, pp. 184, 342).
fn steps_on(slices: &[Slice], unit: Unit, note: Tpc) -> Vec<StepOn> {
    let beat = unit.window();
    let sounding_in_beat = pitch_classes(&sounding(&slices[beat.0..beat.1]));
    let is_accented = slices[beat.0].notes.iter().any(|n| pitch_class(n.tpc) == pitch_class(note));
    let bass = |at: usize| slices[at].bass().map(|bass| bass.tpc);
    let is_delayed = |going: &Going| {
        is_accented
            && (1..=2).contains(&going.by.abs())
            && sounding_in_beat & 1 << pitch_class(going.to.tpc) == 0
            && bass(going.at) == bass(going.from)
            && slices[going.at].metric_level <= unit.level
    };
    let step = |going: Going| StepOn {
        note,
        to: pitch_class(going.to.tpc),
        sounding: pitch_classes(&sounding(&slices[going.at..=going.at])),
    };
    goings_on(slices, beat, note).into_iter().filter(is_delayed).map(step).collect()
}

/// The steps by which the pitch class of `note` moves on, in the lines that last sound it in the beat
/// `slices[beat.0..beat.1]` (`goings_on`), down by a semitone or a tone, or up by a semitone: an appoggiatura resolves
/// "almost always down unless the accented neighbor happens to be a leading tone" (Aldwell, Schachter and Cadwallader 2019,
/// p. 376).
fn leans_on(slices: &[Slice], beat: (usize, usize), note: Tpc) -> Vec<Lean> {
    goings_on(slices, beat, note)
        .into_iter()
        .filter(|going| matches!(going.by, -2 | -1 | 1))
        .map(|going| Lean { note, to: pitch_class(going.to.tpc), is_up: going.by > 0 })
        .collect()
}

/// Whether the pitch class of `note` would be unconvincing as a nonchord tone in the beat `slices[beat.0..beat.1]`, by
/// both parts of "the ornamental dissonance rule" (Temperley 2001, p. 154): it sounds at the beat's onset, so that it is
/// metrically strong, and not each note of it that sounds in the beat is followed at once in its line by a note a step
/// away, among the slices heard.
fn is_unconvincing(slices: &[Slice], beat: (usize, usize), note: Tpc) -> bool {
    let is_strong = slices[beat.0].notes.iter().any(|n| pitch_class(n.tpc) == pitch_class(note));
    let steps = |departure: &Option<i32>| departure.is_some_and(|by| (1..=2).contains(&by.abs()));
    is_strong && !departures(slices, beat, note).iter().all(steps)
}

/// The pitch classes to which the pitch class of `note` moves on, as a bit set, where each note of it that sounds in the beat
/// `slices[beat.0..beat.1]` is followed at once in its line by a note a step away, among the slices heard.
fn onward(slices: &[Slice], beat: (usize, usize), note: Tpc) -> Option<u16> {
    let step = |departure: Option<i32>| {
        let by = departure.filter(|by| (1..=2).contains(&by.abs()))?;
        Some(1 << (i32::from(pitch_class(note)) + by).rem_euclid(12))
    };
    departures(slices, beat, note).into_iter().map(step).try_fold(0, |set, to| Some(set | to?))
}

/// The pairs of pitch classes, among the notes from slice `onset` to the end of `slices`, of which no slice sounds both
/// and one line moves straight from the first to the second by step.
fn successions(slices: &[Slice], onset: usize) -> Vec<(u8, u8)> {
    let together = |a: u8, b: u8| {
        let sounds = |slice: &Slice, pc: u8| slice.notes.iter().any(|n| pitch_class(n.tpc) == pc);
        slices[onset..].iter().any(|slice| sounds(slice, a) && sounds(slice, b))
    };
    let mut found: Vec<(u8, u8)> = Vec::new();
    for at in onset..slices.len() {
        for note in slices[at].notes.iter().filter(|n| at == onset || n.attacked) {
            let Adjacent::Note { slice, index } = next_in_line(slices, at, note, f64::INFINITY) else {
                continue;
            };
            let next = &slices[slice].notes[index];
            let pair = (pitch_class(note.tpc), pitch_class(next.tpc));
            let is_step = (1..=2).contains(&(next.midi - note.midi).abs());
            if is_step && !found.contains(&pair) && !together(pair.0, pair.1) {
                found.push(pair);
            }
        }
    }
    found
}

/// How each note of the pitch class of `note` that sounds in the beat `slices[beat.0..beat.1]` moves on: by how many
/// semitones to the note that follows it at once in its line; none where its line rests or it has not moved on in the
/// slices heard.
fn departures(slices: &[Slice], (onset, end): (usize, usize), note: Tpc) -> Vec<Option<i32>> {
    let pc = pitch_class(note);
    let sounding = (onset..end).flat_map(|at| slices[at].notes.iter().map(move |n| (at, n)));
    sounding
        .filter(|&(at, n)| pitch_class(n.tpc) == pc && (at == onset || n.attacked))
        .map(|(at, n)| match next_in_line(slices, at, n, f64::INFINITY) {
            Adjacent::Note { slice, index } => Some(slices[slice].notes[index].midi - n.midi),
            Adjacent::Silence | Adjacent::Beyond => None,
        })
        .collect()
}

/// What a moment's readings are compared on: the notes of its beat, the fit of each key to the music heard, and the
/// six-fours at the moment that stand in a recognised use.
#[derive(Clone)]
pub struct Moment {
    pub notes: BeatNotes,
    /// The notes round the moment, over the stretches its chord may last.
    pub spans: Spans,
    pub keys: KeyFits,
    pub six_fours: SixFours,
    /// The chord heard on both sides of the moment, if one is that the moment may only decorate.
    pub returning: Option<Returning>,
    /// The dominant, or the tonic that a cadence brings, if it is heard to go on over its root in the bass.
    pub over_its_root: Option<OverItsRoot>,
}

impl Moment {
    /// What the readings of the moment heard are compared on, once the listener has gone back from the cadences heard (`look_back`),
    /// found once for those who ask for it together.
    pub fn of(heard: &Heard, config: &OfferConfig) -> Arc<Moment> {
        let find = || {
            if config.keeps_keys {
                let unkept = Moment::of(heard, &config.unkept());
                return match kept_key(heard, config) {
                    None => unkept,
                    kept => {
                        let keys = KeyFits { kept, ..unkept.keys.clone() };
                        Arc::new(Moment { keys, ..(*unkept).clone() })
                    }
                };
            }
            let alone = Moment::alone(heard);
            let leading = leading(heard, &alone.keys, config);
            let returning = returning_around(heard, config);
            let over_its_root = goes_on_over_root(heard, config);
            match leading.is_empty() && returning.is_none() && over_its_root.is_none() {
                true => alone,
                false => {
                    let keys = KeyFits { leading, ..alone.keys.clone() };
                    Arc::new(Moment { keys, returning, over_its_root, ..(*alone).clone() })
                }
            }
        };
        heard.shared_pools().moments_looked_back.get_or_build((heard.identity(), config.offers()), find)
    }

    /// What `of` returns, but before the listener goes back from any cadence.
    pub fn alone(heard: &Heard) -> Arc<Moment> {
        crate::engine::unscored::touched("key fit");
        let find = || Moment {
            notes: BeatNotes::of(heard),
            spans: Spans::of(heard.slices(), heard.now()),
            keys: KeyFits::of(heard),
            six_fours: SixFours::at(heard.slices(), heard.now()),
            returning: None,
            over_its_root: None,
        };
        heard.shared_pools().moments.get_or_build(heard.identity(), || Arc::new(find()))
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

pub(super) fn key_index(tonic: u8, mode: Mode) -> usize {
    usize::from(tonic) * 2 + usize::from(mode == Mode::Minor)
}

/// The closes heard in the keys up to a moment.
pub type Closes = closes::Closes<KEYS>;

/// The name of the key with index `key`, its tonic spelled as close as can be on the line of fifths to `near`.
fn key_name(key: usize, near: Tpc) -> String {
    let same = (near - 6..=near + 5).find(|&tonic| usize::from(pitch_class(tonic)) == key / 2);
    let mode = if key % 2 == 1 { Mode::Minor } else { Mode::Major };
    Key::new(same.expect("twelve fifths hold every pitch class"), mode).name()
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

/// What is heard in a segment.
#[derive(Clone, Default)]
pub struct Segment {
    /// The pitch classes present, as a bit set.
    present: u16,
    /// The chords that come in, in order (`chords::heard`).
    chords: Vec<HeardChord>,
    /// The tonics, by pitch class as a bit set, whose minor tonic triad sounds with the third raised
    /// (`HeardChord::is_raised_at`).
    raised: u16,
}

impl Segment {
    /// Whether every note heard in the segment belongs to `chord`: only then does a chord heard before it go on there.
    fn is_within(&self, chord: Chord) -> bool {
        let members = chord.members().fold(0u16, |set, note| set | 1 << pitch_class(note));
        self.present != 0 && self.present & !members == 0
    }

    /// The pitch classes present, with the raised third in the triad on `tonic`, if it sounds so, taken for the minor third.
    fn with_minor_third(&self, tonic: usize) -> u16 {
        let third = |semitones: usize| 1u16 << ((tonic + semitones) % 12);
        if self.raised & 1 << tonic == 0 { self.present } else { self.present & !third(4) | third(3) }
    }
}

/// The segments of the music heard, each with its first slice.
fn segments_of(slices: &[Slice], chords: &[HeardChord]) -> Vec<(usize, Segment)> {
    let mut segments: Vec<(usize, Segment)> = Vec::new();
    let mut coming = chords.iter().peekable();
    for (index, slice) in slices.iter().enumerate() {
        if index == 0 || slice.measure != slices[index - 1].measure || slice.metric_level > BEAT_LEVEL {
            segments.push((index, Segment::default()));
        }
        let (_, segment) = segments.last_mut().expect("a segment");
        for note in &slice.notes {
            segment.present |= 1 << pitch_class(note.tpc);
        }
        while let Some(heard) = coming.next_if(|heard| heard.slice == index) {
            segment.chords.push(*heard);
        }
        // The one that sounds came in last, or before those that came in at this slice.
        let begun = chords.len() - coming.len();
        for heard in chords[..begun].iter().rev().take(2).filter(|heard| heard.is_raised_at(index)) {
            segment.raised |= 1 << pitch_class(heard.chord.root);
        }
    }
    segments
}

/// For each key, the log probability that it generates what is heard in the segment. In a minor key the raised third of the
/// tonic triad stands for the third degree, as another version of it, and its profile counts it so: "the raised 3̂ is the
/// only scale degree that can be borrowed in a minor key", and I is still the tonic (Kostka, Payne and Almén 2023, p. 357).
fn generated(segment: &Segment) -> [f64; KEYS] {
    let terms = &*PROFILE_LOGS;
    std::array::from_fn(|key| {
        let present = if key % 2 == 1 { segment.with_minor_third(key / 2) } else { segment.present };
        let notes: f64 = (0..12)
            .map(|pc| {
                let (is, is_not) = terms[key][pc];
                if present & (1 << pc) != 0 { is } else { is_not }
            })
            .sum();
        segment.chords.iter().fold(notes, |sum, chord| sum + chords::log_weight(chord, key))
    })
}

/// The log probabilities of staying in a key from one segment to the next, and of moving to a given other key.
fn moves() -> (f64, f64) {
    (STAY.ln(), ((1.0 - STAY) / (KEYS - 1) as f64).ln())
}

/// The terms of the key model of `KEY_FIT` (`KeyFits`), by which a history that names a key at every slice can be weighed.
pub struct KeyTerms {
    /// By the last slice of each segment, how likely each key makes what is heard in it, as a log probability.
    generated: FastHashMap<usize, [f64; KEYS]>,
}

impl KeyTerms {
    pub fn of(slices: &[Slice]) -> KeyTerms {
        crate::engine::unscored::touched("key terms");
        let segments = segments_of(slices, &chords::heard(slices));
        let ends = segments.iter().skip(1).map(|(first, _)| first - 1).chain(slices.len().checked_sub(1));
        KeyTerms {
            generated: ends.zip(&segments).map(|(end, (_, segment))| (end, generated(segment))).collect(),
        }
    }

    /// The log probability that a history holding `key` at slice `at` gains there: where a segment ends, that of what is
    /// heard in it and of staying in the key.
    pub fn at(&self, at: usize, key: Key) -> f64 {
        let index = key_index(pitch_class(key.tonic), key.mode);
        self.generated.get(&at).map_or(0.0, |by_key| by_key[index] + moves().0)
    }

    /// What a change of key adds: moving to the new key in place of staying.
    pub fn change() -> f64 {
        let (stay, change) = moves();
        change - stay
    }
}

/// For each key, the log probability of the likeliest analysis of the music heard, segment by segment, that puts that
/// key at the moment's segment (Temperley 2007, pp. 83–89): a segment is "the shortest metrical unit that was greater
/// than 1 second" (p. 84), taken here, with no tempo given, as the unit above the beat: the half bar where a bar has
/// an even number of beats and more than two (above `BEAT_LEVEL`), else the bar. A key generates the pitch classes
/// present in a segment with the probabilities of its profile (eq. 6.3), and each chord that comes in with a weight by its
/// steps from the tonic (`chords::log_weight`), and stays from one segment to the next with probability `STAY`. The
/// analysis takes in the segments heard up to the report point, the last only so far.
#[derive(Clone)]
pub struct KeyFits {
    fits: [f64; KEYS],
    /// For each key, the log probability that it generates what is heard in the moment's segment and its two neighbours, by
    /// which a key visited briefly is heard as a key (`cost`).
    around: [f64; KEYS],
    /// The main key: the one that the likeliest analysis of the music heard gives the first segment (`cost`).
    main: usize,
    /// The key the music last closed in (`closes::Closes::last`; `cost`).
    closed_in: Option<usize>,
    /// For each key, the closely related key just before which it comes, since the music last closed in it
    /// (`closes::displaced`).
    closed: [Option<usize>; KEYS],
    /// For each such key, the third degree that told the mode of the close, where its tonic arrived without its third
    /// (`closes::Closes::third_before`).
    third_before: [Option<Tpc>; KEYS],
    /// For each key, the closely related key just before which it comes, since the music is resolving into it
    /// (`resolution::resolving`).
    resolving: [Option<usize>; KEYS],
    /// The stretches in which the moment lies that lead to a cadence heard since (`look_back`). Nothing speaks against their keys,
    /// which come before every other.
    leading: Vec<LookBack>,
    /// The key in which the moment was first heard, where it keeps that key whatever comes later (`offered::kept_key`).
    kept: Option<KeptKey>,
    segments: (usize, usize),
    /// The chords that come in in the moment's segment; where none does, the last before it, if every note heard in
    /// the segment belongs to it.
    chords: Vec<HeardChord>,
    /// The pitch class of the tonic whose minor tonic triad sounds at the moment with the third raised, if any.
    raised: Option<u8>,
}

impl KeyFits {
    pub fn of(heard: &Heard) -> KeyFits {
        crate::engine::unscored::touched("key fit");
        let slices = heard.slices();
        let segments = SegmentsHeard::shared(heard);
        let now = heard.now();
        let find = || Arc::new(Closes::of(&slices[..=now]));
        let closes = heard.shared_pools().closes.get_or_build((heard.music().0, now), find);
        KeyFits::at(slices, (&segments, &closes), (now, phrase_end(heard)))
    }

    #[cfg(test)]
    fn of_slices(slices: &[Slice], now: usize, end: usize) -> KeyFits {
        KeyFits::at(slices, (&SegmentsHeard::of(slices), &Closes::of(&slices[..=now])), (now, end))
    }

    /// The fits given the slices heard, their segments and the closes up to the moment, the moment's slice being `now` and the last of its phrase `end`.
    fn at(
        slices: &[Slice],
        (heard, closes): (&SegmentsHeard, &Closes),
        (now, end): (usize, usize),
    ) -> KeyFits {
        let SegmentsHeard { chords, firsts, segments, likelihoods } = heard;
        let at = firsts.partition_point(|first| *first <= now) - 1;
        let mut keys = KeyFits::at_segment(segments, likelihoods, at);
        if keys.chords.is_empty() {
            let last = segments[..at].iter().rev().find_map(|s| s.chords.last()).copied();
            keys.chords = last.filter(|last| segments[at].is_within(last.chord)).into_iter().collect();
        }
        let raised = chords.iter().find(|heard| heard.is_raised_at(now));
        keys.raised = raised.map(|heard| pitch_class(heard.chord.root));
        keys.closed_in = closes.last();
        keys.closed = closes::displaced(closes, &keys.fits);
        keys.third_before =
            std::array::from_fn(|key| closes.third_before(key).filter(|_| keys.closed[key].is_some()));
        let is_before = |a: usize, b: usize| keys.compare(a, b).is_lt();
        keys.resolving = resolution::resolving(slices, (now, end), chords, is_before);
        keys
    }

    /// The fits given what is heard in each segment and how likely each key makes it, the moment's segment being `at`.
    fn at_segment(segments: &[Segment], likelihoods: &Likelihoods, at: usize) -> KeyFits {
        let Likelihoods { heard, forward, ahead } = likelihoods;
        let around = &heard[at.saturating_sub(1)..segments.len().min(at + 2)];
        let opening = |key: usize| heard[0][key] + ahead[0][key];
        KeyFits {
            fits: std::array::from_fn(|key| forward[at][key] + ahead[at][key]),
            around: std::array::from_fn(|key| around.iter().map(|fits| fits[key]).sum()),
            main: (0..KEYS).max_by(|&a, &b| opening(a).total_cmp(&opening(b))).expect("some keys"),
            closed_in: None,
            closed: [None; KEYS],
            third_before: [None; KEYS],
            resolving: [None; KEYS],
            leading: vec![],
            kept: None,
            segments: (at + 1, segments.len()),
            chords: segments[at].chords.clone(),
            raised: None,
        }
    }

    /// The cadence to which the moment leads in the key, the first heard, if any.
    fn leads_to(&self, key: usize) -> Option<&LookBack> {
        self.leading.iter().find(|stretch| stretch.key == key)
    }

    /// Whether the moment keeps the key, in which it was first heard (`kept_key`).
    fn keeps(&self, key: usize) -> bool {
        self.kept.is_some_and(|kept| kept.key == key)
    }

    /// Which of two keys comes first: the one that the moment keeps, or else the one in which it leads to a cadence, or else the
    /// one that `compare_by_fit` puts first.
    fn compare(&self, a: usize, b: usize) -> std::cmp::Ordering {
        let given = |key: usize| (self.keeps(key), self.leads_to(key).is_some());
        given(b).cmp(&given(a)).then_with(|| self.compare_by_fit(a, b))
    }

    /// Which of two keys comes first: the likelier, but a key into which the music is resolving, or else in which it last
    /// closed, just before the key it displaces.
    fn compare_by_fit(&self, a: usize, b: usize) -> std::cmp::Ordering {
        let (a, b) = (self.place(a), self.place(b));
        b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2)))
    }

    /// Where a key comes: at the place of the key it displaces, whose fit this gives, and there before it.
    fn place(&self, key: usize) -> (f64, bool, bool) {
        let closing = |key: usize| (self.fits[self.closed[key].unwrap_or(key)], self.closed[key].is_none());
        let (fit, is_likelier) = closing(self.resolving[key].unwrap_or(key));
        (fit, is_likelier, self.resolving[key].is_none())
    }

    /// What speaks against the key: nothing where the moment keeps it or leads to a cadence in it, and else what `shortfall_by_fit` gives.
    fn shortfall(&self, key: usize) -> f64 {
        if self.keeps(key) || self.leads_to(key).is_some() { 0.0 } else { self.shortfall_by_fit(key) }
    }

    /// How much less likely the key makes the music heard than the likeliest key, as a difference of
    /// natural logarithms; for a key that comes just before another, how much less likely that other one does. A key that falls
    /// short by more than one change of key is one that the music goes to and comes back from. Hearing the moment in it asks the
    /// listener to accept the change into it, and the change back, which comes later, isn't counted.
    fn shortfall_by_fit(&self, key: usize) -> f64 {
        let short = self.fits.iter().copied().fold(f64::NEG_INFINITY, f64::max) - self.place(key).0;
        let change = -KeyTerms::change();
        if short > change { (short - change).max(change) } else { short }
    }

    /// Whether the key comes before every other by its fit.
    fn is_first_by_fit(&self, key: usize) -> bool {
        (0..KEYS).all(|other| other == key || self.compare_by_fit(key, other).is_lt())
    }

    /// The cadence to which the key of a reading owes its place, as a finding tells it: the one to which the moment leads in the
    /// key, where by its fit the key wouldn't come first and the moment doesn't keep it anyway.
    pub fn cadence_ahead(&self, label: &Label) -> Option<ArrivalAhead> {
        let key = key_index(pitch_class(label.key.tonic), label.key.mode);
        let owed = self.leads_to(key).filter(|_| !self.is_first_by_fit(key) && !self.keeps(key));
        owed.map(|stretch| stretch.told(label.key.tonic))
    }

    /// Whether the moment keeps the key in which it was first heard.
    pub fn keeps_key(&self) -> bool {
        self.kept.is_some()
    }

    /// The slice of the tonic that showed the key of a reading as the moment was first heard, where the moment keeps it.
    pub fn kept_by(&self, label: &Label) -> Option<WhyKept> {
        let key = key_index(pitch_class(label.key.tonic), label.key.mode);
        self.kept.filter(|kept| kept.key == key).map(|kept| kept.why)
    }

    /// The key that fits the music best (`compare_by_fit`). A cadence to which the moment leads doesn't change it, so that it
    /// changes only what speaks against keys, not what speaks against chords.
    fn likeliest(&self) -> usize {
        (0..KEYS).min_by(|&a, &b| self.compare_by_fit(a, b)).expect("some keys")
    }

    /// How many steps the chord of a reading lies from the tonic of the key with index `key` (`chords::steps_in`): none for
    /// the tonic triad of a minor key that sounds at the moment with the third raised, unless the reading hears it as applied.
    fn steps_in(&self, label: &Label, key: usize) -> u32 {
        if self.is_raised_tonic(label, key) { 0 } else { chords::steps_in(label.chord(), key) }
    }

    /// How many steps the chord of a reading lies from the tonic of its own key (`chords::steps_of`), likewise.
    fn steps_of(&self, label: &Label) -> u32 {
        let key = key_index(pitch_class(label.key.tonic), label.key.mode);
        if self.is_raised_tonic(label, key) { 0 } else { chords::steps_of(label) }
    }

    /// Whether the reading hears as a tonic the tonic triad of the minor key with index `key`, sounding with the third raised.
    fn is_raised_tonic(&self, label: &Label, key: usize) -> bool {
        let root = pitch_class(label.root);
        label.tonicized.is_none_or(|goal| pitch_class(goal.tonic) == root)
            && label.quality == Quality::Major
            && self.raised == Some(root)
            && key == key_index(root, Mode::Minor)
    }

    /// The place of a key in the order (`compare`): the number of keys that come before it.
    fn rank(&self, key: usize) -> usize {
        (0..KEYS).filter(|&other| self.compare(other, key).is_lt()).count()
    }
}

/// The segments of the music heard, with what `KeyFits` reads of them whichever the moment. The moments read at the end of
/// the piece share one.
pub struct SegmentsHeard {
    chords: Vec<HeardChord>,
    /// The first slice of each segment.
    firsts: Vec<usize>,
    segments: Vec<Segment>,
    likelihoods: Likelihoods,
}

impl SegmentsHeard {
    /// The chords heard, in order (`chords::heard`).
    pub fn chords(&self) -> &[HeardChord] {
        &self.chords
    }

    /// The segments of the music heard, found once for the moments that ask for them together.
    pub fn shared(heard: &Heard) -> Arc<SegmentsHeard> {
        let find = || Arc::new(SegmentsHeard::of(heard.slices()));
        heard.shared_pools().segments.get_or_build(heard.music(), find)
    }

    fn of(slices: &[Slice]) -> SegmentsHeard {
        let chords = chords::heard(slices);
        let (firsts, segments): (Vec<usize>, Vec<Segment>) = segments_of(slices, &chords).into_iter().unzip();
        let likelihoods = Likelihoods::of(&segments);
        SegmentsHeard { chords, firsts, segments, likelihoods }
    }

    /// Where the likeliest account of the music that has `key` at slice `at` goes into that key, going back from there: the first
    /// slice of the segment, and the key before. None where it is in the key from the start of the piece.
    fn entered(&self, at: usize, key: usize) -> Option<(usize, usize)> {
        let segment = self.firsts.partition_point(|first| *first <= at) - 1;
        let (segment, before) = self.likelihoods.entered(segment, key)?;
        Some((self.firsts[segment], before))
    }
}

/// By segment, how likely each key is, as log probabilities.
struct Likelihoods {
    /// How likely the key makes what is heard in the segment.
    heard: Vec<[f64; KEYS]>,
    /// How likely the likeliest analysis up to the segment is that puts the key there.
    forward: Vec<[f64; KEYS]>,
    /// How likely the key there makes what follows.
    ahead: Vec<[f64; KEYS]>,
}

impl Likelihoods {
    fn of(segments: &[Segment]) -> Likelihoods {
        let (stay, change) = moves();
        let step = |before: &[f64; KEYS], here: &[f64; KEYS]| -> [f64; KEYS] {
            let best = before.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            std::array::from_fn(|key| here[key] + (before[key] + stay).max(best + change))
        };
        let heard: Vec<[f64; KEYS]> = segments.iter().map(generated).collect();
        let mut forward = Vec::with_capacity(heard.len());
        forward.extend(heard.first());
        for (before, here) in heard.iter().skip(1).enumerate() {
            forward.push(step(&forward[before], here));
        }
        let mut ahead = vec![[0.0; KEYS]; segments.len()];
        for index in (1..segments.len()).rev() {
            let through: [f64; KEYS] = std::array::from_fn(|key| heard[index][key] + ahead[index][key]);
            ahead[index - 1] = step(&through, &[0.0; KEYS]);
        }
        Likelihoods { heard, forward, ahead }
    }

    /// Where the likeliest account that has `key` in the segment goes into that key, and the key before it. What follows the
    /// segment has no part in it, since the account is held to the key there.
    fn entered(&self, segment: usize, key: usize) -> Option<(usize, usize)> {
        let (stay, change) = moves();
        (1..=segment).rev().find_map(|at| {
            let before = &self.forward[at - 1];
            let likeliest = (0..KEYS).max_by(|&a, &b| before[a].total_cmp(&before[b])).expect("some keys");
            (before[likeliest] + change > before[key] + stay).then_some((at, likeliest))
        })
    }
}

/// The last slice heard of the moment's phrase: the one before the next slice at which a new group is heard to begin
/// (`begins_group`), once the music heard reaches as far past it as that is judged. A chord that ends a phrase is judged by
/// what leads to it, not by what the next phrase does with it.
fn phrase_end(heard: &Heard) -> usize {
    let slices = heard.slices();
    let is_judged = |at: usize| heard.is_over() || slices[at].start + LOOK_AHEAD <= heard.end() + 1e-6;
    (heard.now() + 1..slices.len())
        .find(|&at| is_judged(at) && begins_group(slices, at))
        .map_or(heard.last(), |at| at - 1)
}

/// Finds how likely the analysis of the music heard that puts the reading's key at the moment's segment is, and where the
/// key comes among all keys: the finding and the quantity by which `KEY_FIT` decides, from the same code.
pub fn key_fit(keys: &KeyFits, label: &Label) -> Standing {
    let key = key_index(pitch_class(label.key.tonic), label.key.mode);
    let name = |other: usize| key_name(other, label.key.tonic);
    Standing {
        comparison: KEY_FIT.id,
        kind: "key_fit",
        fit: Some(keys.fits[key]),
        key_rank: Some(keys.rank(key)),
        displaces: keys.closed[key].map(name),
        third_before: keys.third_before[key].map(crate::pitch::tpc_name),
        resolves_before: keys.resolving[key].map(name),
        leads_to: keys.cadence_ahead(label),
        kept_by: keys.kept_by(label),
        segments: Some(keys.segments),
        chords: keys.chords.iter().map(|chord| chords::in_key(chord, label.key)).collect(),
        ..Standing::default()
    }
}

/// The member of the reading's seventh chord that sounds in the beat without counting as a chord tone, so that the
/// chord is only an apparent seventh chord.
#[derive(Default)]
struct ApparentMember {
    /// The root, where it sounds only as a passing or neighbour note and the seventh does not.
    root: Option<Tpc>,
    /// The seventh of a chord that is neither a dominant nor a leading-tone one, where it sounds only as a passing or
    /// neighbour note, or each time moves on up by step, or never together with the root.
    seventh: Option<Tpc>,
    /// Whether the seventh and the root sound only one after the other, a line stepping from one to the other.
    is_apart: bool,
}

fn apparent_member(notes: &BeatNotes, label: &Label) -> ApparentMember {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let [root, _, _, seventh] = members[..] else { return ApparentMember::default() };
    let sounding = |pc: u8| notes.notes.iter().copied().find(|&note| pitch_class(note) == pc);
    if notes.is_ornament(root) && !notes.is_ornament(seventh) {
        return ApparentMember { root: sounding(root), ..ApparentMember::default() };
    }
    let tonic = pitch_class(label.tonicized.unwrap_or(label.key).tonic);
    let is_nondominant = match label.quality {
        Quality::MajorSeventh | Quality::MinorSeventh | Quality::MinorMajorSeventh => true,
        Quality::HalfDiminishedSeventh => (root + 1) % 12 != tonic,
        _ => false,
    };
    let is_apart = is_nondominant && notes.are_successive(root, seventh);
    let is_decorating = is_nondominant && (notes.is_ornament(seventh) || notes.is_rising(seventh));
    ApparentMember { root: None, seventh: sounding(seventh).filter(|_| is_apart || is_decorating), is_apart }
}

/// Whether the reading's chord is a minor, major, minor-major or half-diminished seventh chord of which some member does not
/// sound in the beat, so that the notes give little reason to hear a seventh chord: "Inversions of seventh chords are
/// usually complete" (Aldwell, Schachter and Cadwallader 2019, p. 100). In root position such chords "frequently omit the
/// chordal 5th", so one that lacks only its fifth is no such chord where its seventh, a minor one, sounded just before the
/// beat; the major seventh is not among the relations by which Temperley's listener hears chord tones (2001, p. 149).
fn is_incomplete(notes: &BeatNotes, label: &Label) -> bool {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let [root, _, fifth, seventh] = members[..] else { return false };
    let has_minor_seventh = match label.quality {
        Quality::MinorSeventh | Quality::HalfDiminishedSeventh => true,
        Quality::MajorSeventh | Quality::MinorMajorSeventh => false,
        _ => return false,
    };
    let sounds = |notes: &[Tpc], pc: u8| notes.iter().any(|&note| pitch_class(note) == pc);
    let missing: Vec<u8> = members.iter().copied().filter(|&pc| !sounds(&notes.notes, pc)).collect();
    let lacks_only_its_fifth = missing == [fifth] && pitch_class(label.bass()) == root;
    let is_usual = lacks_only_its_fifth && has_minor_seventh && sounds(&notes.before, seventh);
    !missing.is_empty() && !is_usual
}

/// The seventh of the reading's minor, major or half-diminished seventh chord where it is heard to go on, but not down by
/// step: "the 7th of the chord almost always resolves down by step" (Kostka, Payne and Almén 2023, p. 219), and a triad with
/// a note added to it holds the same notes as a seventh chord (Aldwell, Schachter and Cadwallader 2019, pp. 451–452).
fn unresolved_seventh(notes: &BeatNotes, label: &Label) -> Option<Tpc> {
    if !matches!(
        label.quality,
        Quality::MinorSeventh | Quality::MajorSeventh | Quality::HalfDiminishedSeventh
    ) {
        return None;
    }
    let seventh = pitch_class(label.chord().members().nth(3)?);
    notes.unresolved.iter().copied().find(|&note| pitch_class(note) == seventh)
}

/// The notes of the beat outside the reading's chord that stand for a member of it, each with that member: the note moves on
/// to the member by step over the same bass (`steps_on`), where no note outside the chord sounds, so that it delays the
/// member as a suspension does (Kostka, Payne and Almén 2023, pp. 195–198). The beat must give reason to hear the chord
/// already, by its root or two of its members. Only one note stands so, or two over the chord's root, as in a six-four that
/// resolves to a five-three (Aldwell, Schachter and Cadwallader 2019, pp. 184, 342): where more of the notes move, or two
/// over another bass, the chord itself changes.
fn stand_ins(notes: &BeatNotes, label: &Label) -> Vec<StandIn> {
    let members: Vec<Tpc> = label.chord().members().collect();
    let (chord, beat) = (pitch_classes(&members), pitch_classes(&notes.notes));
    let is_suggested = beat & 1 << pitch_class(label.root) != 0 || (beat & chord).count_ones() >= 2;
    let is_outside = |note: Tpc| chord & 1 << pitch_class(note) == 0;
    let member_for = |note: Tpc| {
        let mut steps = notes.steps.iter().filter(|step| step.note == note && step.sounding & !chord == 0);
        steps.find_map(|step| members.iter().copied().find(|&member| pitch_class(member) == step.to))
    };
    let outside = notes.notes.iter().copied().filter(|&note| is_suggested && is_outside(note));
    let found: Vec<StandIn> = outside
        .filter_map(|note| {
            let member = crate::pitch::tpc_name(member_for(note)?);
            Some(StandIn { note: crate::pitch::tpc_name(note), member, is_sixth: false })
        })
        .collect();
    let is_over_root = notes.lowest.is_some_and(|lowest| pitch_class(lowest) == pitch_class(label.root));
    let at_most = if is_over_root { 2 } else { 1 };
    match found.len() {
        0 => substituted_sixth(notes, label).into_iter().collect(),
        several if several > at_most => vec![],
        _ => found,
    }
}

/// The sixth above the root of the reading's dominant chord, where it takes the place of the fifth: "a V or V7 chord in which the
/// 6th above the root (3̂) is used instead of the 5th of the chord" (Kostka, Payne and Almén 2023, p. 423). It holds the notes of
/// iii⁶, "but the function is clearly dominant. To analyze the cadence ... as iii6–I would certainly be an error" (p. 420). The
/// root must sound lowest and the third and the seventh sound too, since they are what makes the chord a dominant, and no note
/// outside V⁷ but the sixth: with the fourth above the root, the sixth makes a six-four. The fifth may sound before or after the
/// sixth, which then "decorates the 5th" (Aldwell, Schachter and Cadwallader 2019, pp. 334–335). V hears the seventh as a note outside
/// it, but over the same notes the sixth does for it what it does for V⁷.
fn substituted_sixth(notes: &BeatNotes, label: &Label) -> Option<StandIn> {
    let root = pitch_class(label.root);
    let is_dominant_triad =
        label.quality == Quality::Major && (root + 5) % 12 == pitch_class(label.reference_key().tonic);
    if !is_dominant_triad && label.quality != Quality::DominantSeventh {
        return None;
    }
    let above = |note: Tpc| (pitch_class(note) + 12 - root) % 12;
    let sounds = |interval: u8| notes.notes.iter().any(|&note| above(note) == interval);
    let is_over_root = notes.lowest.is_some_and(|lowest| above(lowest) == 0);
    let mut outside = notes.notes.iter().copied().filter(|&note| !matches!(above(note), 0 | 4 | 7 | 10));
    let sixth =
        outside.next().filter(|&note| matches!(above(note), 8 | 9)).filter(|_| outside.next().is_none())?;
    let fifth = label.chord().members().nth(2)?;
    (is_over_root && sounds(4) && sounds(10)).then(|| StandIn {
        note: crate::pitch::tpc_name(sixth),
        member: crate::pitch::tpc_name(fifth),
        is_sixth: true,
    })
}

/// The sixth above the tonic or the dominant in the bass, of the key or of the key a chord is applied to, that comes in later in the
/// beat, where the fifth of the triad or dominant seventh chord over that bass does not sound. Such a sixth decorates the fifth or
/// substitutes for it (Aldwell, Schachter and Cadwallader 2019, pp. 334–336), so the fifth's absence then says nothing against
/// the chord. That the sixth has to come in after the beat has begun is our inference: the bass has then been heard first as a root.
fn later_sixth(notes: &BeatNotes, label: &Label) -> Option<StandIn> {
    let is_kind = matches!(label.quality, Quality::Major | Quality::Minor | Quality::DominantSeventh);
    let root = pitch_class(label.root);
    let degree = (root + 12 - pitch_class(label.tonicized.unwrap_or(label.key).tonic)) % 12;
    let is_over_root =
        pitch_class(label.bass()) == root && notes.lowest.is_some_and(|lowest| pitch_class(lowest) == root);
    let fifth = label.chord().members().nth(2)?;
    let sounds = notes.notes.iter().any(|&note| pitch_class(note) == pitch_class(fifth));
    if !is_kind || !matches!(degree, 0 | 7) || !is_over_root || sounds {
        return None;
    }
    let is_sixth = |note: &&Tpc| matches!((pitch_class(**note) + 12 - pitch_class(fifth)) % 12, 1 | 2);
    let sixth = notes.later.iter().find(is_sixth)?;
    Some(StandIn {
        note: crate::pitch::tpc_name(*sixth),
        member: crate::pitch::tpc_name(fifth),
        is_sixth: false,
    })
}

/// Finds which notes of the beat the reading hears outside its chord: the finding and the quantity by which
/// `CHORD_TONES` decides, from the same code.
pub fn chord_tones(notes: &BeatNotes, label: &Label) -> Standing {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let pedal = notes.pedal_under(label);
    let outside = notes.notes.iter().filter(|&&note| !members.contains(&pitch_class(note)));
    let stands_for = stand_ins(notes, label);
    let apparent = apparent_member(notes, label);
    let has_apparent_member = apparent.root.is_some() || apparent.seventh.is_some();
    let is_incomplete = !has_apparent_member && is_incomplete(notes, label);
    let unresolved =
        unresolved_seventh(notes, label).filter(|_| apparent.seventh.is_none() && !is_incomplete);
    Standing {
        comparison: CHORD_TONES.id,
        kind: "chord_tones",
        notes: notes.notes.iter().map(|&n| crate::pitch::tpc_name(n)).collect(),
        is_part: notes.is_part,
        is_struck: notes.is_struck,
        is_broken: notes.is_broken,
        pedal: pedal.map(crate::pitch::tpc_name),
        outside: outside.map(|&n| crate::pitch::tpc_name(n)).collect(),
        apparent: apparent.root.map(crate::pitch::tpc_name).into_iter().collect(),
        decorating: apparent.seventh.map(crate::pitch::tpc_name).into_iter().collect(),
        is_apart: apparent.is_apart,
        is_incomplete,
        unresolved: unresolved.map(crate::pitch::tpc_name).into_iter().collect(),
        ornamental: ornamental(notes, &members, &stands_for),
        in_place_of_fifth: later_sixth(notes, label),
        stands_for,
        ..Standing::default()
    }
}

/// The notes outside the chord with the given members that each time move on at once by step to one of them (`BeatNotes::onward`),
/// but for those that stand for a member. Listeners "prefer ornamental dissonances that are closely followed by an event a step or
/// half-step away" (Temperley 2001, p. 153).
fn ornamental(notes: &BeatNotes, members: &[u8], stands_for: &[StandIn]) -> Vec<String> {
    let chord = members.iter().fold(0u16, |set, &member| set | 1 << member);
    let is_ornamental = |&&(note, to): &&(Tpc, u16)| chord & 1 << pitch_class(note) == 0 && to & !chord == 0;
    let names = notes.onward.iter().filter(is_ornamental).map(|&(note, _)| crate::pitch::tpc_name(note));
    names.filter(|name| !stands_for.iter().any(|stand_in| stand_in.note == *name)).collect()
}

/// Finds which of the notes the reading hears outside its chord are unconvincing as nonchord tones: the finding and the
/// quantity by which `NONCHORD_TONES` decides, from the same code.
pub fn nonchord_tones(notes: &BeatNotes, label: &Label) -> Standing {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let pedal = notes.pedal_under(label);
    let outside = notes
        .unconvincing
        .iter()
        .filter(|&&note| !members.contains(&pitch_class(note)) && Some(note) != pedal);
    Standing {
        comparison: NONCHORD_TONES.id,
        kind: "nonchord_tones",
        outside: outside.map(|&n| crate::pitch::tpc_name(n)).collect(),
        ..Standing::default()
    }
}

/// Finds which members of the reading's chord no note of the beat sounds: the finding and the quantity by which
/// `COMPLETE` decides, from the same code.
pub fn complete(notes: &BeatNotes, label: &Label) -> Standing {
    let sounding: Vec<u8> = notes.notes.iter().map(|&n| pitch_class(n)).collect();
    let missing = label.chord().members().filter(|&member| !sounding.contains(&pitch_class(member)));
    let apparent = apparent_member(notes, label);
    // Two notes or more that delay members make a chord of their own, such as the cadential six-four, which some analysts
    // name for itself (Kostka, Payne and Almén 2023, p. 135), so only a single one counts as its member.
    let mut stands_for = Some(stand_ins(notes, label)).filter(|found| found.len() == 1).unwrap_or_default();
    // The fifth may sound too, before the sixth or after it.
    let is_silent = |member: &String| {
        crate::pitch::tpc_from_name(member).is_some_and(|member| !sounding.contains(&pitch_class(member)))
    };
    stands_for.retain(|stand_in| is_silent(&stand_in.member));
    let in_place_of_fifth = later_sixth(notes, label)
        .filter(|sixth| !stands_for.iter().any(|stand_in| stand_in.member == sixth.member));
    Standing {
        comparison: COMPLETE.id,
        kind: "complete",
        apparent: apparent.root.map(crate::pitch::tpc_name).into_iter().collect(),
        decorating: apparent.seventh.map(crate::pitch::tpc_name).into_iter().collect(),
        is_apart: apparent.is_apart,
        missing: missing.map(crate::pitch::tpc_name).collect(),
        in_place_of_fifth,
        stands_for,
        ..Standing::default()
    }
}

/// Finds whether the reading's chord is a triad over its fifth, whether it stands there in one of the uses found
/// (`six_fours`), the cadential one only on the tonic of the reading's key or of the key it is applied to, and whether it is a six-three no more stable than a six-four: the finding and the quantity by which
/// `SIX_FOUR` decides, from the same code.
pub fn six_four(notes: &BeatNotes, uses: &SixFours, label: &Label) -> Standing {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let is_six_four = matches!(members[..], [_, _, fifth] if fifth == pitch_class(label.bass()));
    let is_among =
        |found: &[(u8, Quality)]| is_six_four && found.contains(&(pitch_class(label.root), label.quality));
    let is_apparent_six_three = is_apparent_six_three(notes, label);
    Standing {
        comparison: SIX_FOUR.id,
        kind: "six_four",
        is_six_four,
        is_pedal: is_among(&uses.pedal),
        is_cadential: is_on_tonic(label) && is_among(&uses.cadential),
        is_apparent_six_three,
        ..Standing::default()
    }
}

/// Whether the reading's chord is a triad over its third, that third being the fifth degree or the tonic of its key, or
/// of the key it is applied to, that the notes of the beat do not set apart from the six-four over the same bass. The
/// two share the bass and the sixth above it, which over these degrees "can embellish or substitute for" the fifth of
/// the chord on the bass (Aldwell, Schachter and Cadwallader 2019, pp. 334–336). The chord's own fifth sets it apart
/// where it sounds and the note a fourth above the bass, the root of the six-four, does not.
fn is_apparent_six_three(notes: &BeatNotes, label: &Label) -> bool {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let [_, third, fifth] = members[..] else { return false };
    let bass = pitch_class(label.bass());
    let degree = (bass + 12 - pitch_class(label.tonicized.unwrap_or(label.key).tonic)) % 12;
    let sounding = pitch_classes(&notes.notes);
    let sounds = |pc: u8| sounding & 1 << (pc % 12) != 0;
    third == bass && matches!(degree, 0 | 7) && (sounds(bass + 5) || !sounds(fifth))
}

/// The notes of a key, in semitones above its tonic: the major scale, or the natural minor scale with the raised sixth and
/// seventh degrees.
fn key_notes(mode: Mode) -> &'static [u8] {
    match mode {
        Mode::Major => &[0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => &[0, 2, 3, 5, 7, 8, 9, 10, 11],
    }
}

/// Whether the pitch class of `note` belongs to the key (`key_notes`).
fn is_in_key(key: Key, note: Tpc) -> bool {
    key_notes(key.mode).contains(&((pitch_class(note) + 12 - pitch_class(key.tonic)) % 12))
}

/// Finds which essential notes of the beat, where these make up a triad (`essential_triad`), the reading hears outside its
/// chord, and whether each is an appoggiatura or a suspension to it, moving on over the reading's own bass to a member, down
/// by step, or up by a semitone where it lies outside the key and so acts as a leading tone (Kostka, Payne and Almén 2023,
/// p. 195): the finding and the quantity by which `ESSENTIAL_NOTES` decides, from the same code.
pub fn essential_notes(notes: &BeatNotes, label: &Label) -> Standing {
    let names = |notes: &[Tpc]| notes.iter().map(|&note| crate::pitch::tpc_name(note)).collect();
    let members: Vec<Tpc> = label.chord().members().collect();
    let member = |pc: u8| members.iter().copied().find(|&member| pitch_class(member) == pc);
    let outside: Vec<Tpc> =
        notes.essential.iter().copied().filter(|&note| member(pitch_class(note)).is_none()).collect();
    let leans_to = |note: Tpc| {
        let mut leans = notes
            .leans
            .iter()
            .filter(|lean| lean.note == note && !(lean.is_up && is_in_key(label.key, note)));
        let to = leans.find_map(|lean| member(lean.to))?;
        Some(StandIn {
            note: crate::pitch::tpc_name(note),
            member: crate::pitch::tpc_name(to),
            is_sixth: false,
        })
    };
    let is_on_the_bass = notes.lowest.is_none_or(|lowest| pitch_class(lowest) == pitch_class(label.bass()));
    let leaning: Option<Vec<StandIn>> = outside.iter().map(|&note| leans_to(note)).collect();
    Standing {
        comparison: ESSENTIAL_NOTES.id,
        kind: "essential_notes",
        notes: names(&notes.essential),
        ornaments: if notes.essential.is_empty() { vec![] } else { names(&notes.ornaments) },
        outside: names(&outside),
        stands_for: leaning.filter(|_| is_on_the_bass).unwrap_or_default(),
        ..Standing::default()
    }
}

/// Finds how many fifths lie between the reading's chord and the tonic of its key, counted from the chord's root, or from
/// its farthest member where one lies outside the key: the finding and the quantity by which `NEAR_TONIC` decides, from
/// the same code.
pub fn near_tonic(label: &Label) -> Standing {
    let tonic = label.key.tonic;
    let distance = |note: Tpc| note.abs_diff(tonic);
    let is_chromatic = label.chord().members().any(|note| !is_in_key(label.key, note));
    let farthest = label.chord().members().max_by_key(|&note| distance(note));
    let placed_by = farthest.filter(|_| is_chromatic).unwrap_or(label.root);
    Standing {
        comparison: NEAR_TONIC.id,
        kind: "near_tonic",
        placed_by: Some(crate::pitch::tpc_name(placed_by)),
        is_chromatic,
        fifths: Some(distance(placed_by)),
        ..Standing::default()
    }
}

/// The pitch classes of the chord, as a bit set.
fn members_of(chord: Chord) -> u16 {
    chord.members().fold(0, |set, member| set | 1 << pitch_class(member))
}

/// A note that begins a bass arpeggiation, if one chord takes in every bass that follows it.
#[derive(Clone, Copy)]
struct PrimaryBass {
    note: Tpc,
    /// The pitch classes lowest at the onsets of the beats from this note's to the moment's, as a bit set.
    basses: u16,
    /// The pitch classes sounding as this note is struck, as a bit set.
    with: u16,
    /// Where it begins a quick figure, every pitch class lowest from it to the moment's beat, as a bit set (`far_basses`).
    figure: Option<u16>,
    /// Whether the moment's lowest note lies a fifth or more above it.
    is_far: bool,
}

impl PrimaryBass {
    /// Whether the chord takes in this note and every bass that follows it.
    fn is_of(&self, chord: Chord) -> bool {
        self.basses & !members_of(chord) == 0
    }

    /// Whether it begins a quick figure of which the chord takes in every lowest note.
    fn begins_figure_of(&self, chord: Chord) -> bool {
        self.figure.is_some_and(|basses| basses & !members_of(chord) == 0)
    }

    /// Whether another chord is stated with this note: the notes struck with it make up a triad that this chord doesn't take in.
    fn states_another(&self, chord: Chord) -> bool {
        triads().any(|triad| triad & !self.with == 0 && triad & !members_of(chord) != 0)
    }
}

/// The notes from which the bass may have been arpeggiated up to `lowest`, the lowest note at the onset of `beat`. In a bar
/// whose bass moves through the notes of one chord, the note on its strong beat is "the primary bass note in the measure"
/// (Kostka, Payne and Almén 2023, p. 115), and six-fours "may come about through a bass arpeggiation involving a root position
/// triad" (p. 134). So the note comes earlier in the bar, on a stronger beat, and lies lower.
fn primary_basses(slices: &[Slice], beat: Unit, lowest: &SliceNote) -> Vec<PrimaryBass> {
    let stronger = basses_before(slices, beat, lowest);
    stronger.filter(|&(at, _)| !slices[at].is_single_line()).map(|(_, primary)| primary).collect()
}

/// The bass notes of stronger beats of the bar so far from which `lowest`, the lowest note at the onset of `beat`, lies a fifth or more
/// up. A leap so large sets off "in a different register" (Aldwell, Schachter and Cadwallader 2019, p. 75): the note belongs to the
/// voices above, and the bass goes on beneath it.
///
/// Nearer notes belong to the voices above too, where the bass note is struck and left within its beat for a higher note, `lowest` begins
/// a later beat with other notes above it and lasts no longer than the bass note did, and the chord takes in each lowest note between. In
/// such "faster arpeggiations" of an accompaniment (Kostka, Payne and Almén 2023, p. 115), "metric placement, duration, and register"
/// (p. 134) all point to the note that begins. A bass that goes on from beat to beat is a line, which gives "the bass some variety"
/// (p. 115).
fn far_basses(slices: &[Slice], beat: Unit, lowest: &SliceNote) -> Vec<PrimaryBass> {
    let length = |at: usize, midi: i32| -> f64 {
        let is_held = |slice: &&Slice| slice.notes.iter().any(|note| note.midi == midi && !note.attacked);
        slices[at].duration
            + slices[at + 1..].iter().take_while(is_held).map(|slice| slice.duration).sum::<f64>()
    };
    let is_left_in_beat = |at: usize, midi: i32| {
        let rest = slices[at + 1..].iter().take_while(|slice| slice.metric_level < BEAT_LEVEL);
        let mut basses = rest.filter_map(Slice::bass);
        basses.any(|note| note.midi > midi) && length(beat.onset, lowest.midi) <= length(at, midi) + 1e-6
    };
    let is_on_beat_in_chord = beat.level >= BEAT_LEVEL && !slices[beat.onset].is_single_line();
    let stronger = basses_before(slices, beat, lowest);
    let goes_on = |(at, primary): (usize, PrimaryBass)| {
        let bass = slices[at].bass()?;
        let since = slices[at..beat.onset].iter().filter_map(Slice::bass);
        let basses = since.fold(primary.basses, |set, note| set | 1 << pitch_class(note.tpc));
        let is_figure = is_on_beat_in_chord && bass.attacked && is_left_in_beat(at, bass.midi);
        let figure = is_figure.then_some(basses);
        (is_figure || primary.is_far).then_some(PrimaryBass { figure, ..primary })
    };
    stronger.filter_map(goes_on).collect()
}

/// A perfect fifth, in semitones.
const FIFTH: i32 = 7;

/// The slices on stronger beats earlier in the bar than `beat` whose lowest note lies below `lowest`, from the last back, each with that
/// note.
fn basses_before<'s>(
    slices: &'s [Slice],
    beat: Unit,
    lowest: &SliceNote,
) -> impl Iterator<Item = (usize, PrimaryBass)> + 's {
    let (measure, midi) = (slices[beat.onset].measure, lowest.midi);
    let mut basses = 1u16 << pitch_class(lowest.tpc);
    let beats = slices[..beat.onset]
        .iter()
        .enumerate()
        .rev()
        .take_while(move |(_, slice)| slice.measure == measure)
        .filter(|(_, slice)| slice.metric_level >= BEAT_LEVEL);
    let heard = beats.map_while(|(at, slice)| Some((at, slice, slice.bass()?)));
    heard.filter_map(move |(at, slice, bass)| {
        basses |= 1 << pitch_class(bass.tpc);
        let is_before = slice.metric_level > beat.level && bass.midi < midi;
        let with = slice.notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc));
        is_before.then_some((
            at,
            PrimaryBass { note: bass.tpc, basses, with, figure: None, is_far: midi - bass.midi >= FIFTH },
        ))
    })
}

/// Whether the bass has only gone on through the notes of the reading's chord from the reading's own bass to its fifth
/// (`primary_basses`). Over the third an inversion is stable enough to be heard for itself.
fn is_arpeggiated(notes: &BeatNotes, label: &Label) -> bool {
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let is_over_fifth = notes.lowest.map(pitch_class) == members.get(2).copied();
    let begins = |primary: &PrimaryBass| {
        pitch_class(primary.note) == pitch_class(label.bass()) && primary.is_of(label.chord())
    };
    is_over_fifth && notes.primary.iter().any(begins)
}

/// The bass that goes on beneath the moment, where the reading's chord has taken in every bass since it was heard, and the lowest note
/// now lies in a register of its own above it (`far_basses`). In a chord that is broken up so, only the note that begins is "the real
/// bass"; the others are "inner voices that are simply filling in the chords", and don't create inversions (Kostka, Payne and
/// Almén 2023, p. 115). It tells the positions of one chord apart, so it is the bass of the reading or of another of `labels`, the
/// readings compared, that names the same chord in the same key; of several, the reading's own, or else the last heard.
fn going_on_beneath<'a>(notes: &'a BeatNotes, label: &Label, labels: &[Label]) -> Option<&'a PrimaryBass> {
    let (lowest, far) = notes.far.as_ref()?;
    let is_over =
        |label: &Label, primary: &PrimaryBass| pitch_class(primary.note) == pitch_class(label.bass());
    let is_same = |other: &&Label| Label { inversion: label.inversion, ..**other } == *label;
    let begins = |primary: &&PrimaryBass| {
        pitch_class(primary.note) != pitch_class(*lowest)
            && (primary.is_far && primary.is_of(label.chord()) || primary.begins_figure_of(label.chord()))
            && !primary.states_another(label.chord())
    };
    let own = far.iter().filter(begins).find(|primary| is_over(label, primary));
    let is_offered = |primary: &&PrimaryBass| labels.iter().filter(is_same).any(|one| is_over(one, primary));
    own.or_else(|| far.iter().filter(begins).find(is_offered))
}

/// Finds the note sounding lowest at the onset of the beat and the reading's bass: the finding and the quantity by
/// which `BASS` decides, from the same code.
pub fn bass(notes: &BeatNotes, label: &Label) -> Standing {
    Standing {
        comparison: BASS.id,
        kind: "bass",
        lowest: notes.lowest.filter(|_| notes.pedal_under(label).is_none()).map(crate::pitch::tpc_name),
        bass: Some(crate::pitch::tpc_name(label.bass())),
        is_arpeggiated: is_arpeggiated(notes, label),
        ..Standing::default()
    }
}

/// Whether the reading's chord is on the tonic of its key, or of the key it is applied to.
fn is_on_tonic(label: &Label) -> bool {
    label.root == label.tonicized.unwrap_or(label.key).tonic
}

/// Finds whether the reading's chord is in inversion, and whether it makes a cadential six-four: the finding and the quantity
/// by which `POSITION` decides, from the
/// same code.
pub fn position(uses: &SixFours, label: &Label) -> Standing {
    let is_inverted = pitch_class(label.bass()) != pitch_class(label.root);
    let is_over_fifth = uses.bass == label.chord().members().nth(2).map(pitch_class);
    let is_cadential = is_on_tonic(label)
        && is_over_fifth
        && uses.cadential.contains(&(pitch_class(label.root), label.quality));
    Standing { comparison: POSITION.id, kind: "position", is_inverted, is_cadential, ..Standing::default() }
}

/// Finds whether the reading names its chord by way of a degree where another of the readings `labels` names the same chord, over the same
/// bass, in the same key: the finding and the quantity by which `NUMERAL` decides, from the same code. Where the chord's own numeral is
/// that of a chord outside the key's scale, the names stay together.
pub fn numeral(label: &Label, labels: &[Label]) -> Standing {
    let chord = label.chord();
    let is_same =
        |other: &&Label| (other.key, other.chord(), other.bass()) == (label.key, chord, label.bass());
    let mut names = labels.iter().filter(is_same).filter(|other| *other != label).peekable();
    let has_other_name = names.peek().is_some();
    let has_chromatic_numeral =
        names.any(|other| other.tonicized.is_none()) && !reads_as_diatonic(label.key, chord);
    let by_way = label.tonicized.filter(|_| has_other_name && !has_chromatic_numeral).and_then(|degree| {
        // The chord on the seventh degree of minor "usually function[s]" as the dominant of III (Kostka, Payne and Almén 2023, p. 257).
        let is_relative_major = label.key.mode == Mode::Minor && degree.tonic == label.key.tonic - 3;
        match is_dominant_of(chord, degree) {
            true if is_relative_major => None,
            true => Some(ByWay::Dominant),
            false => Some(ByWay::Other),
        }
    });
    Standing { comparison: NUMERAL.id, kind: "numeral", by_way, ..Standing::default() }
}

/// Whether the reading's bass is the note that goes on beneath the moment, or else the note sounding lowest at the beat's onset, where
/// one sounds there.
fn on_the_bass(standing: &Standing) -> bool {
    let pc = |name: &String| crate::pitch::tpc_from_name(name).map(pitch_class);
    if let Some(sounding) = &standing.sounding {
        return pc(sounding) == standing.bass.as_ref().and_then(pc);
    }
    let lowest = standing.beneath.as_ref().or(standing.lowest.as_ref());
    standing.is_arpeggiated || lowest.is_none_or(|lowest| pc(lowest) == standing.bass.as_ref().and_then(pc))
}

/// How each of the readings offered at a moment stands on each comparison, in the order they decide. A reading may stand
/// otherwise beside others (`least_cost::by_list`), so they are given together.
pub fn standings(moment: &Moment, labels: &[Label]) -> Vec<Vec<Standing>> {
    standings_named(moment, labels, &vec![false; labels.len()])
}

/// As `standings`, where `from_around` tells of each reading whether only the music around the moment shows its bass
/// (`real_bass`).
pub fn standings_named(moment: &Moment, labels: &[Label], from_around: &[bool]) -> Vec<Vec<Standing>> {
    let beside = sounding_beside(&moment.notes, labels, from_around);
    let stand = |(label, sounding): (&Label, Option<Tpc>)| {
        let mut found = findings(moment, label);
        let beneath = going_on_beneath(&moment.notes, label, labels);
        // In a quick figure, place in the bar, length and register all speak for the note that begins it, before the one that sounds.
        let sounding = sounding.filter(|_| !beneath.is_some_and(|bass| bass.begins_figure_of(label.chord())));
        let beneath = beneath.map(|bass| crate::pitch::tpc_name(bass.note));
        for bass in found.iter_mut().filter(|found| found.kind == "bass") {
            bass.beneath = beneath.clone();
            bass.sounding = sounding.map(crate::pitch::tpc_name);
        }
        found.insert(0, least_cost(moment, label, &found));
        found.push(numeral(label, labels));
        found
    };
    let mut standings: Vec<Vec<Standing>> = labels.iter().zip(beside).map(stand).collect();
    by_list(&mut standings);
    standings
}

/// For each reading, the note in the bass at the moment, where its chord is named both over that note and over another that only the
/// music around the moment shows as its bass. An inversion is "determined only by what member of the chord is in the bass" (Kostka,
/// Payne and Almén 2023, p. 43), and a listener hears a note as the bass where others sound above it. So the chord is heard over that note
/// first, and the music around tells what else its bass may be. This holds for the chord in every key that names it, or else the key in
/// which the other bass happens to be named would come first for that. A note that sounds alone is no bass yet, and then the others decide.
fn sounding_beside(notes: &BeatNotes, labels: &[Label], from_around: &[bool]) -> Vec<Option<Tpc>> {
    let mut beside = vec![None; labels.len()];
    let Some(sounding) = notes.sounding else { return beside };
    let is_over = |label: &Label| pitch_class(label.bass()) == pitch_class(sounding);
    let is_around = |at: usize| from_around[at] && !is_over(&labels[at]);
    let around = (0..labels.len()).filter(|&at| is_around(at));
    for chord in around.map(|at| labels[at].chord()).collect::<Vec<Chord>>() {
        let named = (0..labels.len()).filter(|&at| labels[at].chord() == chord);
        let named: Vec<usize> = named.filter(|&at| is_around(at) || is_over(&labels[at])).collect();
        if named.iter().any(|&at| is_over(&labels[at])) {
            named.iter().for_each(|&at| beside[at] = Some(sounding));
        }
    }
    beside
}

/// How a reading stands on each comparison but the one that adds them up.
fn findings(moment: &Moment, label: &Label) -> Vec<Standing> {
    vec![
        chord_tones(&moment.notes, label),
        key_fit(&moment.keys, label),
        nonchord_tones(&moment.notes, label),
        complete(&moment.notes, label),
        bass(&moment.notes, label),
        six_four(&moment.notes, &moment.six_fours, label),
        essential_notes(&moment.notes, label),
        near_tonic(label),
        position(&moment.six_fours, label),
    ]
}

/// Which of two standings on one comparison it prefers: `Less` where the first comes first.
fn prefers(a: &Standing, b: &Standing) -> std::cmp::Ordering {
    match a.kind {
        "least_cost" => {
            let place = |standing: &Standing| standing.cost.map_or((0.0, false, 0.0), |cost| cost.place());
            let (a, b) = (place(a), place(b));
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2))
        }
        "key_fit" => a.key_rank.cmp(&b.key_rank),
        "complete" => a.missing_members().cmp(&b.missing_members()),
        "six_four" => a.is_unstable().cmp(&b.is_unstable()),
        "essential_notes" => a.leaves_essential_notes().cmp(&b.leaves_essential_notes()),
        "position" => {
            let is_later = |standing: &Standing| standing.is_inverted != standing.is_cadential;
            is_later(a).cmp(&is_later(b))
        }
        "bass" => on_the_bass(b).cmp(&on_the_bass(a)),
        "near_tonic" => a.fifths.cmp(&b.fifths),
        "numeral" => a.by_way.cmp(&b.by_way),
        "nonchord_tones" => a.outside.len().cmp(&b.outside.len()),
        _ => a.outside_chord().cmp(&b.outside_chord()),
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

/// Puts the readings offered at the moment heard in order by the comparisons (`compare`), keeping the order in
/// which they were found where no comparison tells two apart. Returns the rank of each, as `groups` does.
/// `label` gives each reading, and whether only the music around the moment shows its bass.
pub fn put_in_order<T>(
    moment: &Moment,
    offered: &mut [T],
    label: impl Fn(&T) -> (Label, bool),
) -> Vec<usize> {
    let (labels, from_around): (Vec<Label>, Vec<bool>) = offered.iter().map(label).unzip();
    let standing = standings_named(moment, &labels, &from_around);
    let mut order: Vec<usize> = (0..offered.len()).collect();
    order.sort_by(|&a, &b| compare(&standing[a], &standing[b]));
    let mut place = vec![0; order.len()];
    for (to, &from) in order.iter().enumerate() {
        place[from] = to;
    }
    let ranks = groups(order.iter().map(|&at| &standing[at]));
    for at in 0..place.len() {
        while place[at] != at {
            let to = place[at];
            offered.swap(at, to);
            place.swap(at, to);
        }
    }
    ranks
}

/// Groups readings already put in order (`put_in_order`) where no comparison tells them apart: for each reading, the
/// number of its group of consecutive readings that tie on every comparison, counted from 0. Within a group the order
/// is the search's, which expresses no preference.
pub fn tied_groups(heard: &Heard, ordered: &[Label], config: &OfferConfig) -> Vec<usize> {
    if ordered.len() < 2 {
        return vec![0; ordered.len()];
    }
    let listed = heard.shared_pools().listings.get(heard, config.offers()).flatten();
    if let Some(listing) = listed.filter(|listing| listing.labels().eq(ordered.iter().copied())) {
        return listing.ranks().to_vec();
    }
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard, config);
    groups(&standings(&moment, ordered))
}

/// Numbers the groups of consecutive standings that `compare` finds equal, from 0: the rank of each reading, readings
/// that no comparison tells apart sharing one.
pub fn groups<'s>(standing: impl IntoIterator<Item = &'s Vec<Standing>>) -> Vec<usize> {
    let mut group = 0;
    let mut before: Option<&Vec<Standing>> = None;
    let number = |this: &'s Vec<Standing>| {
        group += usize::from(before.is_some_and(|before| compare(before, this).is_ne()));
        before = Some(this);
        group
    };
    standing.into_iter().map(number).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::beat::end_after;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    /// The fits where no chord sounds complete, given the pitch classes present in each segment as bit sets.
    fn fits_of_notes(segments: &[u16], at: usize) -> KeyFits {
        let segment = |&present| Segment { present, ..Segment::default() };
        let segments: Vec<Segment> = segments.iter().map(segment).collect();
        KeyFits::at_segment(&segments, &Likelihoods::of(&segments), at)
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

    /// Segments of C major, then G major's dominant seventh, then C major again: C major fits best at the second
    /// segment, heard in the light of the third, though D, F and B alone fit G major too; heard up to the second
    /// segment alone, C major still comes first, since the key stays unless the notes call for a change.
    #[test]
    fn the_key_that_best_accounts_for_the_music_heard_comes_first() {
        let bar = |names: &[&str]| names.iter().fold(0u16, |set, n| set | 1 << pitch_class(tpc(n)));
        let (c, g7) = (bar(&["C", "E", "G"]), bar(&["G", "B", "D", "F"]));
        let in_key = |tonic: &str, mode: Mode| {
            Label::new(Key::new(tpc(tonic), mode), None, Chord::new(tpc("G"), Quality::Major), tpc("G"))
        };
        let (c_major, g_major, a_minor) =
            (in_key("C", Mode::Major), in_key("G", Mode::Major), in_key("A", Mode::Minor));
        for fits in [fits_of_notes(&[c, g7, c], 1), fits_of_notes(&[c, g7], 1)] {
            let stand = |l: &Label| vec![key_fit(&fits, l)];
            assert_eq!(compare(&stand(&c_major), &stand(&g_major)), std::cmp::Ordering::Less);
            assert_eq!(compare(&stand(&c_major), &stand(&a_minor)), std::cmp::Ordering::Less);
        }
        assert_eq!(fits_of_notes(&[c, g7, c], 1).segments, (2, 3));
    }

    /// The chord tones decide before the key: a reading in the likelier key that hears more notes outside its chord
    /// comes after one in a less likely key that hears fewer.
    #[test]
    fn the_chord_tones_decide_before_the_key() {
        let notes = BeatNotes::of_notes(&[tpc("F#"), tpc("A"), tpc("D")]);
        let fits = fits_of_notes(&[1 << pitch_class(tpc("G")) | 1 << pitch_class(tpc("D"))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let five = label("D", Quality::Major, "F#");
        let four = label("C", Quality::Major, "E");
        let in_d =
            Label::new(Key::new(tpc("D"), Mode::Major), None, Chord::new(tpc("D"), Quality::Major), tpc("D"));
        assert_eq!(compare(&findings(&moment, &five), &findings(&moment, &four)), std::cmp::Ordering::Less);
        let (a, b) = (findings(&moment, &five), findings(&moment, &in_d));
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(KEY_FIT.id));
    }

    /// G, B and D sound: I in G and V⁷/IV in G (G, B, D, F) both take in all three as chord tones, in the same key,
    /// but V⁷/IV lacks its seventh, F, so I comes first, decided by the chord that sounds complete.
    #[test]
    fn readings_whose_chord_sounds_complete_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("G"), tpc("B"), tpc("D")]);
        let fits = fits_of_notes(&[notes.notes.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let one = label("G", Quality::Major, "G");
        let c_major = Some(Key::new(tpc("C"), Mode::Major));
        let dominant = Chord::new(tpc("G"), Quality::DominantSeventh);
        let applied = Label::new(Key::new(tpc("G"), Mode::Major), c_major, dominant, tpc("G"));
        let (a, b) = (findings(&moment, &one), findings(&moment, &applied));
        assert!(a[3].missing.is_empty());
        assert_eq!(b[3].missing, ["F"]);
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(COMPLETE.id));
        let four = label("C", Quality::Major, "C");
        assert_eq!(compare(&b, &findings(&moment, &four)), std::cmp::Ordering::Less);
    }

    /// Bach's chorale 293, m. 11, beat 1: D, G, D and A sound, and G moves to F♯ on the next beat. V in G hears G outside
    /// its chord and lacks F♯, I⁶₄ in G hears A outside and lacks B; the six-four comes later.
    #[test]
    fn a_six_four_comes_after_a_chord_in_a_stable_position() {
        let notes = BeatNotes::of_notes(&[tpc("D"), tpc("G"), tpc("A")]);
        let fits = fits_of_notes(&[1 << pitch_class(tpc("D"))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let five = findings(&moment, &label("D", Quality::Major, "D"));
        let six_four = findings(&moment, &label("G", Quality::Major, "D"));
        assert!(six_four[5].is_six_four && !five[5].is_six_four);
        assert_eq!(compare(&five, &six_four), std::cmp::Ordering::Less);
        assert_eq!(deciding(&five, &six_four).map(|s| s.comparison), Some(SIX_FOUR.id));
        let six = findings(&moment, &label("B", Quality::Minor, "D"));
        assert!(!six[5].is_six_four);
    }

    /// Mozart, K. 331, i, m. 8, beat 1, in G: over D, G and B move to F♯ and A, and C is added. I⁶₄ and iii⁶ each hear three
    /// notes outside the chord; iii⁶ comes as late as I⁶₄, whose root is the tonic, so I⁶₄ comes before it and after V.
    #[test]
    fn a_six_four_whose_bass_begins_the_beat_comes_before_its_root_position() {
        let notes = BeatNotes::of_notes(&["D", "G", "B"].map(tpc));
        let fits = fits_of_notes(&[1 << pitch_class(tpc("G"))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let six_four = findings(&moment, &label("G", Quality::Major, "D"));
        let five = findings(&moment, &label("G", Quality::Major, "G"));
        assert!(six_four[5].is_six_four);
        assert_eq!(compare(&six_four, &five), std::cmp::Ordering::Less);
        assert_eq!(deciding(&six_four, &five).map(|s| s.comparison), Some(BASS.id));
    }

    #[test]
    fn a_six_three_over_the_fifth_degree_comes_as_late_as_a_six_four() {
        let notes = BeatNotes::of_notes(&["D", "G", "B", "C", "F#", "A"].map(tpc));
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits_of_notes(&[1 << pitch_class(tpc("D"))], 0),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let [five, six_four, three] = [("D", Quality::Major), ("G", Quality::Major), ("B", Quality::Minor)]
            .map(|(root, quality)| findings(&moment, &label(root, quality, "D")));
        assert!(three[5].is_apparent_six_three && !six_four[5].is_apparent_six_three);
        assert_eq!(compare(&five, &six_four), std::cmp::Ordering::Less);
        assert_eq!(compare(&six_four, &three), std::cmp::Ordering::Less);
        assert_eq!(deciding(&six_four, &three).map(|s| s.comparison), Some(NEAR_TONIC.id));
    }

    /// Over D in G, iii⁶ is set apart from I⁶₄ where F♯ sounds and G does not, as in a chain of six-threes (Mozart,
    /// K. 283, i, m. 49), and not where G sounds too or neither does. Over the tonic, vi⁶ and IV⁶₄ differ so by B and C.
    /// Over another degree a six-three is a stable chord.
    #[test]
    fn a_six_three_that_its_fifth_sets_apart_does_not_come_later() {
        let apparent = |notes: &[&str], root: &str, quality, bass: &str| {
            let notes: Vec<Tpc> = notes.iter().map(|name| tpc(name)).collect();
            six_four(&BeatNotes::of_notes(&notes), &SixFours::default(), &label(root, quality, bass))
                .is_apparent_six_three
        };
        assert!(!apparent(&["D", "F#", "B"], "B", Quality::Minor, "D"));
        assert!(apparent(&["D", "F#", "G", "B"], "B", Quality::Minor, "D"));
        assert!(apparent(&["D", "B"], "B", Quality::Minor, "D"));
        assert!(!apparent(&["G", "B", "E"], "E", Quality::Minor, "G"));
        assert!(apparent(&["G", "B", "C", "E"], "E", Quality::Minor, "G"));
        assert!(!apparent(&["B", "G"], "G", Quality::Major, "B"));
        assert!(!apparent(&["D", "B"], "B", Quality::Minor, "B"));
    }

    /// Bach's Prelude in A minor (Well-Tempered Clavier I, no. 20), m. 14: F and A over a C that stays from a triad on it.
    /// IV⁶₄ in C is a pedal six-four, so it is not listed later than IV⁶, and comes before a six-four that is not one.
    #[test]
    fn a_pedal_six_four_does_not_come_later() {
        let four_six = label("F", Quality::Major, "A");
        let pedal = label("F", Quality::Major, "C");
        let other = label("F", Quality::Minor, "C");
        let pedals = SixFours { pedal: vec![(pitch_class(tpc("F")), Quality::Major)], ..SixFours::default() };
        let none = BeatNotes::of_notes(&[]);
        let plain = SixFours::default();
        let stand = |l: &Label| six_four(&none, &pedals, l);
        assert!(stand(&pedal).is_six_four && stand(&pedal).is_pedal);
        assert!(!stand(&four_six).is_pedal && !stand(&other).is_pedal);
        assert_eq!(prefers(&stand(&pedal), &stand(&four_six)), std::cmp::Ordering::Equal);
        assert_eq!(prefers(&stand(&pedal), &stand(&other)), std::cmp::Ordering::Less);
        assert_eq!(
            prefers(&six_four(&none, &plain, &four_six), &six_four(&none, &plain, &pedal)),
            std::cmp::Ordering::Less
        );
    }

    /// The cadential six-four does not come later on the tonic of the key, or of the key it is applied to, and the same triad does
    /// as another degree.
    #[test]
    fn a_cadential_six_four_on_the_tonic_does_not_come_later() {
        let c = || vec![(pitch_class(tpc("C")), Quality::Major)];
        let none = BeatNotes::of_notes(&[]);
        let in_key = |tonic: &str, tonicized: Option<&str>| {
            let key = |name: &str| Key { tonic: tpc(name), mode: Mode::Major };
            Label { key: key(tonic), tonicized: tonicized.map(key), ..label("C", Quality::Major, "G") }
        };
        let cadential = SixFours { cadential: c(), ..SixFours::default() };
        let is_unstable = |uses: &SixFours, label: Label| six_four(&none, uses, &label).is_unstable();
        assert!(!is_unstable(&cadential, in_key("C", None)));
        assert!(!is_unstable(&cadential, in_key("F", Some("C"))));
        assert!(is_unstable(&cadential, in_key("F", None)));
        assert!(is_unstable(&SixFours::default(), in_key("C", None)));
    }

    /// Mozart, K. 331, i, m. 13, second half: C♯ and E sound over C♯. I⁶ in A lacks A and iii in A lacks G♯; A is the tonic, and
    /// C♯ lies four fifths from it, so I⁶ comes first.
    #[test]
    fn readings_whose_root_lies_fewer_fifths_from_the_tonic_come_first() {
        let a_major = Key::new(tpc("A"), Mode::Major);
        let of = |root: &str, quality, bass: &str| {
            Label::new(a_major, None, Chord::new(tpc(root), quality), tpc(bass))
        };
        let moment = Moment {
            spans: Spans::default(),
            notes: BeatNotes::of_notes(&[tpc("C#"), tpc("E")]),
            keys: fits_of_notes(&[1 << pitch_class(tpc("A"))], 0),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let six = findings(&moment, &of("A", Quality::Major, "C#"));
        let three = findings(&moment, &of("C#", Quality::Minor, "C#"));
        assert_eq!((six[7].placed_by.as_deref(), six[7].fifths), (Some("A"), Some(0)));
        assert_eq!((three[7].placed_by.as_deref(), three[7].fifths), (Some("C#"), Some(4)));
        assert_eq!(compare(&six, &three), std::cmp::Ordering::Less);
        assert_eq!(deciding(&six, &three).map(|s| s.comparison), Some(NEAR_TONIC.id));
    }

    /// In C, a chord with a note outside the key counts by its member farthest from C: V/V and II by F♯, I+ by G♯, i by E♭
    /// and iv by A♭; V⁷/IV counts by E, a note of the key that lies farther than its B♭. IV counts by its root, and in C
    /// minor so do V and IV, with the raised seventh and sixth degrees, and i.
    #[test]
    fn a_chord_with_a_note_outside_the_key_counts_by_its_farthest_member() {
        let found = |mode, applied: Option<&str>, root: &str, quality| {
            let applied = applied.map(|tonic| Key::new(tpc(tonic), Mode::Major));
            let key = Key::new(tpc("C"), mode);
            let standing = near_tonic(&Label::new(key, applied, Chord::new(tpc(root), quality), tpc(root)));
            (standing.placed_by.expect("a note"), standing.fifths.expect("a distance"), standing.is_chromatic)
        };
        let outside = |note: &str, fifths| (note.to_string(), fifths, true);
        let inside = |note: &str, fifths| (note.to_string(), fifths, false);
        let (major, minor) = (Mode::Major, Mode::Minor);
        assert_eq!(found(major, Some("G"), "D", Quality::Major), outside("F#", 6));
        assert_eq!(found(major, None, "D", Quality::Major), outside("F#", 6));
        assert_eq!(found(major, None, "C", Quality::Augmented), outside("G#", 8));
        assert_eq!(found(major, None, "C", Quality::Minor), outside("Eb", 3));
        assert_eq!(found(major, None, "F", Quality::Minor), outside("Ab", 4));
        assert_eq!(found(major, Some("F"), "C", Quality::DominantSeventh), outside("E", 4));
        assert_eq!(found(major, None, "F", Quality::Major), inside("F", 1));
        assert_eq!(found(minor, None, "C", Quality::Minor), inside("C", 0));
        assert_eq!(found(minor, None, "G", Quality::Major), inside("G", 1));
        assert_eq!(found(minor, None, "F", Quality::Major), inside("F", 1));
    }

    /// G sounds lowest at the beat's onset, then B and D: I in G, whose bass is G, comes before I⁶ in G, whose bass is
    /// B, the chord tones, the key, the chord's notes sounding and the root alike; where no note sounds at the
    /// onset, or a single line, the bass does not tell them apart.
    #[test]
    fn readings_whose_bass_sounds_lowest_at_the_beats_onset_come_first() {
        let notes = BeatNotes::of_notes(&[tpc("G"), tpc("B"), tpc("D")]);
        let fits = fits_of_notes(&[notes.notes.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let one = label("G", Quality::Major, "G");
        let six = label("G", Quality::Major, "B");
        let (a, b) = (findings(&moment, &one), findings(&moment, &six));
        assert_eq!((a[4].lowest.as_deref(), a[4].bass.as_deref()), (Some("G"), Some("G")));
        assert_eq!(b[4].bass.as_deref(), Some("B"));
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(BASS.id));
        let silent = BeatNotes {
            is_part: false,
            is_struck: false,
            is_broken: false,
            notes: vec![],
            lowest: None,
            sounding: None,
            primary: vec![],
            far: None,
            staying: None,
            ornaments: vec![],
            essential: vec![],
            leans: vec![],
            rising: vec![],
            unresolved: vec![],
            steps: vec![],
            unconvincing: vec![],
            onward: vec![],
            successions: vec![],
            later: vec![],
            before: vec![],
        };
        assert_eq!(prefers(&bass(&silent, &one), &bass(&silent, &six)), std::cmp::Ordering::Equal);
        let line = BeatNotes::of_notes(&[tpc("B")]);
        assert_eq!(prefers(&bass(&line, &one), &bass(&line, &six)), std::cmp::Ordering::Equal);
    }

    /// A lone B begins the beat, so no bass tells I in G from I⁶ in G: I, in root position, comes first. Where B sounds
    /// lowest at the onset with D and G above it, the bass decides before, and I⁶ comes first.
    #[test]
    fn a_chord_in_root_position_comes_first_where_nothing_else_decides() {
        let one = label("G", Quality::Major, "G");
        let six = label("G", Quality::Major, "B");
        let moment = |names: &[&str]| Moment {
            spans: Spans::default(),
            notes: BeatNotes::of_notes(&names.iter().map(|name| tpc(name)).collect::<Vec<_>>()),
            keys: fits_of_notes(&[1 << pitch_class(tpc("G"))], 0),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let line = moment(&["B"]);
        let (a, b) = (findings(&line, &one), findings(&line, &six));
        assert!(!a[8].is_inverted && b[8].is_inverted);
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Less);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(POSITION.id));
        let chord = moment(&["B", "D", "G"]);
        let (a, b) = (findings(&chord, &one), findings(&chord, &six));
        assert_eq!(compare(&a, &b), std::cmp::Ordering::Greater);
        assert_eq!(deciding(&a, &b).map(|s| s.comparison), Some(BASS.id));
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
            crossed: vec![],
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
        let mut syncopated = slices.clone();
        syncopated[2].crossed = vec![BEAT_LEVEL];
        assert!(!is_ornament(&syncopated, (1, 3), tpc("C")), "where it is held onto a later beat");
        // As notes outside a chord: E only comes after the onset, B sounds at the onset and moves on by step, to C; G,
        // struck at the onset, moves by step to F♯.
        for (name, is_not) in [("E", false), ("B", false), ("G", false)] {
            assert_eq!(is_unconvincing(&slices, (1, 3), tpc(name)), is_not, "{name}");
        }
        assert!(is_unconvincing(&slices[..3], (1, 3), tpc("G")), "where how it moves on is not yet heard");
        // Outside G–B–D, C moves on by step to its D, while E moves on to F♯, which is no member of it either.
        let beat = unit(&slices, 1, BEAT_LEVEL);
        let found = chord_tones(&BeatNotes::in_window(&slices, beat), &label("G", Quality::Major, "G"));
        assert_eq!((found.outside, found.ornamental), (vec!["C".into(), "E".into()], vec!["C".to_string()]));
    }

    /// Bach's chorale 46, m. 5, beat 3: A, C♯ and E are struck on the beat, and B, D, G♯ and B on its second half,
    /// leading to A, C♯ and A. No one chord takes in both, and the first half sounds a complete triad, so a moment there
    /// is compared on A, C♯ and E alone. Where the second half only passes between two chord tones, the beat counts whole.
    #[test]
    fn a_beat_that_holds_two_chords_counts_by_its_parts() {
        use crate::score::slicing::{Slice, SliceNote};
        let slice = |start: f64, level: u8, notes: &[(&str, i32, bool)]| Slice {
            start,
            duration: 0.5,
            notes: notes
                .iter()
                .enumerate()
                .map(|(voice, &(name, midi, attacked))| SliceNote {
                    tpc: tpc(name),
                    midi,
                    attacked,
                    onset_level: 1,
                    part: 0,
                    voice: voice as u16,
                    melody: false,
                })
                .collect(),
            measure: 0,
            metric_level: level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        let first = slice(19.0, 3, &[("C#", 49, true), ("A", 57, true), ("E", 64, true), ("A", 69, true)]);
        let after = slice(20.0, 2, &[("A", 45, true), ("C#", 61, true), ("A", 69, true), ("C#", 73, true)]);
        let two = [
            first.clone(),
            slice(19.5, 1, &[("B", 47, true), ("D", 62, true), ("G#", 68, true), ("B", 71, true)]),
            after.clone(),
        ];
        assert_eq!(chord_window(&two, 0).0.window(), (0, 1));
        assert_eq!(chord_window(&two, 1).0.window(), (1, 2));
        let passing = [
            first,
            slice(19.5, 1, &[("B", 47, true), ("A", 57, false), ("E", 64, false), ("A", 69, false)]),
            after,
        ];
        assert_eq!(chord_window(&passing, 0).0.window(), (0, 2));
        // Chorale 122, m. 5, beat 2: A♭ major over C, then E♭ major over B♭, a six-four that passes to ii⁶₅.
        let six_four = [
            slice(20.0, 2, &[("C", 48, true), ("Ab", 56, true), ("Eb", 63, true), ("Ab", 68, true)]),
            slice(20.5, 1, &[("Bb", 46, true), ("G", 55, true), ("Eb", 63, false), ("Bb", 70, true)]),
            slice(21.0, 4, &[("Ab", 44, true), ("C", 60, true), ("Eb", 63, true), ("F", 65, true)]),
        ];
        assert_eq!(chord_window(&six_four, 1).0.window(), (0, 2));
        assert_eq!(chord_window(&six_four, 0).0.window(), (0, 1));
        // E minor, then C major over C. One chord, a major seventh on C, takes in all the notes, but each half is struck as a
        // chord of its own over its own bass note.
        let struck = |second: &[(&str, i32, bool)]| {
            let first = &[("E", 52, true), ("E", 64, true), ("G", 67, true), ("B", 71, true)];
            [slice(20.0, 2, first), slice(20.5, 1, second), slice(21.0, 4, &[("D", 50, true)])]
        };
        let windows = |slices: &[Slice]| [0, 1].map(|now| chord_window(slices, now).0.window());
        let two = struck(&[("C", 48, true), ("E", 64, true), ("G", 67, true), ("C", 72, true)]);
        assert_eq!(windows(&two), [(0, 1), (1, 2)]);
        // Bach's chorale 370, m. 5, beat 4, where E and G are held.
        let few = struck(&[("C", 48, true), ("E", 64, false), ("G", 67, false), ("C", 72, true)]);
        assert_eq!(
            windows(&few),
            [(0, 1), (0, 2)],
            "a half on which few notes are struck has no chord of its own"
        );
        let held = struck(&[("E", 52, true), ("E", 64, true), ("G", 67, true), ("C", 72, true)]);
        assert_eq!(windows(&held), [(0, 2), (0, 2)], "nor has one over the same bass");
    }

    /// Bach's prelude in C major (Well-Tempered Clavier I), m. 18: the chord is broken up over the half bar, and F, the
    /// seventh, comes on its second beat only.
    #[test]
    fn a_chord_broken_up_over_more_than_a_beat_counts_whole() {
        let window = |chords: &[&str], now: usize| chord_window(&beats(chords), now);
        let half_bar = |(unit, extent): (Unit, Extent)| extent == Extent::Broken && unit.window() == (0, 2);
        let prelude = ["G D", "B F", "G D", "B F", "C E"];
        assert!(half_bar(window(&prelude, 0)) && half_bar(window(&prelude, 1)));
        assert_eq!(window(&prelude, 2).0.window(), (2, 4), "the next half bar is another unit");
        assert_eq!(window(&["G B D", "B F"], 0).1, Extent::Beat, "where three notes are struck together");
        assert_eq!(
            window(&["G B", "G B D"], 0).1,
            Extent::Beat,
            "where a whole triad is struck after the beat"
        );
        assert_eq!(window(&["G B", "D F#", "A"], 0).1, Extent::Broken, "where the beat holds no triad");
        assert_eq!(window(&["G B", "A C"], 0).1, Extent::Beat, "where no one chord takes in the notes");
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

    /// Mozart, K. 331, ii, m. 80: over A, C♯ and E, the melody touches G♯ on the half beat and goes back to A. I⁷ in A
    /// takes in all four notes, but its seventh, G♯, only decorates the triad: it counts as a note outside the chord
    /// and as a member that does not sound, so I comes first. A seventh held over from the chord before that moves down
    /// is a real one, and the seventh of a dominant is one even where it only passes.
    #[test]
    fn a_nondominant_seventh_that_only_decorates_its_triad_is_apparent() {
        let sounding = [tpc("A"), tpc("C#"), tpc("E"), tpc("G#")];
        let fits = || fits_of_notes(&[sounding.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment = |notes| Moment {
            notes,
            spans: Spans::default(),
            keys: fits(),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let one = label("A", Quality::Major, "A");
        let one_seven = label("A", Quality::MajorSeventh, "A");
        for notes in [
            BeatNotes::with_ornaments(&sounding, &[tpc("G#")]),
            BeatNotes::with_rising(&sounding, &[tpc("G#")]),
        ] {
            let moment = moment(notes);
            let (triad, seventh) = (findings(&moment, &one), findings(&moment, &one_seven));
            assert_eq!(triad[0].outside, ["G#"]);
            assert_eq!(seventh[0].decorating, ["G#"]);
            assert_eq!(compare(&triad, &seventh), std::cmp::Ordering::Less);
            assert_eq!(deciding(&triad, &seventh).map(|s| s.comparison), Some(CHORD_TONES.id));
        }
        // Dichterliebe, no. 3, m. 3: over G and B, the line steps from B to A, or here from A to G♯.
        let apart = moment(BeatNotes::with_successions(&sounding, &[(tpc("A"), tpc("G#"))]));
        let seventh = &findings(&apart, &one_seven)[0];
        assert!(seventh.is_apart && seventh.decorating == ["G#"]);
        assert_eq!(compare(&findings(&apart, &one), &findings(&apart, &one_seven)), std::cmp::Ordering::Less);
        let held = moment(BeatNotes::of_notes(&sounding));
        assert_eq!(compare(&findings(&held, &one_seven), &findings(&held, &one)), std::cmp::Ordering::Less);
        let passing = BeatNotes::with_ornaments(&[tpc("A"), tpc("C#"), tpc("E"), tpc("G")], &[tpc("G")]);
        assert!(chord_tones(&passing, &label("A", Quality::DominantSeventh, "A")).decorating.is_empty());
    }

    /// Mozart, K. 284, iii, m. 165: B is held over A and leaps to E. V in D (A, C♯, E) and vi⁴₂ in D (B, D, F♯, A) each hear
    /// one of the notes outside, but vi⁴₂ is a seventh chord without its third and fifth, so V comes first. Of two
    /// readings that then count as many notes outside, the seventh chord comes later: over B♭, F, A, C and E♭, with no D
    /// (Schubert, "Das Wandern", m. 5), I⁷ in B♭ hears two notes outside and I three.
    #[test]
    fn an_incomplete_nondominant_seventh_chord_counts_one_more_note_outside() {
        let strictly = |notes: &BeatNotes, first: &Label, second: &Label| {
            compare(&[chord_tones(notes, first)], &[chord_tones(notes, second)])
        };
        let notes = BeatNotes::of_notes(&[tpc("A"), tpc("B"), tpc("E")]);
        let five = label("A", Quality::Major, "A");
        let six = label("B", Quality::MinorSeventh, "A");
        let found = chord_tones(&notes, &six);
        assert!(found.is_incomplete && found.outside == ["E"]);
        assert_eq!(chord_tones(&notes, &five).outside, ["B"]);
        assert_eq!(strictly(&notes, &five, &six), std::cmp::Ordering::Less);
        let notes = BeatNotes::of_notes(&["Bb", "C", "A", "F", "Eb"].map(tpc));
        let one = label("Bb", Quality::Major, "Bb");
        let seven = label("Bb", Quality::MajorSeventh, "Bb");
        assert_eq!(
            (chord_tones(&notes, &one).outside.len(), chord_tones(&notes, &seven).outside.len()),
            (3, 2)
        );
        assert_eq!(strictly(&notes, &one, &seven), std::cmp::Ordering::Less);
        // A dominant seventh chord may lack a member; so may a fully diminished one.
        let notes = BeatNotes::of_notes(&["G", "F"].map(tpc));
        assert!(!chord_tones(&notes, &label("G", Quality::DominantSeventh, "F")).is_incomplete);
        assert!(!chord_tones(&notes, &label("B", Quality::DiminishedSeventh, "F")).is_incomplete);
        assert!(chord_tones(&notes, &label("G", Quality::MinorSeventh, "F")).is_incomplete);
        assert!(chord_tones(&notes, &label("B", Quality::HalfDiminishedSeventh, "F")).is_incomplete);
    }

    /// C, E, G and A, the last line sounding G and going on as `after` says, one slice to a beat.
    fn seventh_going_on(after: &[(&str, i32)]) -> Vec<Slice> {
        let mut slices = beats(&vec!["A C E G"; after.len() + 1]);
        for (slice, &(name, by)) in slices[1..].iter_mut().zip(after) {
            let line = &mut slice.notes[3];
            (line.tpc, line.midi) = (tpc(name), line.midi + by);
        }
        slices
    }

    /// The seventh of A, C, E and G is G: down a tone to F it resolves, up to A or down a third to E it does not, also
    /// where it is held first, and held to the report point it tells nothing.
    #[test]
    fn a_seventh_goes_on_another_way_where_no_line_takes_it_down_by_step() {
        let is_unresolved =
            |after: &[(&str, i32)]| goes_on_but_not_down(&seventh_going_on(after), (0, 1), tpc("G"));
        assert!(!is_unresolved(&[("F", -2)]));
        assert!(!is_unresolved(&[("F#", -1)]));
        assert!(is_unresolved(&[("A", 2)]));
        assert!(is_unresolved(&[("E", -3)]));
        assert!(is_unresolved(&[("G", 0), ("A", 2)]));
        assert!(!is_unresolved(&[("G", 0)]), "held to the report point");
        let mut doubled = seventh_going_on(&[("A", 2)]);
        // A second line that sounds G and moves down to F.
        for (slice, (name, midi)) in doubled.iter_mut().zip([("G", 67), ("F", 65)]) {
            let line = SliceNote { tpc: tpc(name), midi, voice: 9, ..slice.notes[3] };
            slice.notes.push(line);
        }
        assert!(!goes_on_but_not_down(&doubled, (0, 1), tpc("G")));
    }

    /// In G, ii⁷ (A, C, E, G) whose seventh goes on another way takes in all four notes but counts one outside, as IV does,
    /// which leaves A; neither comes first by its chord tones, and no member counts as missing. The seventh of a dominant
    /// never counts so, and neither does that of a chord that comes later already.
    #[test]
    fn a_nondominant_seventh_that_goes_on_another_way_counts_one_more_note_outside() {
        let sounding = ["C", "E", "G", "A"].map(tpc);
        let two = label("A", Quality::MinorSeventh, "C");
        let four = label("C", Quality::Major, "C");
        let notes = BeatNotes::with_unresolved(&sounding, &[tpc("G")]);
        let found = chord_tones(&notes, &two);
        assert_eq!((found.outside_chord(), &found.unresolved[..]), ((1, false), &["G".to_string()][..]));
        assert_eq!(prefers(&found, &chord_tones(&notes, &four)), std::cmp::Ordering::Equal);
        assert_eq!(complete(&notes, &two), complete(&BeatNotes::of_notes(&sounding), &two));
        let resolved = BeatNotes::of_notes(&sounding);
        assert_eq!(chord_tones(&resolved, &two).outside_chord(), (0, false));
        let dominant = BeatNotes::with_unresolved(&["D", "F#", "A", "C"].map(tpc), &[tpc("C")]);
        let five = label("D", Quality::DominantSeventh, "D");
        assert_eq!(chord_tones(&dominant, &five).outside_chord(), (0, false));
        let incomplete = BeatNotes::with_unresolved(&["C", "G", "A"].map(tpc), &[tpc("G")]);
        assert_eq!(chord_tones(&incomplete, &two).outside_chord(), (1, true));
    }

    /// Beethoven, op. 130, ii, m. 70: over E♭, D♭ is held from the tonic chord before and G♭ sounds, but no B♭. iv⁷ in B♭
    /// minor stands in root position, lacks only its fifth, and its seventh is prepared, so it does not count as
    /// incomplete. In inversion, without its third as well, with a major seventh or with a seventh not heard before, it does.
    #[test]
    fn a_seventh_chord_in_root_position_may_lack_its_fifth_where_its_seventh_is_prepared() {
        let (sounding, before) = (["Eb", "Db", "Gb"].map(tpc), ["F", "Bb", "Db"].map(tpc));
        let prepared = BeatNotes::with_before(&sounding, &before);
        let is_incomplete = |notes: &BeatNotes, quality, bass: &str| {
            chord_tones(notes, &label("Eb", quality, bass)).is_incomplete
        };
        assert!(!is_incomplete(&prepared, Quality::MinorSeventh, "Eb"));
        assert!(is_incomplete(&prepared, Quality::MinorSeventh, "Gb"));
        assert!(is_incomplete(&BeatNotes::of_notes(&sounding), Quality::MinorSeventh, "Eb"));
        let bare = BeatNotes::with_before(&sounding[..2], &before);
        assert!(is_incomplete(&bare, Quality::MinorSeventh, "Eb"));
        let major = BeatNotes::with_before(&["Eb", "D", "G"].map(tpc), &["D", "F"].map(tpc));
        assert!(is_incomplete(&major, Quality::MajorSeventh, "Eb"));
    }

    /// The chords as `beats` gives them, each line moving to the nearest note of the name given.
    fn moving(chords: &[&str]) -> Vec<Slice> {
        let mut slices = beats(chords);
        for at in 0..slices.len() {
            for line in 0..slices[at].notes.len() {
                let before = if at > 0 { slices[at - 1].notes[line].midi } else { 60 };
                let note = &mut slices[at].notes[line];
                let up = (i32::from(pitch_class(note.tpc)) - before).rem_euclid(12);
                note.midi = before + if up > 6 { up - 12 } else { up };
            }
        }
        slices
    }

    /// How the chord tones of I in C stand on the first of the beats given, and how complete it is.
    fn over_c(chords: &[&str]) -> (Standing, Standing) {
        standing_first(chords, &label("C", Quality::Major, "C"))
    }

    /// The unit of the slices up to `end`, the first of which starts it, at the metric level given.
    fn from_start(end: usize, level: u8) -> Unit {
        Unit { onset: 0, end, is_held_into: false, level }
    }

    /// How a reading's chord tones stand on the first of the beats given, and how complete its chord is.
    fn standing_first(chords: &[&str], label: &Label) -> (Standing, Standing) {
        let heard = moving(chords);
        let notes = BeatNotes::in_window(&heard, from_start(1, 2));
        (chord_tones(&notes, label), complete(&notes, label))
    }

    fn stand_in(note: &str, member: &str) -> StandIn {
        StandIn { note: note.to_string(), member: member.to_string(), is_sixth: false }
    }

    /// Over C held in the bass, A falls to G (6–5): it stands for G, so I hears no note outside its chord and lacks none,
    /// as vi⁶, whose notes all sound. Before A is heard to move on it counts outside.
    #[test]
    fn a_note_that_moves_by_step_to_a_missing_member_over_the_same_bass_stands_for_it() {
        let (tones, whole) = over_c(&["C E A", "C E G"]);
        assert_eq!(
            (&tones.outside[..], &tones.stands_for[..]),
            (&["A".to_string()][..], &[stand_in("A", "G")][..])
        );
        assert_eq!(tones.outside_chord(), (0, false));
        assert_eq!((&whole.missing[..], whole.missing_members()), (&["G".to_string()][..], 0));
        assert_eq!(whole.stands_for, [stand_in("A", "G")]);
        let six = standing_first(&["C E A", "C E G"], &label("A", Quality::Minor, "C"));
        assert_eq!(prefers(&tones, &six.0), std::cmp::Ordering::Equal);
        assert_eq!(prefers(&whole, &six.1), std::cmp::Ordering::Equal);
        let (tones, whole) = over_c(&["C E A"]);
        assert_eq!((tones.outside_chord(), whole.missing_members()), ((1, false), 1));
        assert!(tones.stands_for.is_empty() && whole.stands_for.is_empty());
    }

    /// A step up counts as well, as in a retardation: B rises to C over E.
    #[test]
    fn a_note_that_rises_to_a_missing_member_stands_for_it() {
        let (tones, whole) = over_c(&["E G B", "E G C"]);
        assert_eq!(tones.stands_for, [stand_in("B", "C")]);
        assert_eq!((tones.outside_chord(), whole.missing_members()), ((0, false), 0));
    }

    /// A counts outside I in C where G already sounds with it; where the bass moves as A falls; where A falls onto a
    /// stronger beat; where a note outside the chord sounds as A falls; where only one member sounds, not the root; and where
    /// A enters after the beat has begun.
    #[test]
    fn a_note_outside_the_chord_counts_where_it_does_not_delay_a_member() {
        let stands = |slices: &[Slice], (onset, end): (usize, usize)| {
            let beat = Unit { onset, end, is_held_into: false, level: slices[onset].metric_level };
            !stand_ins(&BeatNotes::in_window(slices, beat), &label("C", Quality::Major, "C")).is_empty()
        };
        assert!(stands(&moving(&["C E A", "C E G"]), (0, 1)));
        assert!(!stands(&moving(&["C E G A", "C E G G"]), (0, 1)), "the member sounds already");
        assert!(!stands(&moving(&["C E A", "E E G"]), (0, 1)), "the bass moves");
        // The second beat of the bar is weaker than the third.
        assert!(!stands(&moving(&["C E G", "C E A", "C E G"]), (1, 2)), "onto a stronger beat");
        assert!(!stands(&moving(&["C E A", "C F G"]), (0, 1)), "a note outside the chord sounds");
        assert!(!stands(&moving(&["E B A", "E C G"]), (0, 1)), "one member, not the root");
        assert!(!stands(&moving(&["C E E", "C E A", "C E G"]), (0, 2)), "A enters after the beat has begun");
    }

    /// Over C, E and G rise to F and A: I moves on to IV⁶₄, whose root is not in the bass, so the chord changes and E and G
    /// count outside IV.
    #[test]
    fn two_notes_that_move_over_another_note_than_the_root_do_not_stand_for_members() {
        let (tones, _) = standing_first(&["C E G", "C F A"], &label("F", Quality::Major, "C"));
        assert!(tones.stands_for.is_empty());
        assert_eq!(tones.outside_chord(), (2, false));
    }

    /// The cadential six-four: over G, C and E fall to B and D. In V (G, B, D) neither counts as outside, but B and D count
    /// as missing, so that I⁶₄, whose notes all sound, comes first by the notes of its chord.
    #[test]
    fn two_notes_that_stand_for_members_leave_the_members_missing() {
        let chords = ["G C E", "G B D"];
        let (tones, whole) = standing_first(&chords, &label("G", Quality::Major, "G"));
        assert_eq!(tones.stands_for, [stand_in("C", "B"), stand_in("E", "D")]);
        assert_eq!(tones.outside_chord(), (0, false));
        assert!(whole.stands_for.is_empty());
        assert_eq!(whole.missing_members(), 2);
        let (_, one) = standing_first(&chords, &label("C", Quality::Major, "G"));
        assert_eq!(prefers(&one, &whole), std::cmp::Ordering::Less);
    }

    /// Chopin's op. 28 no. 20, m. 2, beat 3: over E♭, C sounds with G and D♭, in place of the fifth of V⁷ in A♭. Without the
    /// seventh the notes are only those of vi in first inversion, and with another note in the bass C is a plain note outside.
    #[test]
    fn a_sixth_above_the_root_takes_the_place_of_the_fifth_of_a_dominant() {
        let five = label("Eb", Quality::DominantSeventh, "Eb");
        let found = |notes: &[&str]| {
            let notes: Vec<Tpc> = notes.iter().map(|name| tpc(name)).collect();
            let notes = BeatNotes::of_notes(&notes);
            (chord_tones(&notes, &five).outside_chord().0, complete(&notes, &five).missing_members())
        };
        assert_eq!(found(&["Eb", "Db", "G", "C"]), (0, 0));
        assert_eq!(found(&["Eb", "Db", "G", "C", "Bb"]), (0, 0), "the fifth sounds after it");
        assert_eq!(found(&["Eb", "G", "C"]), (1, 2), "no seventh");
        assert_eq!(found(&["G", "Eb", "Db", "C"]), (1, 1), "no root in the bass");
    }

    /// Over A♭, C and G♭, F takes the place of E♭ in V of D♭ as it does in V⁷, which hears the G♭ too. I in A♭ is no dominant.
    #[test]
    fn a_sixth_takes_the_place_of_the_fifth_in_v_as_in_v7() {
        let notes = BeatNotes::of_notes(&["Ab", "Gb", "C", "F"].map(tpc));
        let found = |tonic: &str, quality: Quality| {
            let key = Key { tonic: tpc(tonic), mode: Mode::Major };
            let chord = Label::new(key, None, Chord::new(tpc("Ab"), quality), tpc("Ab"));
            let standing = chord_tones(&notes, &chord);
            (
                standing.stands_for.len(),
                standing.outside_chord().0,
                complete(&notes, &chord).missing_members(),
            )
        };
        assert_eq!(found("Db", Quality::DominantSeventh), (1, 0, 0));
        assert_eq!(found("Db", Quality::Major), (1, 1, 0));
        assert_eq!(found("Ab", Quality::Major), (0, 2, 1));
    }

    /// Over a C that stays in the bass, V⁷ and vii° in C hear it as one note outside them, which need not move on, and no other
    /// bass is asked for; under V⁷ of A it is none. Where the C comes in with the chord, it is no pedal point.
    #[test]
    fn a_tonic_that_stays_in_the_bass_is_a_pedal_point_under_a_dominant() {
        let against = |slices: &[Slice], root: &str, quality: Quality| {
            let beat = Unit { onset: 1, end: 2, is_held_into: false, level: slices[1].metric_level };
            let chord = Label::new(c_major(), None, Chord::new(tpc(root), quality), tpc(root));
            let notes = BeatNotes::in_window(slices, beat);
            let is_unconvincing = nonchord_tones(&notes, &chord).outside.contains(&"C".to_string());
            assert!(chord_tones(&notes, &chord).outside.contains(&"C".to_string()));
            (is_unconvincing, on_the_bass(&bass(&notes, &chord)))
        };
        let held = moving(&["C E G G", "C D F B"]);
        assert_eq!(against(&held, "G", Quality::DominantSeventh), (false, true));
        assert_eq!(against(&held, "B", Quality::Diminished), (false, true));
        assert_eq!(against(&held, "E", Quality::DominantSeventh), (true, false));
        assert_eq!(against(&moving(&["E G C C", "C D F B"]), "G", Quality::DominantSeventh), (true, false));
    }

    /// The sixth that stands in place of the fifth of a chord over F, in a key and perhaps applied to another, where the slices given
    /// make up one beat; and how many members count as missing.
    fn over_f(
        chords: &[&str],
        quality: Quality,
        (key, applied): (&str, Option<&str>),
    ) -> (Option<StandIn>, usize) {
        let major = |name: &str| Key::new(tpc(name), Mode::Major);
        let label = Label::new(major(key), applied.map(major), Chord::new(tpc("F"), quality), tpc("F"));
        let notes = BeatNotes::in_window(&moving(chords), from_start(chords.len(), 2));
        let (tones, whole) = (chord_tones(&notes, &label), complete(&notes, &label));
        assert_eq!(tones.in_place_of_fifth, whole.in_place_of_fifth);
        (whole.in_place_of_fifth.clone(), whole.missing_members())
    }

    /// Bach's chorale 59, m. 8, beat 4, without its E♭: over F and A, D comes in later. In V in B♭ it comes in place of the fifth, C,
    /// which does not count as missing, though it does not sound. The D still counts as outside the chord.
    #[test]
    fn a_sixth_that_comes_in_later_over_the_dominant_stands_in_place_of_the_fifth() {
        assert_eq!(over_f(&["F A F", "F A D"], Quality::Major, ("Bb", None)), (Some(stand_in("D", "C")), 0));
        let label = Label::new(
            Key::new(tpc("Bb"), Mode::Major),
            None,
            Chord::new(tpc("F"), Quality::Major),
            tpc("F"),
        );
        let notes = BeatNotes::in_window(&moving(&["F A F", "F A D"]), from_start(2, 2));
        assert_eq!(chord_tones(&notes, &label).outside_chord().0, 1);
        assert_eq!(complete(&notes, &label).missing, ["C"]);
    }

    /// Bach's chorale 59, m. 8, beat 4: F, A and E♭, then F, A and D. With the third and the seventh of V⁷ over its root, the D is the
    /// substituted sixth of a dominant seventh chord, wherever in the beat it comes in: it isn't counted outside the chord either, and the
    /// fifth that it replaces is discounted once.
    #[test]
    fn a_later_sixth_in_a_dominant_seventh_chord_is_its_substituted_sixth() {
        let b_flat = Key::new(tpc("Bb"), Mode::Major);
        let label = Label::new(b_flat, None, Chord::new(tpc("F"), Quality::DominantSeventh), tpc("F"));
        for chords in [["F A Eb F", "F A D F"], ["F A D F", "F A Eb F"]] {
            let notes = BeatNotes::in_window(&moving(&chords), from_start(2, 2));
            let whole = complete(&notes, &label);
            assert_eq!(whole.stands_for, [StandIn { is_sixth: true, ..stand_in("D", "C") }]);
            assert_eq!(whole.in_place_of_fifth, None);
            assert_eq!((chord_tones(&notes, &label).outside_chord().0, whole.missing_members()), (0, 0));
        }
    }

    /// The key decides whether a chord's fifth counts as missing, so a chord may explain more notes in one key than in another, and never
    /// more than as a dominant.
    #[test]
    fn a_chord_explains_the_most_notes_as_a_dominant() {
        let notes = [&["F A F", "F A D"], &["F A Eb", "F A D"], &["F A C", "F A D"]];
        let notes = notes.map(|chords| BeatNotes::in_window(&moving(chords), from_start(2, 2)));
        let spans = notes.each_ref().map(|_| spans::Spans::of(&moving(&["F A F", "F A D"]), 1));
        let mut differ = 0;
        for quality in [Quality::Major, Quality::Minor, Quality::DominantSeventh] {
            for (key, (notes, spans)) in
                (-12..12).flat_map(|key| notes.iter().zip(&spans).map(move |of| (key, of)))
            {
                let label =
                    |mode| Label::new(Key::new(key, mode), None, Chord::new(tpc("F"), quality), tpc("F"));
                for label in [Mode::Major, Mode::Minor].map(label) {
                    let judged = |label: &Label| spans::Judged::of(label, &chord_tones(notes, label));
                    let (here, most) = (judged(&label), judged(&cost::as_dominant(&label)));
                    for span in spans.iter() {
                        assert!(most.unexplained(span) <= here.unexplained(span), "{label:?}");
                        differ += usize::from(most.unexplained(span) < here.unexplained(span));
                    }
                }
            }
        }
        assert!(differ > 0);
    }

    /// It does so in a triad too, on the tonic as on the dominant, and the sixth may be minor.
    #[test]
    fn a_later_sixth_stands_in_place_of_the_fifth_of_a_triad() {
        let major = over_f(&["F A F", "F A D"], Quality::Major, ("F", None));
        assert_eq!(major, (Some(stand_in("D", "C")), 0));
        let minor = over_f(&["F Ab F", "F Ab Db"], Quality::Minor, ("F", None));
        assert_eq!(minor, (Some(stand_in("Db", "C")), 0));
    }

    /// Over another degree than the first and fifth the fifth is missing, unless the chord is applied to a key of which the degree is one
    /// of the two.
    #[test]
    fn a_later_sixth_stands_in_place_of_the_fifth_only_over_the_tonic_and_the_dominant() {
        let in_key = |key| over_f(&["F A F", "F A D"], Quality::Major, key);
        assert_eq!(in_key(("Eb", None)), (None, 1));
        assert_eq!(in_key(("Eb", Some("Bb"))), (Some(stand_in("D", "C")), 0));
    }

    /// A sixth that sounds as the beat begins may be a member of the chord on that bass, such as iii⁶, so the fifth is missing.
    #[test]
    fn a_sixth_there_from_the_start_of_the_beat_does_not_stand_in_place_of_the_fifth() {
        let found = over_f(&["F A D", "F A F"], Quality::Major, ("Bb", None));
        assert_eq!(found, (None, 1));
    }

    /// Where the fifth sounds too, nothing stands in its place, and nothing is missing.
    #[test]
    fn nothing_stands_in_place_of_a_fifth_that_sounds() {
        let found = over_f(&["F A Eb F", "F A D F", "F A C F"], Quality::DominantSeventh, ("Bb", None));
        assert_eq!(found, (None, 0));
    }

    /// The fourth above the bass doesn't stand in place of the fifth.
    #[test]
    fn only_a_sixth_stands_in_place_of_the_fifth() {
        let found = over_f(&["F A Eb F", "F A Bb F"], Quality::DominantSeventh, ("Bb", None));
        assert_eq!(found, (None, 1));
    }

    /// Over A, the third of the chord, D is no sixth above the bass, whether the reading has A in its bass or F.
    #[test]
    fn a_later_sixth_stands_in_place_of_the_fifth_only_over_the_root() {
        let b_flat = Key::new(tpc("Bb"), Mode::Major);
        let notes = BeatNotes::in_window(&moving(&["A F Eb F", "A F D F"]), from_start(2, 2));
        for bass in ["A", "F"] {
            let label = Label::new(b_flat, None, Chord::new(tpc("F"), Quality::DominantSeventh), tpc(bass));
            assert_eq!(complete(&notes, &label).in_place_of_fifth, None, "{bass} in the bass");
        }
    }

    /// Only a major or minor triad or a dominant seventh chord is heard so without its fifth: a major seventh chord is not.
    #[test]
    fn a_later_sixth_does_not_stand_in_place_of_the_fifth_of_another_seventh_chord() {
        let found = over_f(&["F A E F", "F A D F"], Quality::MajorSeventh, ("F", None));
        assert_eq!(found, (None, 1));
    }

    /// How a chord, its root, quality and bass, stands on the essential notes of the first `end` of the slices given.
    fn essential_in(key: Key, slices: &[Slice], end: usize, chord: (&str, Quality, &str)) -> Standing {
        let (root, quality, bass) = chord;
        let label = Label::new(key, None, Chord::new(tpc(root), quality), tpc(bass));
        essential_notes(&BeatNotes::in_window(slices, from_start(end, slices[0].metric_level)), &label)
    }

    fn c_major() -> Key {
        Key::new(tpc("C"), Mode::Major)
    }

    /// D, F and A sound on the beat, and a line passes from D over C to B: C is set aside, and IV in C, which takes it in, but
    /// leaves D outside, comes after ii. Before the C is heard to move on, it is no passing note, and nothing is told apart.
    #[test]
    fn a_chord_that_leaves_out_an_essential_note_of_the_beat_comes_later() {
        let slices = moving(&["D F A D", "D F A C", "D G G B"]);
        let two = essential_in(c_major(), &slices, 2, ("D", Quality::Minor, "D"));
        let four = essential_in(c_major(), &slices, 2, ("F", Quality::Major, "F"));
        assert_eq!(
            (&two.notes[..], &two.ornaments[..]),
            (&["D", "F", "A"].map(String::from)[..], &["C".to_string()][..])
        );
        assert!(two.outside.is_empty());
        assert_eq!(four.outside, ["D"]);
        assert_eq!(prefers(&two, &four), std::cmp::Ordering::Less);
        let unheard = essential_in(c_major(), &slices[..2], 2, ("F", Quality::Major, "F"));
        assert!(unheard.notes.is_empty() && !unheard.leaves_essential_notes());
    }

    /// C, E and A sound over C, with D passing, and A falls to G: A is an appoggiatura to I, which does not come later, but it
    /// does over another bass, E, and where A leaps on to C.
    #[test]
    fn an_appoggiatura_over_the_same_bass_does_not_put_a_chord_later() {
        let one = |after: &str, bass: &str| {
            let slices = moving(&["C E A C", "C E A D", after]);
            essential_in(c_major(), &slices, 2, ("C", Quality::Major, bass))
        };
        let leaning = one("C E G E", "C");
        assert_eq!(
            (&leaning.outside[..], &leaning.stands_for[..]),
            (&["A".to_string()][..], &[stand_in("A", "G")][..])
        );
        assert!(!leaning.leaves_essential_notes());
        assert!(one("C E G E", "E").leaves_essential_notes(), "over another bass");
        assert!(one("C E C E", "C").leaves_essential_notes(), "a leap");
    }

    /// Over C and E, with D passing, G♯ rises to A: it leans on the A of vi⁶ in C, where it lies outside the key, but not of i⁶
    /// in A minor, where it is a note of the key.
    #[test]
    fn a_note_outside_the_key_may_lean_up_by_a_semitone() {
        let slices = moving(&["C E G# C", "C E G# D", "C E A E"]);
        let six = |key: Key| essential_in(key, &slices, 2, ("A", Quality::Minor, "C"));
        let in_c = six(c_major());
        assert_eq!(in_c.stands_for, [stand_in("G#", "A")]);
        assert!(!in_c.leaves_essential_notes());
        assert!(six(Key::new(tpc("A"), Mode::Minor)).leaves_essential_notes());
    }

    /// A line alone runs C, D, E, A and falls to G: no bass sounds under it, so A leans on the G of I⁶ in C as of I.
    #[test]
    fn a_note_of_a_single_line_may_lean_on_a_chord_over_any_bass() {
        let slices = moving(&["C", "D", "E", "A", "G"]);
        for bass in ["C", "E"] {
            let one = essential_in(c_major(), &slices, 4, ("C", Quality::Major, bass));
            assert_eq!(
                (&one.notes[..], &one.outside[..]),
                (&["C", "E", "A"].map(String::from)[..], &["A".to_string()][..])
            );
            assert!(!one.leaves_essential_notes(), "over {bass}");
        }
    }

    /// G, C and E sound over G with D passing: the notes left are a six-four, so they tell no readings apart. Over C they do.
    #[test]
    fn a_six_four_left_without_the_ornaments_does_not_count() {
        let five = |first: &str, second: &str| {
            let slices = moving(&[first, second, "G B D E"]);
            essential_in(c_major(), &slices, 2, ("G", Quality::Major, "G"))
        };
        let six_four = five("G C E C", "G C E D");
        assert!(six_four.notes.is_empty() && !six_four.leaves_essential_notes());
        assert_eq!(five("C G E C", "C G E D").outside, ["C", "E"]);
    }

    /// The standings of a reading come in the order in which the comparisons decide.
    #[test]
    fn a_reading_stands_on_every_comparison_in_turn() {
        let moment = Moment {
            spans: Spans::default(),
            notes: BeatNotes::of_notes(&[tpc("G")]),
            keys: fits_of_notes(&[1 << pitch_class(tpc("G"))], 0),
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let found: Vec<&str> = super::standings(&moment, &[label("G", Quality::Major, "G")])[0]
            .iter()
            .map(|s| s.comparison)
            .collect();
        assert_eq!(found, COMPARISONS.iter().map(|c| c.id).collect::<Vec<_>>());
    }

    /// The names of a chord on a root in a key, by its own numeral and by way of the degrees, in the order in which `numeral` puts them.
    fn by_numeral(
        key: (&str, Mode),
        (root, quality): (&str, Quality),
        degrees: &[(&str, Mode)],
    ) -> Vec<String> {
        let key_of = |(tonic, mode): (&str, Mode)| Key::new(tpc(tonic), mode);
        let name = |degree| Label::new(key_of(key), degree, Chord::new(tpc(root), quality), tpc(root));
        let mut labels: Vec<Label> = degrees.iter().map(|&degree| name(Some(key_of(degree)))).collect();
        labels.push(name(None));
        let found: Vec<Standing> = labels.iter().map(|label| numeral(label, &labels)).collect();
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by(|&a, &b| prefers(&found[a], &found[b]));
        order.into_iter().map(|at| labels[at].figure()).collect()
    }

    #[test]
    fn a_chord_with_its_own_numeral_is_named_by_way_of_a_degree_after_it() {
        let degrees = [("G", Mode::Major), ("F", Mode::Major)];
        let names = by_numeral(("C", Mode::Major), ("C", Quality::Major), &degrees);
        assert_eq!(names, ["I", "V/IV", "IV/V"]);
    }

    #[test]
    fn the_seventh_degree_of_minor_may_as_well_be_the_dominant_of_the_third() {
        let names = by_numeral(("A", Mode::Minor), ("G", Quality::Major), &[("C", Mode::Major)]);
        assert_eq!(names, ["V/III", "VII"]);
    }

    #[test]
    fn a_chord_outside_the_scale_keeps_its_two_names_together() {
        let names = by_numeral(("G", Mode::Major), ("F", Quality::Major), &[("C", Mode::Major)]);
        assert_eq!(names, ["IV/IV", "bVII"]);
    }

    /// A half-diminished seventh chord on the leading tone counts with the dominants, one on the second degree does not.
    #[test]
    fn a_half_diminished_seventh_is_a_dominant_only_on_the_leading_tone() {
        let sounding = [tpc("F#"), tpc("A"), tpc("C"), tpc("E")];
        let notes = BeatNotes::with_ornaments(&sounding, &[tpc("E")]);
        let chord = Chord::new(tpc("F#"), Quality::HalfDiminishedSeventh);
        let of = |key: &str, mode| Label::new(Key::new(tpc(key), mode), None, chord, tpc("F#"));
        assert!(chord_tones(&notes, &of("G", Mode::Major)).decorating.is_empty());
        assert_eq!(chord_tones(&notes, &of("E", Mode::Minor)).decorating, ["E"]);
    }

    /// Beethoven, op. 18 no. 3, ii, m. 4: over C and G in the bass and B♭, the first violin strikes F again from the
    /// chord before and moves down to E and D. V⁷/V in B♭ (C, E, G, B♭) and vi⁴₃ in B♭ (G, B♭, D, F) each hear two notes
    /// outside their chord. The F and D outside C–E–G–B♭ move on by step; the C outside G–B♭–D–F is the bass at the
    /// start of the beat and leaps away, so V⁷/V comes first.
    #[test]
    fn a_strong_note_outside_the_chord_that_does_not_move_by_step_puts_a_reading_later() {
        let sounding = [tpc("C"), tpc("G"), tpc("Bb"), tpc("F"), tpc("E"), tpc("D")];
        let notes = BeatNotes::with_unconvincing(&sounding, &[tpc("C"), tpc("G"), tpc("Bb")]);
        let fits = fits_of_notes(&[sounding.iter().fold(0u16, |set, &n| set | 1 << pitch_class(n))], 0);
        let moment = Moment {
            notes,
            spans: Spans::default(),
            keys: fits,
            six_fours: SixFours::default(),
            returning: None,
            over_its_root: None,
        };
        let b_flat = Key::new(tpc("Bb"), Mode::Major);
        let of = |root: &str, quality, bass: &str| {
            Label::new(b_flat, None, Chord::new(tpc(root), quality), tpc(bass))
        };
        let dominant = findings(&moment, &of("C", Quality::DominantSeventh, "C"));
        let six = findings(&moment, &of("G", Quality::MinorSeventh, "Bb"));
        assert_eq!((dominant[0].outside.len(), six[0].outside.len()), (2, 2));
        assert!(dominant[2].outside.is_empty());
        assert_eq!(six[2].outside, ["C"]);
        assert_eq!(compare(&dominant, &six), std::cmp::Ordering::Less);
        assert_eq!(deciding(&dominant, &six).map(|s| s.comparison), Some(NONCHORD_TONES.id));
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
        assert_eq!(groups(&standing), [0, 0, 1, 1, 1]);
    }

    /// A slice one beat long for each chord, four to a bar, each chord's notes named from the lowest.
    fn beats(chords: &[&str]) -> Vec<Slice> {
        let note = |(voice, name): (usize, &str)| SliceNote {
            tpc: tpc(name),
            midi: 48 + voice as i32,
            attacked: true,
            onset_level: BEAT_LEVEL,
            part: 0,
            voice: voice as u16,
            melody: false,
        };
        let slice = |(index, names): (usize, &&str)| Slice {
            start: index as f64,
            duration: 1.0,
            notes: names.split(' ').enumerate().map(note).collect(),
            measure: index / 4,
            metric_level: [4, BEAT_LEVEL, 3, BEAT_LEVEL][index % 4],
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        chords.iter().enumerate().map(slice).collect()
    }

    /// The chords that come in in the first half bar, by their notes.
    /// Slices of a bar of two quarter-note beats, C, E and G held from the first over the second to its half, where the
    /// notes given are struck, as in Beethoven's op. 81a, i, m. 2: the second beat begins inside the first slice.
    fn held_over_a_beat(after: &str) -> Vec<Slice> {
        let mut slices = beats(&["C E G", after]);
        (slices[0].duration, slices[0].crossed) = (1.5, vec![1, BEAT_LEVEL]);
        (slices[1].start, slices[1].duration, slices[1].metric_level) = (slices[0].start + 1.5, 0.5, 1);
        slices
    }

    /// The first beat ends inside the slice held over the second, so A does not sound in it; the second takes in the notes
    /// held into it, which sounded just before it as well.
    #[test]
    fn a_beat_that_begins_inside_a_slice_ends_the_one_before() {
        let slices = held_over_a_beat("C E A");
        assert_eq!(unit(&slices, 0, BEAT_LEVEL).window(), (0, 1));
        let second = unit(&slices, 1, BEAT_LEVEL);
        assert_eq!((second.window(), second.is_held_into, second.level), ((0, 2), true, BEAT_LEVEL));
        let notes = BeatNotes::in_window(&slices, second);
        assert_eq!(notes.notes, ["C", "E", "G", "A"].map(tpc));
        assert_eq!(notes.before, ["C", "E", "G"].map(tpc));
    }

    /// A slice that starts in a beat and is held over the next is the last that sounds in it.
    #[test]
    fn a_beat_ends_with_the_slice_held_over_the_next() {
        let mut slices = beats(&["C E G", "D F A", "E G B"]);
        slices[1].metric_level = 1;
        slices[1].crossed = vec![BEAT_LEVEL];
        slices[2].metric_level = 1;
        assert_eq!(unit(&slices, 0, BEAT_LEVEL).window(), (0, 2));
        assert_eq!(unit(&slices, 1, BEAT_LEVEL).window(), (0, 2));
        assert_eq!(unit(&slices, 2, BEAT_LEVEL).window(), (1, 3));
        assert_eq!([0, 1, 2].map(|at| end_after(&slices, at, BEAT_LEVEL)), [2, 3, 3]);
    }

    /// Where no chord comes in, the last before is named only while the notes still belong to it.
    #[test]
    fn a_chord_gone_by_is_not_named() {
        let named = |chords: &[&str]| {
            let slices = beats(chords);
            KeyFits::of_slices(&slices, slices.len() - 1, slices.len() - 1).chords.len()
        };
        assert_eq!(named(&["C E G", "C E G", "C E G", "C E G"]), 1);
        assert_eq!(named(&["C E G", "C E G", "C G", "C G"]), 1);
        assert_eq!(named(&["C E G", "C E G", "D A", "D A"]), 0);
        // As in Bach's Prelude in C (WTC I), mm. 5-6: the C that sounds at the moment belongs to the chord before, but the
        // notes that follow in the half bar do not.
        let slices = beats(&["C E A", "C E A", "C", "C D"]);
        assert!(KeyFits::of_slices(&slices, 2, 3).chords.is_empty());
    }

    /// A chord struck off the beat and held over the next comes in once, and one held over a beat does not come in again.
    #[test]
    fn a_chord_held_onto_a_beat_counts_once() {
        let mut syncopated = beats(&["C E G", "G B D", "C E G"]);
        syncopated[1].metric_level = 1;
        assert_eq!(chords::heard(&syncopated).len(), 1);
        syncopated[1].crossed = vec![BEAT_LEVEL];
        let slices: Vec<usize> = chords::heard(&syncopated).iter().map(|heard| heard.slice).collect();
        assert_eq!(slices, [0, 1, 2]);
        assert_eq!(chords::heard(&held_over_a_beat("C E G")).len(), 1);
    }

    fn chords_heard(slices: &[Slice]) -> Vec<String> {
        let named = |heard: &HeardChord| {
            heard.chord.members().map(crate::pitch::tpc_name).collect::<Vec<_>>().join(" ")
        };
        KeyFits::of_slices(slices, 0, slices.len() - 1).chords.iter().map(named).collect()
    }

    /// G, B and D on both beats of a half bar count as one chord, also where F joins them on the second.
    #[test]
    fn a_chord_that_goes_on_counts_once() {
        assert_eq!(chords_heard(&beats(&["G B D", "B D G"])), ["G B D"]);
        assert_eq!(chords_heard(&beats(&["G B D", "G B D F"])), ["G B D"]);
        assert_eq!(chords_heard(&beats(&["G B D", "C E G"])), ["G B D", "C E G"]);
        let long = chords::heard(&beats(&["G B D", "G B D", "G B D", "G B D"]));
        assert_eq!(long.len(), 1, "nor does it count again in the next half bar");
    }

    /// Schubert, "Ständchen", m. 44: B begins the bar and D, F♯ and B are struck a tenth above it on the second beat. They fill in the
    /// chord over B, so B minor over D is charged for its bass. A third above, the bass has gone on to D itself, and where G sounds
    /// low in between, the chord over B is over.
    #[test]
    fn a_low_note_goes_on_as_the_bass_beneath_a_broken_chord() {
        let beneath = |low: i32, between: &str, offered: &[&str]| {
            let mut slices = moving(&["B F# B D", &format!("{between} F# B D"), "D F# B D"]);
            for (at, (slice, midi)) in slices.iter_mut().zip([low, 45, 50]).enumerate() {
                slice.metric_level = if at == 0 { BEAT_LEVEL + 2 } else { BEAT_LEVEL };
                slice.notes[0].midi = midi;
            }
            let notes = BeatNotes::in_window(&slices, unit(&slices, 2, BEAT_LEVEL));
            let offered: Vec<Label> = offered.iter().map(|bass| label("B", Quality::Minor, bass)).collect();
            let found =
                offered.iter().map(|one| going_on_beneath(&notes, one, &offered).map(|bass| bass.note));
            found.collect::<Vec<_>>()
        };
        let b = Some(tpc("B"));
        assert_eq!(beneath(35, "D", &["B", "D"]), [b, b]);
        assert_eq!(beneath(35, "D", &["D"]), [None], "no reading over B to prefer");
        assert_eq!(beneath(47, "D", &["B", "D"]), [None, None]);
        assert_eq!(beneath(35, "G", &["B", "D"]), [None, None]);
    }

    /// Mozart, K. 310, iii, m. 90: G, B and F sound over G after B on the beat. The chord over B is named in A minor alone, as it goes on
    /// from the beat. The G that sounds speaks for the chord over G in C major too.
    #[test]
    fn the_bass_that_sounds_speaks_for_the_chord_in_every_key() {
        let name = |tonic, mode, bass| {
            Label::new(
                Key::new(tpc(tonic), mode),
                None,
                Chord::new(tpc("G"), Quality::DominantSeventh),
                tpc(bass),
            )
        };
        let (major, minor) = (Mode::Major, Mode::Minor);
        let labels = [name("C", major, "G"), name("A", minor, "G"), name("A", minor, "B")];
        let notes = BeatNotes { sounding: Some(tpc("G")), ..BeatNotes::of_notes(&["B", "G", "F"].map(tpc)) };
        assert_eq!(sounding_beside(&notes, &labels, &[false, false, true]), [Some(tpc("G")); 3]);
        assert_eq!(sounding_beside(&notes, &labels, &[false; 3]), [None; 3]);
    }

    /// Mozart, K. 457, i, m. 63: the left hand breaks E♭ major into the eighths E♭–B♭–G–B♭ under E♭. The E♭ begins the bar and lies lowest,
    /// so it goes on as the bass on the second beat, where G is lowest. In quarters, the bass would have gone on to G itself.
    #[test]
    fn a_quick_broken_chord_keeps_the_bass_that_begins_it() {
        let over = ["Eb", "G"].map(|bass| label("Eb", Quality::Major, bass));
        let beneath = |notes: &[&str], basses: &[i32], levels: &[u8]| {
            let mut slices = moving(notes);
            for ((slice, midi), level) in slices.iter_mut().zip(basses).zip(levels) {
                slice.metric_level = *level;
                slice.notes[0].midi = *midi;
            }
            let now = slices.len() - 1;
            let notes = BeatNotes::in_window(&slices, unit(&slices, now, BEAT_LEVEL));
            going_on_beneath(&notes, &over[1], &over).map(|bass| bass.note)
        };
        let (downbeat, beat, off) = (BEAT_LEVEL + 2, BEAT_LEVEL, BEAT_LEVEL - 1);
        assert_eq!(
            beneath(&["Eb Eb", "Bb Eb", "G Eb"], &[51, 58, 55], &[downbeat, off, beat]),
            Some(tpc("Eb"))
        );
        assert_eq!(beneath(&["Eb Eb", "G Eb"], &[51, 55], &[downbeat, beat]), None);
    }

    /// Mozart, K. 281, iii, m. 13: E♭, G and B♭ sound on the downbeat, and F and D a ninth above that E♭ on the third beat. The E♭ belongs
    /// to IV in B♭, not to a V⁷ broken up over it.
    #[test]
    fn a_low_note_struck_with_another_chord_does_not_go_on_as_the_bass() {
        let beneath = |first: &str| {
            let mut slices = moving(&[first, "F D F"]);
            for (at, (slice, midi)) in slices.iter_mut().zip([39, 53]).enumerate() {
                slice.metric_level = if at == 0 { BEAT_LEVEL + 2 } else { BEAT_LEVEL };
                slice.notes[0].midi = midi;
            }
            let notes = BeatNotes::in_window(&slices, unit(&slices, 1, BEAT_LEVEL));
            let over = ["Eb", "F"].map(|bass| label("F", Quality::DominantSeventh, bass));
            going_on_beneath(&notes, &over[1], &over).map(|bass| bass.note)
        };
        assert_eq!(beneath("Eb G Bb"), None);
        assert_eq!(beneath("Eb A C"), Some(tpc("Eb")));
    }

    /// C begins the bar in the bass, and E and G follow on weaker beats: I in C keeps its bass, and comes before I⁶₄. Where F
    /// sounds in the bass between them, or G
    /// begins the bar, the chord over C is not the one that goes on; and I⁶ over E is heard for itself.
    #[test]
    fn a_bass_that_moves_through_one_chord_goes_on_from_the_bars_strong_beat() {
        let on = |basses: [&str; 3]| {
            let mut slices =
                moving(&basses.map(|bass| [bass, "C", "E", "G"].join(" ")).each_ref().map(String::as_str));
            for (at, (slice, midi)) in slices.iter_mut().zip([36, 38, 40]).enumerate() {
                slice.metric_level = if at == 0 { BEAT_LEVEL + 2 } else { BEAT_LEVEL };
                slice.notes[0].midi = midi;
            }
            let beat = unit(&slices, 2, BEAT_LEVEL);
            let notes = BeatNotes::in_window(&slices, beat);
            on_the_bass(&bass(&notes, &label("C", Quality::Major, "C")))
        };
        assert!(on(["C", "E", "G"]));
        assert!(!on(["C", "F", "G"]));
        assert!(!on(["C", "G", "E"]));
        assert!(!on(["G", "E", "G"]));
    }

    /// The slices of one beat, the second half of it off the beat, each chord's notes named from the lowest.
    fn halves(chords: [&str; 2]) -> Vec<Slice> {
        let mut slices = beats(&chords);
        slices[1].metric_level = 1;
        slices
    }

    /// Beethoven, op. 18 no. 5, ii, m. 60: C♯ leans on D over F♯ and A, so the chord is D major, not F♯ minor. A note that
    /// makes no chord is resolved too, as a suspension is; but not where the bass moves with it.
    #[test]
    fn a_note_that_leans_counts_for_the_note_it_moves_to() {
        let mut slices = halves(["F# A C#", "F# A D"]);
        slices[1].notes[2].midi = slices[0].notes[2].midi + 1;
        assert_eq!(chords_heard(&slices), ["D F# A"]);
        assert_eq!(chords_heard(&slices[..1]), ["F# A C#"], "D is not yet heard");
        let mut suspended = halves(["G C D", "G B D"]);
        suspended[1].notes[1].midi = suspended[0].notes[1].midi - 1;
        assert_eq!(chords_heard(&suspended), ["G B D"]);
        let mut moving = halves(["F# A C#", "D A D"]);
        moving[1].notes[2].midi = moving[0].notes[2].midi + 1;
        assert_eq!(chords_heard(&moving), ["F# A C#"]);
    }

    /// G⁷ on the second beat of a half bar counts a third as much for C major as C major's tonic would; off the beat, only its
    /// notes count.
    #[test]
    fn a_chord_on_a_beat_counts_by_its_steps_from_the_tonic() {
        let on_beat = beats(&["G B", "G B D F"]);
        let mut off_beat = on_beat.clone();
        off_beat[1].metric_level = 1;
        let fit = |slices: &[Slice]| KeyFits::of_slices(slices, 0, 1).fits[key_index(0, Mode::Major)];
        assert!((fit(&on_beat) - fit(&off_beat) + 3f64.ln()).abs() < 1e-9);
    }

    /// D minor and E major, then A major over its root: after E, the tonic of A minor with its third raised, C having sounded
    /// before. It stays so where D minor follows the cadence. Where the major mode goes on, or where no dominant came before,
    /// it is no raised tonic, and neither is it where C♯ sounded before.
    #[test]
    fn a_minor_key_s_tonic_after_its_dominant_may_have_its_third_raised() {
        let a_minor = key_index(9, Mode::Minor);
        let (am, dm, e, a) = ("A C E", "D F A", "E G# B", "A C# E");
        let is_raised = |chords: &[&str]| {
            let slices = beats(chords);
            let label = label("A", Quality::Major, "A");
            KeyFits::of_slices(&slices, 4, slices.len() - 1).is_raised_tonic(&label, a_minor)
        };
        assert!(is_raised(&[am, dm, e, e, a]));
        assert!(is_raised(&[am, dm, e, e, a, a, dm]));
        assert!(!is_raised(&[am, dm, e, e, a, a, "B D F#"]), "A major goes on");
        assert!(!is_raised(&[am, dm, dm, dm, a]), "no dominant came before");
        assert!(!is_raised(&[a, dm, e, e, a]), "the last third above A was major");
        assert!(!is_raised(&[am, dm, e, e, "C# E A"]), "it stands over its third");
        assert!(!is_raised(&[am, dm, e, e, a, "D# F# A C", e]), "vii°7/V holds C in A major as well");
        assert!(!is_raised(&[am, dm, e, e, a, "E B", a, dm]), "C# sounds again before F");
        assert!(is_raised(&[am, dm, e, e, a, "A C# E G", dm]), "the seventh doesn't leave the triad");
    }

    /// The raised third counts for A minor as its third does, and the triad as its tonic: A minor fits E major and A major as
    /// well as it fits E major and A minor.
    #[test]
    fn the_raised_third_counts_as_the_third_degree() {
        let a_minor = key_index(9, Mode::Minor);
        let fit = |last: &str| {
            let slices = beats(&["A C E", "D F A", "E G# B", "E G# B", last]);
            KeyFits::of_slices(&slices, 4, 4).fits[a_minor]
        };
        assert!((fit("A C# E") - fit("A C E")).abs() < 1e-9);
    }

    /// Heard up to the first beat, the chord on the second has not begun.
    #[test]
    fn a_chord_after_the_report_point_does_not_count() {
        let slices = beats(&["G B", "G B D F"]);
        assert!(chords_heard(&slices[..1]).is_empty());
        assert_eq!(chords_heard(&slices), ["G B D F"]);
    }

    /// D⁷ and C♯ major: D⁷ is V⁷ in G and V⁷/V in C, and C♯ major is foreign to both keys.
    #[test]
    fn the_finding_names_the_chords_of_the_moment_s_segment_in_the_key() {
        let fits = KeyFits::of_slices(&beats(&["D F# A C", "C# E# G#"]), 0, 1);
        let mut label = label("D", Quality::DominantSeventh, "D");
        let found = |label: &Label| -> Vec<_> {
            key_fit(&fits, label).chords.into_iter().map(|chord| (chord.figure, chord.place)).collect()
        };
        assert_eq!(found(&label), [(Some("V7".to_string()), "pulling"), (None, "foreign")]);
        label.key = Key::new(tpc("C"), Mode::Major);
        assert_eq!(found(&label)[0], (Some("V7/V".to_string()), "applied"));
    }

    /// Whether the music is resolving into the major key of `tonic` rather than that of `rival`, which fits it better, at beat
    /// `now` of the chords given, heard to the end of a phrase at beat `end`.
    fn is_resolving(chords: &[&str], (now, end): (usize, usize), tonic: &str, rival: &str) -> bool {
        let slices = beats(chords);
        let index = |name: &str| key_index(pitch_class(tpc(name)), Mode::Major);
        let is_before = |a: usize, b: usize| a == index(rival) && b != a;
        let found: [Option<usize>; KEYS] =
            resolution::resolving(&slices, (now, end), &chords::heard(&slices), is_before);
        found[index(tonic)] == Some(index(rival))
    }

    /// Mozart, K. 284, iii, m. 236, in outline: A major stands between G♯ and E⁷–A. Of D and A, A is the one whose dominant
    /// next reaches its tonic, and G♯, which only it holds, is the last note to tell them apart.
    #[test]
    fn a_key_the_music_is_resolving_into_comes_just_before_a_related_one() {
        let chords = ["D F# A", "E G# B", "A C# E", "E G# B D", "A C# E", "A C# E G"];
        assert!(is_resolving(&chords, (2, 4), "A", "D"));
        assert!(!is_resolving(&chords, (2, 5), "A", "D"), "G has come back");
        assert!(!is_resolving(&chords, (0, 4), "A", "D"), "no note tells the keys apart by then");
        assert!(!is_resolving(&chords, (2, 4), "D", "A"));
        assert!(!is_resolving(&["E G# B", "A C# E", "D F# A"], (2, 2), "A", "D"), "A has gone on to D");
    }

    /// Bach's chorale 307, m. 10, in outline: a phrase closes on D minor, and G goes to C only in the next, which says nothing
    /// of the key at the close.
    #[test]
    fn a_resolution_after_the_end_of_the_phrase_does_not_count() {
        let chords = ["G B D", "A C E", "D F A", "C E G", "G B D", "C E G"];
        assert!(is_resolving(&chords, (2, 5), "C", "F"));
        assert!(!is_resolving(&chords, (2, 2), "C", "F"));
    }
}
