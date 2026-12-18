import type { AnalysisDocument, HeldSegment, Reading, Segment } from "../analysisDocument";
import { measureAtTime, offeredBy, spanOffers } from "../listening/listening";
import { isSameReading, readingBeside, readingInKey } from "../wording/readingWords";
import type { Heard } from "./heard";
import { type HeldKeys, heldKeysAt, shownKeyOf } from "./heldKeys";
import { type Lane, type LaneBox, rowsOfStacks } from "./lane";
import { placeLabel } from "./placeLabel";
import { type StackPlace, boxesUnder, topBox } from "./numeralStack";

const LANE = { id: "numerals", name: "Roman numerals", note: "in the order offered" } as const;

/** Builds the lane of Roman numerals from its stacks: the reading ranked first of each in the first row. */
export function numeralLane(stacks: LaneBox[][]): Lane {
  return { ...LANE, rows: rowsOfStacks(stacks) };
}

/**
 * Returns for each chord one stack of Roman-numeral readings (a key and a Roman numeral), in the order offered.
 * For the reading ranked first at the end the first of each stack is a span of it.
 * For the listener at a moment it is a segment of the reading held then, as long as it is held then,
 * with the readings that had been offered for it by then under it.
 */
export function numeralStacks(document: AnalysisDocument, heard: Heard): LaneBox[][] {
  if (!heard) return document.segments.map((span, index) => finalStack(document, span, index));
  const keys = heldKeysAt(document, heard);
  const held = heard.listening.held[heard.slice] ?? [];
  return held.map((segment) => heldStack(heard, segment, keys));
}

function finalStack(document: AnalysisDocument, span: Segment, index: number): LaneBox[] {
  const place: StackPlace = {
    start: span.start,
    end: span.end,
    offered: spanOffers(document, span).offered,
    select: (offer) => ({ kind: "reading", span: index, offer }),
    selectBeat: (chord) => ({ kind: "beat", span: index, chord }),
  };
  const under = boxesUnder(place, span.reading);
  const before = readingAtTheTime(span);
  const name = `${readingInKey(span.reading)}, ${placeLabel(span)}`;
  const top = {
    segment: span,
    selection: { kind: "reading", span: index, offer: null } as const,
    hint: before ? `${name}. ${heardBeforeWords(before)}` : name,
    before,
  };
  const isOpen = span.status === "Interpretive";
  return [
    topBox(
      top,
      isOpen,
      under.some((box) => box.block),
    ),
    ...(isOpen ? under : under.map(apart)),
  ];
}

/** Returns the reading the listener held for a span at the time, where the reading ranked first at the end differs from it. */
export function readingAtTheTime(span: Segment): Reading | undefined {
  const heard = span.key_status?.leading_reading;
  return heard && !isSameReading(heard, span.reading) ? heard : undefined;
}

/** Says that a span was heard otherwise at the time. */
export function heardBeforeWords(before: Reading): string {
  return `Heard at the time as ${readingInKey(before)}, revised later.`;
}

/** Takes a box out of a block, for a span that the engine does not mark as open. */
function apart(box: LaneBox): LaneBox {
  return { ...box, block: undefined };
}

/** Builds the stack of a segment held at a moment, with the readings offered for it once the listener has heard them. */
function heldStack(heard: NonNullable<Heard>, segment: HeldSegment, keys: HeldKeys): LaneBox[] {
  const { start, end, reading } = segment;
  const offered = offeredBy(heard.listening, heard.slice, start)?.offered;
  const place: StackPlace | undefined = offered && {
    start,
    end,
    offered,
    select: (offer) => ({ kind: "held", start, offer }),
    selectBeat: (chord) => ({ kind: "heldBeat", start, chord }),
  };
  const under = place ? boxesUnder(place, reading) : [];
  const top = {
    segment,
    label: readingBeside(reading, shownKeyOf(keys, segment)),
    hint: `${readingInKey(reading)}, m. ${measureAtTime(heard.listening, start)}`,
    selection: { kind: "held", start, offer: null } as const,
  };
  return [
    topBox(
      top,
      under.some((box) => box.block),
      true,
    ),
    ...under,
  ];
}
