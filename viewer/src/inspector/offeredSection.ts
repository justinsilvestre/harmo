import type { ChordOffer, JointOffer, Offered, Reading } from "../analysisDocument";
import { el } from "../dom/element";
import { beatFigures } from "../lanes/numeralStack";
import { BASS_AT_MOMENT_TAG } from "../wording/beatFigureWords";
import { chordSymbol } from "../wording/chordSymbol";
import { offeredNote } from "../wording/countSentences";
import { countWords, listWords } from "../wording/grammar";
import { gapWords, isSameReading, readingInKey } from "../wording/readingWords";
import { section } from "./parts";

/** One of the readings listed for a place: the top one, another by its index, or a figure heard at the beat. */
export type OfferedChoice = { offer: number | null } | { beat: number };

/** What the list of readings offered at a place shows, and what choosing one does. */
export interface OfferedView {
  offered: Offered;
  /** The reading at the top of the stack here, with what the list calls it, such as "ranked first". */
  top: Reading;
  topTag: string;
  selected: OfferedChoice;
  /** How long after the chord began the readings were taken, in quarter notes. */
  lag: number;
  /** The readings offered when the chord was first heard, where those listed are taken later. */
  atTheTime?: { offered: Offered; lag: number };
  choose(choice: OfferedChoice): void;
}

/**
 * Lists the Roman-numeral readings offered at a place, the strongest first, with the selected one marked,
 * and after them the figure heard at the beat.
 */
export function offeredSection(view: OfferedView): HTMLElement {
  const { offered, top, selected } = view;
  const isOffered = offered.joint.some((offer) => isSameReading(offer.reading, top));
  const rows = offered.joint.map((offer, index) => {
    const isTop = isSameReading(offer.reading, top);
    const choice = { offer: isTop ? null : index };
    const isSelected = "offer" in selected && selected.offer === choice.offer;
    return offerRow(offer, isTop ? view.topTag : offerTag(offer, offered.joint), isSelected, () =>
      view.choose(choice),
    );
  });
  const beats = beatFigures(offered)
    .filter(({ chord }) => !isSameReading(chord.heard_as!, top))
    .map(({ chord, index }) => {
      const isSelected = "beat" in selected && selected.beat === index;
      return beatRow(chord, isSelected, () => view.choose({ beat: index }));
    });
  const unoffered = isOffered
    ? null
    : el(
        "p",
        "insp-note",
        `The reading ${view.topTag}, ${readingInKey(top)}, was not among them at that time.`,
      );
  return section(
    "Roman-numeral readings offered here",
    [el("div", "offers", [...rows, ...beats]), unoffered, droppedNote(view)],
    offeredNote(view.lag),
  );
}

/**
 * Tags an offered reading that the list adds beyond those its score places there, or that is another answer of a
 * reading listed before it: the same hearing with a question left open, such as the key the chord is named in.
 */
function offerTag(offer: JointOffer, joint: JointOffer[]): string {
  const first = offer.same_reading_as === undefined ? undefined : joint[offer.same_reading_as];
  if (first) return `one reading with ${readingInKey(first.reading)}, answered another way`;
  if (offer.recalled) return "as first heard";
  if (offer.merged) return "merged at a new chord";
  if (offer.named_by_evidence) return "as the notes spell it";
  if (offer.bass_at_moment) return BASS_AT_MOMENT_TAG;
  return offer.heard_at_beat ? "heard at the beat" : "";
}

/** Names the readings offered when the chord was first heard that the list taken later no longer offers. */
function droppedNote({ offered, atTheTime, lag }: OfferedView): HTMLElement | null {
  if (!atTheTime) return null;
  const dropped = atTheTime.offered.joint.filter(
    (early) => !offered.joint.some((offer) => isSameReading(offer.reading, early.reading)),
  );
  if (dropped.length === 0) return null;
  const names = listWords(dropped.map((offer) => readingInKey(offer.reading)));
  return el(
    "p",
    "insp-note",
    `Offered ${countWords(atTheTime.lag, "quarter note")} after the chord began, but no longer ${countWords(lag, "quarter note")} after it: ${names}.`,
  );
}

function offerRow(
  offer: JointOffer,
  tag: string,
  isSelected: boolean,
  onClick: () => void,
): HTMLElement {
  const value = offer.recalled ? "" : gapWords(offer.score_gap);
  return rowButton(offer.reading, tag, value, isSelected, onClick);
}

function beatRow(chord: ChordOffer, isSelected: boolean, onClick: () => void): HTMLElement {
  const tag = chord.rootless
    ? "the dominant named the other way"
    : chord.subdominant_sixth
      ? "the sixth above the bass in place of the fifth"
      : chord.without_seventh
        ? "without its silent seventh"
        : chord.arpeggiated_bass
          ? "over the other note of the bass"
          : chord.bass_at_moment
            ? BASS_AT_MOMENT_TAG
            : "heard at the beat";
  return rowButton(chord.heard_as!, tag, "", isSelected, onClick);
}

function rowButton(
  reading: Reading,
  tag: string,
  value: string,
  isSelected: boolean,
  onClick: () => void,
): HTMLElement {
  const row = el(
    "button",
    isSelected ? "offer selected" : "offer",
    [
      el("span", "name", [
        readingInKey(reading),
        reading.root === undefined ? null : el("span", "offer-chord", chordSymbol(reading)),
        tag ? el("span", "tag", tag) : null,
      ]),
      el("span", "value", value),
    ],
    { type: "button", "aria-pressed": String(isSelected) },
  );
  row.addEventListener("click", onClick);
  return row;
}
