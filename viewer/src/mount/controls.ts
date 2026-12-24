import { type Command, type StepUnit, keyCommand } from "../keys/keyCommand";
import { type Direction, neighbourSelection } from "../lanes/neighbourSelection";
import { endPosition } from "../listening/playheadSteps";
import type { Selection } from "../selection";
import { timeAtX } from "../timeAxis";
import { locatePlayhead, movePlayhead, setSound, showFinalReading, togglePlaying } from "./actions";
import { stopAfterStep } from "./playheadStops";
import { selectionFor } from "./selectionAcrossViews";
import { toggleTable } from "./tableDrawer";
import { type Viewer, boxOf, heardOf, positionAt, selectionAtPlayhead } from "./viewer";

/** Does what a key asks for, unless the key belongs to the control that has the focus. */
export function onKey(viewer: Viewer, event: KeyboardEvent): void {
  const { keysHelp, root, strip } = viewer.parts;
  if (keysHelp.isOpen()) return closeHelpOnItsKey(viewer, event);
  if (isUsedByControl(event.target, event.key)) return;
  const { piece, state } = viewer;
  const context = { hasSelection: state.selection !== null, hasPlayhead: !!piece.listening };
  const command = keyCommand(event, context);
  if (!command) return;
  event.preventDefault();
  run(viewer, command);
  if (!root.contains(document.activeElement)) strip.scroller.focus({ preventScroll: true });
}

/** While the list of keys is open, the key that opened it closes it and every other key is its own. */
function closeHelpOnItsKey(viewer: Viewer, event: KeyboardEvent): void {
  if (event.key !== "?") return;
  event.preventDefault();
  viewer.parts.keysHelp.toggle();
}

/**
 * Reports whether a key does something of its own in the control it is pressed in:
 * typing in a field, or Enter and Space on a button, a link or a switch.
 * The selected label is the exception: on it, Enter and Space keep their meaning in the viewer.
 */
function isUsedByControl(target: EventTarget | null, key: string): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target.matches("textarea, select, input:not([type=checkbox])"))
    return true;
  if (key === "Enter") return target.matches("a, summary, button:not(.box.selected)");
  if (key === " ") return target.matches("summary, input, button:not(.box)");
  return false;
}

function run(viewer: Viewer, command: Command): void {
  const { selection, showsFinal } = viewer.state;
  if (command.kind === "step") step(viewer, command.unit, command.direction);
  else if (command.kind === "edge") travelTo(viewer, edgePosition(viewer, command.edge));
  else if (command.kind === "neighbour") viewer.select(neighbour(viewer, command.direction));
  else if (command.kind === "inspect") viewer.select(selectionAtPlayhead(viewer) ?? selection);
  else if (command.kind === "letGo") viewer.select(null);
  else if (command.kind === "playPause") togglePlaying(viewer);
  else if (command.kind === "toggleFinal") showFinalReading(viewer, !showsFinal);
  else if (command.kind === "toggleSound") setSound(viewer, !viewer.state.hasSound);
  else if (command.kind === "toggleTable") toggleTable(viewer);
  else if (command.kind === "locate") locatePlayhead(viewer);
  else viewer.parts.keysHelp.toggle();
}

/**
 * Returns the label beside the selected one in a direction, or the selected one when there is none.
 * From a label that the lanes do not show at this moment, it returns the Roman numeral at the playhead.
 */
function neighbour(viewer: Viewer, direction: Direction): Selection | null {
  const { lanes, selection } = viewer.state;
  if (!selection || !boxOf(lanes, selection)) return selectionAtPlayhead(viewer) ?? selection;
  return neighbourSelection(lanes, selection, direction) ?? selection;
}

function edgePosition({ piece }: Viewer, edge: "start" | "end"): number {
  return edge === "start" ? 0 : endPosition(piece.listening!);
}

/**
 * Moves the playhead by a unit. A step to a cadence, a phrase ending or an open stretch
 * also shows it in the inspector when the inspector is open.
 */
function step(viewer: Viewer, unit: StepUnit, direction: 1 | -1): void {
  const stop = stopAfterStep(viewer.piece, viewer.state.position, unit, direction);
  travelTo(viewer, stop.position);
  const { analysis } = viewer.piece;
  const shown = stop.selection && selectionFor(analysis, heardOf(viewer), stop.selection);
  if (viewer.state.selection && shown && boxOf(viewer.state.lanes, shown)) viewer.select(shown);
}

/** Moves the playhead by hand, which ends playing. */
function travelTo(viewer: Viewer, position: number): void {
  viewer.player.stop();
  movePlayhead(viewer, position, true);
}

/** Moves the playhead to the music under the pointer when the score is pressed or dragged over. */
export function onScorePointer(viewer: Viewer, event: PointerEvent): void {
  const { scoreHost } = viewer.parts.strip;
  const isDragging = scoreHost.hasPointerCapture(event.pointerId);
  if (!viewer.piece.listening || (event.type === "pointermove" && !isDragging)) return;
  if (event.type === "pointerdown") scoreHost.setPointerCapture(event.pointerId);
  const x = event.clientX - scoreHost.getBoundingClientRect().left;
  viewer.player.stop();
  movePlayhead(viewer, positionAt(viewer.piece, timeAtX(viewer.state.axis, x)), false);
}
