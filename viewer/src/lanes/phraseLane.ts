import type {
  AnalysisDocument,
  CadencePlace,
  HeldPlace,
  HeldSegment,
  PhraseEnding,
  Place,
} from "../analysisDocument";
import { cadencesHeldAt } from "../listening/heldCadences";
import { type IndexedHeldEnding, endingsGivenUp, endingsHeldAt } from "../listening/heldPhrases";
import { phraseFavourSentence, phraseFavourWords } from "../wording/phraseFavourWords";
import { cadenceNameWords, cadenceWords } from "../wording/readingWords";
import { chordEndAt } from "./chordEndAt";
import { type Heard, heardUntil } from "./heard";
import { type Lane, type LaneBox, packRows } from "./lane";
import { offeredBoxes } from "./offeredBoxes";
import { placeLabel } from "./placeLabel";

const LANE = { id: "phrases", name: "Phrases" } as const;

/**
 * Builds the phrase lane: a bracket per phrase, from the ending before it to its own.
 * For the reading ranked first at the end a second row holds a trace of each ending that was held at some moment and given up.
 * For the listener at a moment the brackets are those of the division held then,
 * over the chords of the reading held then, followed by the phrase that has not ended yet.
 * Below them are the endings that the readings offered hear and the reading shown does not.
 */
export function phraseLane(document: AnalysisDocument, heard: Heard): Lane {
  const offered = offeredBoxes(document, heard).endings;
  if (heard) return { ...LANE, rows: [heldBoxes(document, heard), ...packRows(offered)] };
  return {
    ...LANE,
    rows: [finalBoxes(document), ...packRows([...ghostBoxes(document), ...offered])],
  };
}

function finalBoxes(document: AnalysisDocument): LaneBox[] {
  const endings = document.phrases.top;
  const foundLater = new Set(document.phrases.only_in_top.map((place) => place.slice));
  return bracketsOf(document.segments, endings, (ending, index, range) =>
    phraseBox(ending, index, range, foundLater.has(ending.slice)),
  );
}

/** Builds one bracket per ending, each from the end of the chord that the ending before arrives on. */
function bracketsOf<Ending extends Place>(
  segments: HeldSegment[],
  endings: Ending[],
  box: (ending: Ending, index: number, range: [number, number]) => LaneBox,
): LaneBox[] {
  const ends = endings.map((ending) => chordEndAt(segments, ending.time));
  const start = segments[0]?.start ?? 0;
  return endings.map((ending, index) =>
    box(ending, index, [ends[index - 1] ?? start, ends[index]!]),
  );
}

function heldBoxes(document: AnalysisDocument, heard: NonNullable<Heard>): LaneBox[] {
  const segments = heard.listening.held[heard.slice] ?? [];
  const held = endingsHeldAt(document, heard.slice);
  const cadences = cadencesHeldAt(document, heard.slice).map(({ cadence }) => cadence);
  const brackets = bracketsOf(
    segments,
    held.map(({ ending }) => ending),
    (_, index, range) => heldBox(held[index]!, range, cadences),
  );
  const openFrom = brackets.at(-1)?.end ?? segments[0]?.start ?? 0;
  const until = heardUntil(heard);
  return openFrom < until ? [...brackets, openBox(openFrom, until)] : brackets;
}

/** Builds the bracket of an ending held at a moment, naming the cadence held then that arrives at it. */
function heldBox(
  { ending, index }: IndexedHeldEnding,
  range: [number, number],
  cadences: CadencePlace[],
): LaneBox {
  const cadence = cadences.find((held) => held.slice === ending.slice);
  const arrival = cadence ? ` ${cadenceNameWords(cadence)} arrives here.` : "";
  return {
    start: range[0],
    end: range[1],
    label: cadence ? `ends: ${cadenceWords(cadence)}` : "ends here",
    hint: `Phrase ending at ${placeLabel(ending)}.${arrival}`,
    uncertain: false,
    texture: "plain",
    mark: ending.time,
    selection: { kind: "heldPhrase", phrase: index },
  };
}

/** Builds the bracket of the phrase that has not ended by the moment, which stays open on the right. */
function openBox(start: number, end: number): LaneBox {
  return {
    start,
    end,
    label: "",
    hint: "This phrase has not ended yet",
    uncertain: false,
    texture: "plain",
    open: true,
  };
}

function phraseBox(
  ending: PhraseEnding,
  index: number,
  [start, end]: [number, number],
  foundLater: boolean,
): LaneBox {
  const uncertain = ending.status === "Interpretive";
  const favour = phraseFavourWords(ending);
  const status = uncertain ? " Other readings of it are offered." : "";
  const later = foundLater ? " It was not heard as a phrase ending at the time, only later." : "";
  return {
    start,
    end,
    label: `ends: ${favour}`,
    hint: `Phrase ending at ${placeLabel(ending)}. ${phraseFavourSentence(ending)}${status}${later}`,
    uncertain,
    texture: "plain",
    mark: ending.time,
    selection: { kind: "phrase", phrase: index },
  };
}

/** Builds the traces of the endings given up: those held at some moment, or those the document lists as revised. */
function ghostBoxes(document: AnalysisDocument): LaneBox[] {
  const givenUp: Place[] = document.phrases.held
    ? endingsGivenUp(document).map(({ ending }) => ending)
    : document.phrases.only_held_at_moment;
  return givenUp.map((place) => ghostBox(document, place));
}

function ghostBox(document: AnalysisDocument, place: Place | HeldPlace): LaneBox {
  return {
    start: place.time,
    end: chordEndAt(document.segments, place.time),
    label: "(end)",
    longLabel: "ending heard then, revised",
    hint: `Phrase ending at ${placeLabel(place)}: heard as an ending at the time, revised later.`,
    uncertain: false,
    texture: "dashed",
    mark: place.time,
    ghost: true,
  };
}
