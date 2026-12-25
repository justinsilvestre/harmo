import { tempoAt } from "../audio/tempoMap";
import { selectionKey } from "../selection";
import { xAtTime } from "../timeAxis";
import { measureRuler } from "../view/measureRuler";
import { fillPieceMap, placeMapPlayhead, placeMapWindow } from "../view/pieceMapView";
import {
  fillLanes,
  gutterWidth,
  placeHighlight,
  placePlayhead,
  revealRange,
} from "../view/stripView";
import { lanesAt, placeIn } from "./piece";
import { showTable } from "./tableDrawer";
import { type Viewer, boxOf, heardOf, isAtEnd, playheadTime, selectionAtPlayhead } from "./viewer";

/** Redraws everything that depends on the axis. */
export function redraw(viewer: Viewer): void {
  const { piece, parts, state } = viewer;
  if (!state.drawn) parts.strip.scoreHost.replaceChildren(measureRuler(piece.outline, state.axis));
  parts.root.classList.toggle("final-view", !heardOf(viewer));
  fillLanes(parts.strip, state.lanes, { axis: state.axis, onSelect: viewer.select });
  showPieceMap(viewer);
  markSelection(viewer, false);
  showPlayhead(viewer, false);
  showMapWindow(viewer);
}

/** Draws the map from the lanes as they are shown, so that it tells no more than they do. */
export function showPieceMap({ parts, state }: Viewer): void {
  fillPieceMap(parts.map, state.lanes, state.axis);
}

/** Redraws the lanes for the point of view, flashing what replaced an earlier hearing. */
export function showLanes(viewer: Viewer, flashBefore?: number): void {
  const { piece, parts, state } = viewer;
  const heard = heardOf(viewer);
  const before = state.lanes;
  state.lanes = lanesAt(piece, heard);
  parts.root.classList.toggle("final-view", !heard);
  fillLanes(parts.strip, state.lanes, { axis: state.axis, onSelect: viewer.select, flashBefore });
  if (state.lanes !== before) showPieceMap(viewer);
  markSelection(viewer, false);
}

/** Places the playhead in the strip, on the map and in the inspector, and says where it stands. */
export function showPlayhead(viewer: Viewer, reveal: boolean): void {
  const { piece, parts, state } = viewer;
  if (!piece.listening) return placePlayhead(parts.strip, null);
  const time = playheadTime(viewer);
  const line = xAtTime(state.axis, time);
  const heard = heardOf(viewer);
  const unheardFrom = heard
    ? xAtTime(state.axis, piece.listening.slices[state.position]!.end)
    : null;
  placePlayhead(parts.strip, { line, unheardFrom });
  placeMapPlayhead(parts.map, line / state.axis.width);
  const readout = isAtEnd(viewer) ? "the end" : placeIn(piece, { time, measure: "" });
  parts.transport.setReadout(readout);
  parts.transport.setTempo(tempoAt(piece.tempo, time), (piece.outline?.tempos ?? []).length > 0);
  if (reveal) revealRange(parts.strip, { left: line, right: unheardFrom ?? line });
  showTable(viewer);
}

/**
 * Marks the selected label, shades its music, and optionally brings it into view and focus.
 * The Tab key reaches one label: the selected one, or else the Roman numeral at the playhead.
 */
export function markSelection(viewer: Viewer, reveal: boolean): void {
  const { parts, state } = viewer;
  const key = state.selection && selectionKey(state.selection);
  const boxes = [...parts.strip.lanesHost.querySelectorAll<HTMLElement>("[data-key]")];
  for (const box of boxes) box.classList.toggle("selected", box.dataset.key === key);
  const selected = boxes.filter((box) => box.dataset.key === key).at(-1);
  const tabStop = selected ?? boxAtPlayhead(viewer, boxes) ?? boxes[0];
  for (const box of boxes) box.tabIndex = box === tabStop ? 0 : -1;
  // A band of the committed key can span much of the piece, so its outline alone marks it:
  // a highlight over its whole stretch would cover the score, and revealing it would leave the playhead.
  const isBand = state.selection?.kind === "heldKey";
  const found = state.selection && !isBand && boxOf(state.lanes, state.selection);
  const range = found
    ? { left: xAtTime(state.axis, found.start), right: xAtTime(state.axis, found.end) }
    : null;
  placeHighlight(parts.strip, range);
  if (range && reveal) revealRange(parts.strip, range);
  if (reveal) selected?.focus({ preventScroll: true });
}

function boxAtPlayhead(viewer: Viewer, boxes: HTMLElement[]): HTMLElement | undefined {
  const atPlayhead = selectionAtPlayhead(viewer);
  const key = atPlayhead && selectionKey(atPlayhead);
  return boxes.findLast((box) => box.dataset.key === key);
}

/** Shows on the map which part of the piece the strip has in view. */
export function showMapWindow({ parts, state }: Viewer): void {
  const { scroller } = parts.strip;
  const visible = scroller.clientWidth - gutterWidth(parts.strip);
  const width = state.axis.width;
  placeMapWindow(parts.map, { start: scroller.scrollLeft / width, width: visible / width });
}

/** Scrolls the strip so that a place in the piece, as a share of its length, is in the middle. */
export function centreOn({ parts, state }: Viewer, share: number): void {
  const visible = parts.strip.scroller.clientWidth - gutterWidth(parts.strip);
  parts.strip.scroller.scrollLeft = share * state.axis.width - visible / 2;
}
