import type { Selection } from "../selection";
import type { Lane, LaneBox, LaneId } from "./lane";

/** The kinds of place in the reading ranked first at the end that the playhead can jump to. */
export type LandmarkKind = "chord" | "cadence" | "phrase" | "open";

/** A place worth jumping to, with the label that selecting it there would show. */
export interface Landmark {
  time: number;
  selection?: Selection;
}

/**
 * Lists the landmarks of one kind in the lanes of the reading ranked first at the end, in time order:
 * where each chord begins, where each cadence arrives, where each phrase ends,
 * or where a stretch that is open to interpretation begins.
 */
export function landmarksOf(lanes: Lane[], kind: LandmarkKind): Landmark[] {
  if (kind === "chord") return topNumerals(lanes).map((box) => ({ time: box.start }));
  if (kind === "cadence") return inTimeOrder(keptLabels(lanes, "cadences", "cadence").map(arrival));
  if (kind === "phrase") return inTimeOrder(keptLabels(lanes, "phrases", "phrase").map(arrival));
  const openEndings = [
    ...keptLabels(lanes, "phrases", "phrase"),
    ...keptLabels(lanes, "cadences", "cadence"),
  ]
    .filter((box) => box.uncertain)
    .map(arrival);
  return inTimeOrder([...openEndings, ...openStretches(topNumerals(lanes))]);
}

function topNumerals(lanes: Lane[]): LaneBox[] {
  return lanes.find((lane) => lane.id === "numerals")?.rows[0] ?? [];
}

/**
 * Returns the cadences or phrase endings that the reading ranked first at the end keeps.
 * The lane also draws the ones that only other readings offered hear, which select as offered marks and are not landmarks.
 */
function keptLabels(lanes: Lane[], id: LaneId, kind: "cadence" | "phrase"): LaneBox[] {
  const boxes = lanes.find((lane) => lane.id === id)?.rows.flat() ?? [];
  return boxes.filter((box) => box.selection?.kind === kind);
}

/** Places a cadence or phrase ending at the time it arrives. */
function arrival(box: LaneBox): Landmark {
  return { time: box.mark ?? box.start, selection: box.selection };
}

/** Returns the first chord of every run of chords that are open to interpretation. */
function openStretches(chords: LaneBox[]): Landmark[] {
  return chords
    .filter((box, index) => box.uncertain && !chords[index - 1]?.uncertain)
    .map((box) => ({ time: box.start, selection: box.selection }));
}

function inTimeOrder(landmarks: Landmark[]): Landmark[] {
  return [...landmarks].sort((a, b) => a.time - b.time);
}
