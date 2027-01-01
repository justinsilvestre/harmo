import type { AnalysisDocument, Cadence, CadencePlace, HeldSegment } from "../analysisDocument";
import { cadencesHeldAt } from "../listening/heldCadences";
import { cadenceNameWords, cadenceWords } from "../wording/readingWords";
import { chordEndAt } from "./chordEndAt";
import type { Heard } from "./heard";
import { type Lane, type LaneBox, packRows } from "./lane";
import { offeredBoxes } from "./offeredBoxes";
import { placeLabel } from "./placeLabel";

/** How far before its arrival, in quarter notes, the box of a cadence begins when its chords are not known. */
const UNKNOWN_APPROACH = 1;

/**
 * Builds the cadence lane: a box from the first chord of each cadence to its arrival.
 * For the reading ranked first at the end it adds, as traces, the cadences heard at the time and given up.
 * For the listener at a moment it shows the cadences held then.
 * Rows below show the cadences that the readings offered hear and the reading shown does not.
 */
export function cadenceLane(document: AnalysisDocument, heard: Heard): Lane {
  const boxes = heard ? heardBoxes(document, heard) : finalBoxes(document);
  const offered = offeredBoxes(document, heard).cadences;
  const rows = offered.length > 0 ? [...packRows(boxes), ...packRows(offered)] : packRows(boxes);
  return { id: "cadences", name: "Cadences", rows };
}

function finalBoxes(document: AnalysisDocument): LaneBox[] {
  const foundLater = new Set(document.cadences.only_in_top.map((cadence) => cadence.slice));
  const kept = document.cadences.top.map((cadence, index) =>
    cadenceBox(document, cadence, index, foundLater.has(cadence.slice)),
  );
  const givenUp = document.cadences.only_held_at_moment.map((cadence) => ({
    ...looseBox(document, cadence),
    label: `(${cadenceWords(cadence)})`,
    longLabel: `${cadenceWords(cadence)} heard then, revised`,
    hint: `${cadenceNameWords(cadence)} at ${placeLabel(cadence)}: heard as a cadence at the time, revised later.`,
    ghost: true,
  }));
  return [...kept, ...givenUp];
}

/** Builds the box of each cadence held at a moment, over the chords of the reading held then. */
function heardBoxes(document: AnalysisDocument, heard: NonNullable<Heard>): LaneBox[] {
  const held = heard.listening.held[heard.slice] ?? [];
  return cadencesHeldAt(document, heard.slice).map(({ cadence, index }) => ({
    start: approachStart(held, cadence.time),
    end: chordEndAt(held, cadence.time),
    label: cadenceWords(cadence),
    hint: `${cadenceNameWords(cadence)}, arriving at ${placeLabel(cadence)}.`,
    uncertain: false,
    texture: "plain",
    mark: cadence.time,
    selection: { kind: "heldCadence", cadence: index },
  }));
}

/** Returns where the chord before the one sounding at a time begins in a reading, or a little before the time. */
function approachStart(segments: HeldSegment[], time: number): number {
  const arrival = segments.findIndex((segment) => segment.start <= time && time < segment.end);
  return segments[arrival - 1]?.start ?? Math.max(0, time - UNKNOWN_APPROACH);
}

function cadenceBox(
  document: AnalysisDocument,
  cadence: Cadence,
  index: number,
  foundLater: boolean,
): LaneBox {
  const uncertain = cadence.status === "Interpretive";
  const status = uncertain ? " Other readings of it are offered." : "";
  const later = foundLater ? " It was not heard as a cadence at the time, only later." : "";
  return {
    start: cadence.chords[0]?.time ?? cadence.time,
    end: chordEndAt(document.segments, cadence.time),
    label: cadenceWords(cadence),
    hint: `${cadenceNameWords(cadence)}, arriving at ${placeLabel(cadence)}.${status}${later}`,
    uncertain,
    texture: "plain",
    mark: cadence.time,
    selection: { kind: "cadence", cadence: index },
  };
}

/** Builds the box of a cadence whose chords the document does not list. */
function looseBox(document: AnalysisDocument, cadence: CadencePlace): LaneBox {
  return {
    start: Math.max(0, cadence.time - UNKNOWN_APPROACH),
    end: chordEndAt(document.segments, cadence.time),
    label: cadenceWords(cadence),
    hint: "",
    uncertain: false,
    texture: "dashed",
    mark: cadence.time,
  };
}
