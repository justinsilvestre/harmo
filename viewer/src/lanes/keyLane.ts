import type {
  AnalysisDocument,
  HeldSegment,
  KeyStatus,
  Reading,
  Segment,
} from "../analysisDocument";
import { offeredBy } from "../listening/listening";
import {
  committedKeyHint,
  keyOpenHint,
  leadingKeyHint,
  otherKeyHint,
  otherKeyLabel,
  rivalKeyLabel,
} from "../wording/committedKeyWords";
import { keyWords } from "../wording/keyWords";
import { readingInKey } from "../wording/readingWords";
import type { Heard } from "./heard";
import { type HeldKeys, type KeyBand, heldKeysAt } from "./heldKeys";
import { type Lane, type LaneBox, mergeAdjacent, packRows } from "./lane";
import { type NestedKey, homeKeyOf, nestedKeyBoxes, nestedKeysAt } from "./nestedKeys";
import { numeralStacks } from "./numeralLane";
import { offeredBoxes } from "./offeredBoxes";
import { pivotBoxes } from "./pivotBoxes";

/**
 * Builds the key lane: a band per stretch in one key, inside the bands the tonicizations,
 * which turn toward another key without leaving the key around them, in a third row the rival key
 * wherever another key is also heard, in a fourth row the pivot chords of the key changes, then every other key
 * in which a Roman numeral shown is written, and below them the key changes
 * and tonicizations that the readings offered hear and the reading shown does not.
 * For the reading ranked first at the end the bands are its keys.
 * For the listener at a moment the bands are the committed key, which changes only when no reading
 * held is in it any longer, and the rival is the key of the first reading held or the one that keeps the key open.
 * The other keys come from the stacks of Roman numerals that the page shows from the same point of view,
 * so that every key a Roman numeral is written in is shown as possible over its chord.
 */
export function keyLane(
  document: AnalysisDocument,
  heard: Heard,
  stacks: LaneBox[][] = numeralStacks(document, heard),
): Lane {
  const offered = offeredBoxes(document, heard).keys;
  const shown = heard ? heldRows(document, heard) : finalRows(document);
  const others = otherKeyBoxes(stacks, [...shown.flat(), ...offered]);
  const rows = [
    ...shown,
    ...(others.length > 0 ? packRows(others) : []),
    ...(offered.length > 0 ? packRows(offered) : []),
  ];
  return {
    id: "key",
    name: "Key",
    rows,
    nestedRow: hasTonicizations(document) ? NESTED_ROW : undefined,
  };
}

/** The index of the Key lane's row of tonicizations, which are drawn inside the bands of the row above. */
export const NESTED_ROW = 1;

/** Reports whether any reading of the piece, final or held at some moment, has a tonicization. */
function hasTonicizations(document: AnalysisDocument): boolean {
  const { top = [], held = [] } = document.tonicizations ?? {};
  return top.length + held.length > 0;
}

function finalRows(document: AnalysisDocument): LaneBox[][] {
  const nested = nestedKeysAt(document, undefined);
  const rivals = document.segments.flatMap((span, index) =>
    openKeyBox(span, span.key_status, span.reading.key, {
      kind: "reading",
      span: index,
      offer: null,
    }),
  );
  return [
    mergeAdjacent(document.segments.map((segment) => keyBand(segment, nested))),
    nestedKeyBoxes(nested),
    mergeAdjacent(rivals),
    pivotBoxes(document, undefined, nested),
  ];
}

function heldRows(document: AnalysisDocument, heard: NonNullable<Heard>): LaneBox[][] {
  const held = heard.listening.held[heard.slice] ?? [];
  const keys = heldKeysAt(document, heard);
  const bands =
    keys.bands.length > 0
      ? keys.bands.map(committedBand)
      : mergeAdjacent(held.map((segment) => keyBand(segment, [])));
  return [
    bands,
    nestedKeyBoxes(keys.nested),
    mergeAdjacent(
      [...leadingKeyBoxes(keys.bands), ...openKeyBoxes(heard, held, keys)].sort(
        (a, b) => a.start - b.start,
      ),
    ),
    pivotBoxes(document, heard, keys.nested),
  ];
}

/** Builds the band of a committed key. */
function committedBand(band: KeyBand): LaneBox {
  return {
    start: band.start,
    end: band.end,
    label: keyWords(band.key),
    hint: committedKeyHint(band.key),
    uncertain: false,
    texture: "plain",
    selection: { kind: "heldKey", slice: band.stretches[0]!.slice },
    keys: [band.key],
  };
}

/** Builds a box wherever the first reading held was in another key, and the listener kept the band's key. */
function leadingKeyBoxes(bands: KeyBand[]): LaneBox[] {
  return bands.flatMap((band) =>
    band.stretches
      .filter((stretch) => stretch.leading !== stretch.key)
      .map((stretch) => ({
        start: stretch.start,
        end: stretch.end,
        label: rivalKeyLabel(stretch.leading, stretch.end - stretch.start),
        hint: leadingKeyHint(stretch.key, stretch.leading),
        uncertain: false,
        texture: "hatched" as const,
        selection: { kind: "heldKey", slice: band.stretches[0]!.slice } as const,
        keys: [stretch.leading],
      })),
  );
}

/** Builds a box under each held chord whose key was open when it was offered, where no leading key is shown. */
function openKeyBoxes(heard: NonNullable<Heard>, held: HeldSegment[], keys: HeldKeys): LaneBox[] {
  const stretchAt = (time: number) =>
    keys.bands
      .flatMap((band) => band.stretches)
      .find((stretch) => stretch.start <= time && time < stretch.end);
  return held.flatMap((segment) => {
    const stretch = stretchAt(segment.start);
    if (stretch && stretch.leading !== stretch.key) return [];
    const status = offeredBy(heard.listening, heard.slice, segment.start)?.keyStatus ?? null;
    const shown = stretch?.key ?? segment.reading.key;
    return openKeyBox(segment, status, shown, { kind: "held", start: segment.start, offer: null });
  });
}

/** Returns the key that competes with the key shown for a chord where the chord's key is open. */
export function rivalKey(status: KeyStatus | null, shownKey: string): string | undefined {
  if (!status?.open || !status.rival) return undefined;
  return [status.leading_key, status.rival.key].find((key) => key !== shownKey);
}

/** Builds the band under a segment, in the key around it where the segment lies in a tonicization. */
function keyBand(segment: HeldSegment, nested: NestedKey[]): LaneBox {
  const label = keyWords(homeKeyOf(segment, nested));
  return {
    start: segment.start,
    end: segment.end,
    label,
    hint: label,
    uncertain: false,
    texture: "plain",
    keys: [homeKeyOf(segment, nested)],
  };
}

/**
 * Builds the box of the rival key under a chord whose key is open. For the reading ranked first at the end it carries
 * the mark of a label that is open to interpretation; the listener's view shows the rival without one.
 */
function openKeyBox(
  segment: HeldSegment | Segment,
  status: KeyStatus | null,
  shownKey: string,
  selection: NonNullable<LaneBox["selection"]>,
): LaneBox[] {
  const rival = rivalKey(status, shownKey);
  if (!rival) return [];
  return [
    {
      start: segment.start,
      end: segment.end,
      label: rivalKeyLabel(rival, segment.end - segment.start),
      hint: keyOpenHint(shownKey, rival),
      uncertain: selection.kind === "reading",
      texture: "hatched",
      selection,
      keys: [rival],
    },
  ];
}

/**
 * Builds a box for each key in which a Roman numeral shown over a chord is written, where no other box
 * of the Key lane names that key over the chord. Neighbouring chords that share such a key share one box.
 */
function otherKeyBoxes(stacks: LaneBox[][], shown: LaneBox[]): LaneBox[] {
  const boxes = stacks.flatMap((stack) => {
    const first = stack[0];
    if (!first) return [];
    const { start, end } = first;
    const named = new Set(
      shown.filter((box) => box.start < end && start < box.end).flatMap((box) => box.keys ?? []),
    );
    const readings = new Map<string, Reading>();
    for (const { reading } of stack)
      if (reading && !named.has(reading.key) && !readings.has(reading.key))
        readings.set(reading.key, reading);
    return [...readings].map(([key, reading]) => ({
      start,
      end,
      label: otherKeyLabel(key, false),
      longLabel: otherKeyLabel(key, true),
      keepsWidth: true,
      hint: otherKeyHint(key, readingInKey(reading)),
      uncertain: false,
      texture: "dashed" as const,
      keys: [key],
    }));
  });
  const byKey = [...boxes].sort(
    (a, b) => a.keys[0]!.localeCompare(b.keys[0]!) || a.start - b.start,
  );
  return mergeAdjacent(byKey);
}
