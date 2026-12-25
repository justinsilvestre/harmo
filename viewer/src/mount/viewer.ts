import type { InspectorContext } from "../inspector/inspectorContext";
import type { Heard } from "../lanes/heard";
import type { Lane, LaneBox } from "../lanes/lane";
import { latestHeld, sliceAt } from "../listening/listening";
import { endPosition, timeOfPosition } from "../listening/playheadSteps";
import type { DrawnScore } from "../score/drawScore";
import { type Selection, selectionKey } from "../selection";
import type { MomentTables } from "../table/momentTable";
import type { TimeAxis } from "../timeAxis";
import type { Playback } from "../audio/playback";
import type { Piece } from "./piece";
import type { ViewerParts } from "./viewerParts";

/** What changes while the viewer is in use. */
export interface ViewerState {
  axis: TimeAxis;
  /** The lanes as they are shown now. */
  lanes: Lane[];
  selection: Selection | null;
  drawn?: DrawnScore;
  /** The playhead's place: the index of a slice, or the number of slices for the end of the piece. */
  position: number;
  /** True while the reading ranked first at the end is shown wherever the playhead stands. */
  showsFinal: boolean;
  /** True while playing sounds the notes. */
  hasSound: boolean;
  /** The tables of the moments, once the reader has first asked for one. */
  tables?: MomentTables;
}

/** A mounted viewer: the piece, the elements that show it, and its present state. */
export interface Viewer {
  piece: Piece;
  parts: ViewerParts;
  state: ViewerState;
  context: InspectorContext;
  player: Playback;
  select(target: Selection | null): void;
}

export function isAtEnd({ piece, state }: Viewer): boolean {
  return !piece.listening || state.position >= endPosition(piece.listening);
}

/** Returns the point of view of the lanes: the listener at the playhead, or the reading ranked first at the end. */
export function heardOf(viewer: Viewer): Heard {
  const { listening } = viewer.piece;
  if (!listening || viewer.state.showsFinal || isAtEnd(viewer)) return undefined;
  return { listening, slice: latestHeld(listening, viewer.state.position) };
}

export function playheadTime({ piece, state }: Viewer): number {
  return piece.listening ? timeOfPosition(piece.listening, state.position) : piece.end;
}

/** Returns the playhead's place for a time: the slice sounding then, or the end of the piece. */
export function positionAt(piece: Piece, time: number): number {
  if (!piece.listening) return 0;
  return time >= piece.end ? endPosition(piece.listening) : sliceAt(piece.listening, time);
}

/** Returns the Roman numeral sounding at the playhead, or the last one when the playhead is at the end. */
export function selectionAtPlayhead(viewer: Viewer): Selection | undefined {
  const row = viewer.state.lanes.find((lane) => lane.id === "numerals")?.rows[0] ?? [];
  const time = playheadTime(viewer);
  return (row.find((box) => box.start <= time && time < box.end) ?? row.at(-1))?.selection;
}

/** Returns the box that shows a selection in the lanes as they are now. */
export function boxOf(lanes: Lane[], selection: Selection): LaneBox | undefined {
  const key = selectionKey(selection);
  const boxes = lanes.flatMap((lane) => lane.rows.flat());
  return boxes.findLast((box) => box.selection && selectionKey(box.selection) === key);
}
