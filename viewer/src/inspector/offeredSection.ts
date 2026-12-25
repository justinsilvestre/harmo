import type { ChordOffer, JointOffer, Offered, Reading } from "../analysisDocument";
import { el } from "../dom/element";
import { beatFigures } from "../lanes/numeralStack";
import { BASS_AT_MOMENT_TAG } from "../wording/beatFigureWords";
import { chordSymbol } from "../wording/chordSymbol";
import { offeredNote } from "../wording/countSentences";
import { countWords, listWords } from "../wording/grammar";
import { PREFERRED_MEANING, preferenceWords } from "../wording/preferredWords";
import { isSameReading, readingInKey } from "../wording/readingWords";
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
 * Lists the Roman-numeral readings offered at a place by rank, each with its rank number, the selected one marked,
 * and after them the figure heard at the beat. Readings that share a rank show the same number.
 */
export function offeredSection(view: OfferedView): HTMLElement {
  const { offered, top, selected } = view;
  const isOffered = offered.joint.some((offer) => isSameReading(offer.reading, top));
  const ranks = offered.joint.map((offer, index) => offer.rank ?? index + 1);
  const rows = offered.joint.map((offer, index) => {
    const isTop = isSameReading(offer.reading, top);
    const choice = { offer: isTop ? null : index };
    const isSelected = "offer" in selected && selected.offer === choice.offer;
    const tags = [isTop ? view.topTag : offerTag(offer), offer.preferred?.short ?? ""];
    return offerRow(offer, ranks[index]!, tags, isSelected, () => view.choose(choice));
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
    [...offerLists(offered.joint, rows, beats), tiedNote(ranks), unoffered, droppedNote(view)],
    offeredNote(view.lag),
  );
}

/**
 * Lists the readings preferred, then those only possible, each in its order; or all in one list where the document does not tell
 * them apart. The figures heard at the beat come last.
 */
function offerLists(
  offers: JointOffer[],
  rows: HTMLElement[],
  beats: HTMLElement[],
): (HTMLElement | null)[] {
  const preferred = rows.filter((_, index) => offers[index]!.preferred);
  if (preferred.length === 0) return [el("div", "offers", [...rows, ...beats])];
  const possible = [...rows.filter((row) => !preferred.includes(row)), ...beats];
  return [
    el("h4", "offers-title", "Preferred"),
    el("div", "offers", preferred),
    possible.length > 0 ? el("h4", "offers-title", "Also possible") : null,
    possible.length > 0 ? el("div", "offers", possible) : null,
    possible.length > 0 ? el("p", "insp-note", PREFERRED_MEANING) : null,
  ];
}

/** Says what a rank shared by several readings means, where some are. */
function tiedNote(ranks: number[]): HTMLElement | null {
  const isShared = ranks.some((rank, index) => index > 0 && rank === ranks[index - 1]);
  if (!isShared) return null;
  return el(
    "p",
    "insp-note",
    "Readings with the same number share a rank: the preferences that order the readings find them equally likely, so their order within the rank means nothing.",
  );
}

/** Tags an offered reading that the list adds beyond those the listener holds there. */
function offerTag(offer: JointOffer): string {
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
  rank: number,
  tags: string[],
  isSelected: boolean,
  onClick: () => void,
): HTMLElement {
  const row = rowButton(offer.reading, tags, isSelected, onClick);
  if (offer.preferred) row.title = preferenceWords(offer.preferred);
  row.prepend(el("span", "rank", String(rank)));
  return row;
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
  const row = rowButton(chord.heard_as!, [tag], isSelected, onClick);
  row.prepend(el("span", "rank", ""));
  return row;
}

function rowButton(
  reading: Reading,
  tags: string[],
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
        ...tags.filter(Boolean).map((tag) => el("span", "tag", tag)),
      ]),
    ],
    { type: "button", "aria-pressed": String(isSelected) },
  );
  row.addEventListener("click", onClick);
  return row;
}
