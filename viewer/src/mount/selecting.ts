import { refreshInspector, showInspector } from "../inspector/inspectorView";
import { type Selection, selectionKey } from "../selection";
import { markSelection, showMapWindow, showPieceMap } from "./drawing";
import { selectionFor } from "./selectionAcrossViews";
import { type Viewer, boxOf, heardOf, selectionAtPlayhead } from "./viewer";

/**
 * Selects a label and opens the inspector on it, or lets go of the selection.
 * A label of another point of view than the lanes show is taken as the label that shows the same thing
 * in the lanes, so that the listener's view never opens on the reading ranked first at the end.
 */
export function select(viewer: Viewer, target: Selection | null): void {
  const { parts, state } = viewer;
  const hadFocus = parts.root.contains(document.activeElement);
  const shown = target && (selectionFor(viewer.piece.analysis, heardOf(viewer), target) ?? null);
  state.selection = shown;
  showInspector(parts.panel, viewer.context, shown, () => select(viewer, null));
  showPieceMap(viewer);
  markSelection(viewer, true);
  if (hadFocus) focusWithinLanes(viewer);
  showMapWindow(viewer);
}

/** Gives the focus to the selected label, or to the strip when the lanes do not show one. */
function focusWithinLanes({ parts }: Viewer): void {
  const selected = parts.strip.lanesHost.querySelector<HTMLElement>(".box.selected");
  (selected ?? parts.strip.scroller).focus({ preventScroll: true });
}

/**
 * Reports whether the inspector is following the playhead:
 * the selected label is the Roman numeral that the lanes show at the playhead.
 */
function isFollowing(viewer: Viewer): boolean {
  const { selection } = viewer.state;
  const atPlayhead = selectionAtPlayhead(viewer);
  return !!selection && !!atPlayhead && selectionKey(selection) === selectionKey(atPlayhead);
}

/**
 * Changes what the lanes show, and keeps the inspector and the focus with the reader:
 * an inspector that was following the playhead moves to the Roman numeral now at the playhead,
 * any other stays on its label while the lanes still show it, and
 * a focus that was in the lanes goes to the selected label, or to the strip.
 */
export function changingLanes(viewer: Viewer, change: () => void): void {
  const { parts } = viewer;
  const follows = isFollowing(viewer);
  const hadFocus = parts.strip.lanesHost.contains(document.activeElement);
  change();
  if (follows) reselect(viewer, selectionAtPlayhead(viewer) ?? null);
  else keepSelection(viewer);
  if (hadFocus) focusWithinLanes(viewer);
}

/**
 * Keeps the selection on the same thing in the lanes as they are now, as the present point of view shows it,
 * and lets go of it when the lanes no longer show it.
 */
function keepSelection(viewer: Viewer): void {
  const { selection, lanes } = viewer.state;
  if (!selection) return;
  const shown = selectionFor(viewer.piece.analysis, heardOf(viewer), selection);
  reselect(viewer, shown && boxOf(lanes, shown) ? shown : null);
}

/**
 * Moves the selection to a label that the lanes show, scrolling neither the strip nor the inspector.
 * The inspector is redrawn only when it would say something else than it does.
 */
function reselect(viewer: Viewer, target: Selection | null): void {
  const { parts, state } = viewer;
  if (!target) return select(viewer, null);
  state.selection = target;
  refreshInspector(parts.panel, viewer.context, target, () => select(viewer, null));
  markSelection(viewer, false);
}
