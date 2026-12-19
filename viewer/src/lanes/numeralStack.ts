import type { ChordOffer, HeldSegment, JointOffer, Offered, Reading } from "../analysisDocument";
import type { Selection } from "../selection";
import { BASS_AT_MOMENT_WORDS, beatFigureHint } from "../wording/beatFigureWords";
import { detailWords } from "../wording/detailWords";
import { withOpenNote } from "../wording/openNote";
import { isSameReading, readingBeside, readingInKey } from "../wording/readingWords";
import type { LaneBox } from "./lane";

/** The reading at the top of a stack, with what selecting it shows. */
export interface StackTop {
  segment: HeldSegment;
  selection: Selection;
  hint: string;
  /** The label, when it is more than the Roman numeral: a reading in another key than the Key lane shows names its key. */
  label?: string;
  /** The reading heard at the time, where the reading ranked first at the end differs from it. */
  before?: Reading;
}

/** The stretch of music that a stack lies under, the readings offered for it, and what selecting each shows. */
export interface StackPlace {
  start: number;
  end: number;
  offered: Offered;
  select(offer: number): Selection;
  selectBeat(chord: number): Selection;
}

/** An offered reading with its index among the readings offered at its place. */
export interface IndexedOffer {
  offer: JointOffer;
  index: number;
}

/** Returns the readings offered at a place that differ from a given one, in the order offered. */
export function offersBeside(offered: Offered, top: Reading): IndexedOffer[] {
  return offered.joint
    .map((offer, index) => ({ offer, index }))
    .filter(({ offer }) => !isSameReading(offer.reading, top));
}

/**
 * Reports whether an offered reading keeps a span open to interpretation, as the engine decides it:
 * it is held at the same level of detail.
 * A reading recalled from those offered at the time is not held now.
 */
export function keepsOpen(offer: JointOffer): boolean {
  return !offer.detail && !offer.recalled;
}

/** Reports whether a chord offered is a figure that no reading holds in this form, added beside the readings. */
function isAddedFigure(chord: ChordOffer): boolean {
  return (
    chord.heard_at_beat ||
    chord.rootless === true ||
    chord.subdominant_sixth === true ||
    chord.without_seventh === true ||
    chord.arpeggiated_bass === true ||
    chord.bass_at_moment === true
  );
}

/**
 * Returns the figures heard at the beat, the other spellings of the dominant, the supertonic sixths beside the
 * subdominant, the triads without their silent seventh, the chords over the other note of an arpeggiated bass and those over the bass sounding at the moment among the chords offered at a place, with their index among those chords, leaving out those that the
 * Roman-numeral readings offered there already give.
 */
export function beatFigures(offered: Offered): { chord: ChordOffer; index: number }[] {
  return (offered.chords ?? [])
    .map((chord, index) => ({ chord, index }))
    .filter(({ chord }) => isAddedFigure(chord) && chord.heard_as !== undefined)
    .filter(
      ({ chord }) => !offered.joint.some((offer) => isSameReading(offer.reading, chord.heard_as!)),
    );
}

/**
 * Builds the boxes of the readings offered under a first-ranked reading, one per row from the first row down:
 * first those that keep the place open, which join the reading ranked first at the end in one block, then the rest,
 * and last the figure heard at the beat.
 */
export function boxesUnder(place: StackPlace, top: Reading): LaneBox[] {
  const others = offersBeside(place.offered, top);
  const joined = others.filter(({ offer }) => keepsOpen(offer));
  const apart = others.filter((other) => !joined.includes(other));
  const box = (other: IndexedOffer, isJoined: boolean): LaneBox => {
    const isClose = isJoined || keepsOpen(other.offer);
    return {
      start: place.start,
      end: place.end,
      label: readingBeside(other.offer.reading, top.key),
      hint: isJoined ? withOpenNote(offerHint(other.offer), "readings") : offerHint(other.offer),
      uncertain: false,
      texture: other.offer.detail ? "dashed" : "plain",
      strength: isClose ? "level" : "far",
      block: isJoined ? (other === joined.at(-1) ? "last" : "middle") : undefined,
      selection: place.select(other.index),
      reading: other.offer.reading,
    };
  };
  return [
    ...joined.map((other) => box(other, true)),
    ...apart.map((other) => box(other, false)),
    ...beatBoxes(place, top),
  ];
}

/** Builds the box of each figure heard at the beat that the reading ranked first at the end does not already name. */
function beatBoxes(place: StackPlace, top: Reading): LaneBox[] {
  return beatFigures(place.offered).flatMap(({ chord, index }) => {
    const heard = chord.heard_as!;
    if (isSameReading(heard, top)) return [];
    return [
      {
        start: place.start,
        end: place.end,
        label: readingBeside(heard, top.key),
        hint: beatFigureHint(chord),
        uncertain: false,
        texture: "plain",
        strength: "close",
        look: "beat",
        selection: place.selectBeat(index),
        reading: heard,
      },
    ];
  });
}

/** Says what an offered reading is. */
export function offerHint(offer: JointOffer): string {
  if (offer.recalled) return `${readingInKey(offer.reading)}, ${RECALLED_WORDS}`;
  const detail = offer.detail ? [detailWords(offer.detail)] : [];
  const beat = offer.heard_at_beat ? ["as heard at the beat"] : [];
  const named = offer.named_by_evidence ? ["the chord and key that the notes heard support"] : [];
  const moment = offer.bass_at_moment ? [BASS_AT_MOMENT_WORDS] : [];
  return [readingInKey(offer.reading), ...beat, ...named, ...moment, ...detail].join(", ");
}

/** Says what a reading recalled from those offered at the time is. */
export const RECALLED_WORDS = "the key in which the chord was first heard";

/** Builds the box of the reading at the top of a stack: open when readings under it keep it open. */
export function topBox(top: StackTop, isOpen: boolean, isJoined: boolean): LaneBox {
  return {
    start: top.segment.start,
    end: top.segment.end,
    label: top.label ?? top.segment.reading.figure,
    hint: isOpen && isJoined ? withOpenNote(top.hint, "readings") : top.hint,
    uncertain: isOpen,
    texture: "plain",
    strength: "level",
    block: isOpen ? (isJoined ? "first" : "only") : undefined,
    revised: top.before !== undefined || undefined,
    before: top.before,
    selection: top.selection,
    reading: top.segment.reading,
  };
}
