import type { Reading } from "../analysisDocument";
import type { Selection } from "../selection";

/** A labelled stretch of music in a lane. Times are in quarter notes from the start of the piece. */
export interface LaneBox {
  start: number;
  end: number;
  label: string;
  /** A fuller label, shown in place of the label where the row has room for it. */
  longLabel?: string;
  /** True for a box that shows its fuller label only within its own stretch, and never grows for it. */
  keepsWidth?: boolean;
  /** The label in full, shown on hover and wherever the label is cut short. */
  hint: string;
  /** True when the label is open to interpretation; the view adds a "?" to it. */
  uncertain: boolean;
  texture: "plain" | "hatched" | "dashed";
  /** How a reading stands beside the one ranked first: held as it is, set beside it, or held another way. */
  strength?: "level" | "close" | "far";
  /** The box's place in a block of readings that together keep a span open to interpretation. */
  block?: "first" | "middle" | "last" | "only";
  /** True for something of the reading ranked first at the end that the listener heard otherwise at the time. */
  revised?: boolean;
  /** The reading heard at the time, where the reading ranked first at the end differs from it. */
  before?: Reading;
  /** True for something shown only as a trace: held at the time and given up, in the final view. */
  ghost?: boolean;
  /** True for a phrase that has not ended yet, whose box stays open on the right. */
  open?: boolean;
  /** The time inside the box that the label is about, such as a cadence's arrival. */
  mark?: number;
  selection?: Selection;
  /** The reading that a box of the Roman numerals shows. */
  reading?: Reading;
  /** The keys that a box of the Key lane names as heard or possible over its stretch. */
  keys?: string[];
  /**
   * What a box of an expert lane shows, or that the box marks a pivot chord, a tonicization
   * nested in the band of its key, the figure heard at the beat, or what the readings offered hear beyond the reading shown,
   * which gives it a look of its own.
   */
  look?: ExpertLook | "pivot" | "nested" | "beat" | "offered";
}

/** The kinds of box in an expert lane: the expert's labels, and the marks where no reading harmo offers is the expert's. */
export type ExpertLook =
  | "expert-cadence"
  | "expert-cadence-missed"
  | "expert-key"
  | "expert-nested"
  | "expert-numeral"
  | "rewritten"
  | "defensible"
  | "tendency"
  | "unexplained";

export type LaneId = "phrases" | "cadences" | "key" | "chords" | "numerals" | "expert";

/** A named layer of the analysis, drawn as one or more rows of boxes under the score. */
export interface Lane {
  id: LaneId;
  name: string;
  /** A few words under the name that say how the lane is ordered. */
  note?: string;
  rows: LaneBox[][];
  /** The index of the row whose boxes are drawn inside the boxes of the row above, if the lane has one. */
  nestedRow?: number;
}

/** Places boxes in as few rows as possible so that none overlap, keeping time order within a row. */
export function packRows(boxes: LaneBox[]): LaneBox[][] {
  const rows: LaneBox[][] = [];
  for (const box of [...boxes].sort((a, b) => a.start - b.start)) {
    const row = rows.find((candidate) => candidate.at(-1)!.end <= box.start);
    if (row) row.push(box);
    else rows.push([box]);
  }
  return rows.length > 0 ? rows : [[]];
}

/** Lays stacks of boxes out in rows: the first box of every stack in the first row, and so on down. */
export function rowsOfStacks(stacks: LaneBox[][]): LaneBox[][] {
  const depth = Math.max(1, ...stacks.map((stack) => stack.length));
  return Array.from({ length: depth }, (_, row) =>
    stacks.flatMap((stack) => stack[row] ?? []).filter((box) => box.label !== ""),
  );
}

/** Joins neighbouring boxes that carry the same label into one. */
export function mergeAdjacent(boxes: LaneBox[]): LaneBox[] {
  const merged: LaneBox[] = [];
  for (const box of boxes) {
    const last = merged.at(-1);
    if (last && last.label === box.label && last.end >= box.start) last.end = box.end;
    else merged.push({ ...box });
  }
  return merged;
}
