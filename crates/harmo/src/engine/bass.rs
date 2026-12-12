//! The bass of a chord segment, from which its inversion is read.
//!
//! The engine hands every chord tone a segment hears to the `Bass` rules, which keep the evidence
//! below and decide the bass note. With no bass rule a segment has no bass, and its chord is read
//! in root position. The rules may also hear rival bass notes for the same chord and span; the
//! engine opens each rival as a separate hearing of the chords once it differs from the bass,
//! scored below the hearing that follows the bass by the weight of the rule that hears the rival.

use super::chord::hooks::RivalKind;
use crate::pitch::Tpc;

/// The most rival bass notes the rules may hear for one segment.
pub const RIVALS: usize = 3;

/// The weakest metric level at which the lowest note of a slice may be a segment's bass: any beat.
pub const BEAT_LEVEL: u8 = 2;

/// The bass evidence gathered while a segment is extended slice by slice, kept by the bass rules.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bass {
    /// The lowest chord tone heard so far, as (MIDI number, spelling).
    pub lowest: Option<(i32, Tpc)>,
    /// The chord member of the lowest chord tone: 0 = root, 1 = third, 2 = fifth, 3 = seventh.
    pub lowest_member: usize,
    /// Whether the lowest chord tone has been an accented bass note.
    pub lowest_accented: bool,
    /// The lowest root that has been an accented bass note.
    pub accented_root: Option<(i32, Tpc)>,
    /// The lowest chord tone of the segment's opening slice.
    pub opening: Option<(i32, Tpc)>,
    /// The chord tone struck as the lowest note on every strong beat of the segment so far.
    pub restruck: Option<(i32, Tpc)>,
    /// How many strong beats `restruck` has been struck on.
    pub strikes: u8,
    /// The lowest chord tone whose attacks `lower_attacks` counts, as a MIDI number.
    pub lower: Option<i32>,
    /// How often that tone has been struck since it became the lowest.
    pub lower_attacks: u8,
    /// The lowest chord tone heard so far in the bass part: in each slice, the sounding part
    /// lowest in score order, such as a quartet's cello, whatever part sounds lowest.
    pub part_lowest: Option<(i32, Tpc)>,
    /// The bass note that gives the segment's inversion, as the bass rules decided it.
    pub note: Option<(i32, Tpc)>,
    /// The rival bass notes the rules hear for the same chord and span, in a fixed order.
    pub rivals: [Option<(i32, Tpc)>; RIVALS],
    /// Which bass the segment follows: 0 for the bass, or 1 plus the index of a rival.
    pub follows: u8,
    /// How much a hypothesis loses by following a rival rather than the bass:
    /// the weight of the rule that hears the rivals.
    pub rival_cost: f32,
    /// How the rivals relate to the bass, which decides where the hypotheses that read a segment
    /// following a rival are held: in the beam, or beside it at another level of detail.
    pub rival_kind: RivalKind,
    /// Bit i is set once chord member i may be the segment's bass: it has been the lowest note of the segment's
    /// opening slice or of a slice on a beat, where no lower bass is still held (`memory::bass`). The lowest note
    /// between beats belongs to a figure, and one that a leap sets above the bass to an inner voice, not to the
    /// bass line (Kostka, Payne and Almén 2023, p. 115).
    pub possible: u8,
    /// For each member that may be the bass, the MIDI number of the note that last made it so.
    pub possible_midi: [u8; 4],
    /// Whether the segment's bass is one answer among the members that may be the bass, held while the
    /// segment goes on, rather than the bass the rules decide (the search that holds a listener state).
    pub follows_answer: bool,
    /// The bass the rules decide, where the segment follows an answer.
    pub decided: Option<(i32, Tpc)>,
}

/// A chord tone sounding in a slice, with where it falls.
pub struct BassNote {
    pub midi: i32,
    pub tpc: Tpc,
    /// The chord member: 0 = root, 1 = third, 2 = fifth, 3 = seventh.
    pub member: usize,
    /// Whether the note is the slice's lowest note.
    pub is_slice_bass: bool,
    /// Whether the note starts with the slice rather than sounding on from before it.
    pub attacked: bool,
    /// Whether the note belongs to the slice's bass part, the sounding part lowest in score order.
    pub is_bass_part: bool,
    /// The metric level at which the slice starts.
    pub metric_level: u8,
    /// Whether the slice opens the segment.
    pub opens_segment: bool,
}

impl Bass {
    /// Returns the evidence with one more chord tone heard among the members that may be the bass, given whether
    /// the listener still holds a lower bass than the notes sounding (`BassMemory::remembered`).
    pub fn hear_possible(mut self, note: &BassNote, remembered: bool) -> Bass {
        let is_bass = note.is_slice_bass && !remembered;
        if is_bass && (note.opens_segment || note.metric_level >= BEAT_LEVEL) {
            self.possible |= 1 << note.member;
            self.possible_midi[note.member] = note.midi.clamp(0, 127) as u8;
        }
        self
    }

    /// Returns the bass note that gives the segment's inversion.
    pub fn note(&self) -> Option<(i32, Tpc)> {
        self.note
    }

    /// Returns the bass evidence of a segment for each rival that is spelled differently from the
    /// bass now but was not in the evidence `before`, one per spelling, each following its rival.
    /// A segment that already follows a rival opens none.
    pub fn new_rivals(&self, before: &Bass) -> Vec<Bass> {
        let spelling = |note: Option<(i32, Tpc)>| note.map(|(_, tpc)| tpc);
        let differs = |bass: &Bass, index: usize| {
            bass.rivals[index].is_some() && spelling(bass.rivals[index]) != spelling(bass.note)
        };
        let mut opened: Vec<Bass> = Vec::new();
        for index in 0..RIVALS {
            let is_new = differs(self, index) && !differs(before, index);
            let is_repeat = opened.iter().any(|b| spelling(b.note) == spelling(self.rivals[index]));
            if self.follows == 0 && is_new && !is_repeat {
                opened.push(Bass { note: self.rivals[index], follows: index as u8 + 1, ..*self });
            }
        }
        opened
    }
}
