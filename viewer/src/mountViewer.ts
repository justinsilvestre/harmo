import { catalogOf } from "./catalog";
import { latestHeld } from "./listening/listening";
import { listenForNoteHighlights } from "./mount/noteHighlight";
import { centreOn, redraw, showMapWindow, showPieceMap } from "./mount/drawing";
import { movePlayhead, playerOf, setSound, showFinalReading, togglePlaying } from "./mount/actions";
import { onKey, onScorePointer } from "./mount/controls";
import { type Piece, beatIn, lanesAt, pieceOf, placeIn } from "./mount/piece";
import { showScore } from "./mount/scoreLoading";
import { select } from "./mount/selecting";
import { toggleTable } from "./mount/tableDrawer";
import { type Viewer, type ViewerState, heardOf, positionAt } from "./mount/viewer";
import { viewerParts } from "./mount/viewerParts";
import { plainPixelsPerQuarter } from "./score/scoreAnchors";
import { roomyAxis, widestRooms } from "./score/labelRoom";
import { type TimeAxis, proportionalAxis } from "./timeAxis";
import { measureLabelNeeds } from "./view/labelWidths";
import type { ViewerHandle, ViewerInput } from "./viewerInput";

export type { ViewerHandle, ViewerInput } from "./viewerInput";

/** Builds the viewer inside a container element and returns a handle to drive it. */
export function mount(container: HTMLElement, input: ViewerInput): ViewerHandle {
  const piece = pieceOf(input);
  const viewer: Viewer = {
    piece,
    state: initialState(piece),
    parts: viewerParts(piece, {
      onCentre: (share) => centreOn(viewer, share),
      onPlayPause: () => togglePlaying(viewer),
      onFinal: (final) => showFinalReading(viewer, final),
      onSound: (on) => setSound(viewer, on),
      onSpeed: (speed) => viewer.player.setSpeed(speed),
      onTable: () => toggleTable(viewer),
    }),
    context: {
      document: piece.analysis,
      catalog: catalogOf(piece.analysis),
      listening: piece.listening,
      heard: () => heardOf(viewer),
      place: (timed) => placeIn(piece, timed),
      beatOf: (time) => beatIn(piece, time),
      select: (target) => select(viewer, target),
    },
    player: playerOf(piece, () => viewer),
    select: (target) => select(viewer, target),
  };
  container.replaceChildren(viewer.parts.root);
  viewer.state.axis = plainAxis(viewer);
  const stopListening = listen(viewer);
  listenForNoteHighlights(viewer);
  redraw(viewer);
  return {
    select: viewer.select,
    setPlayhead: (time) => movePlayhead(viewer, positionAt(piece, time), true),
    stepPlayhead: (steps) => {
      movePlayhead(viewer, viewer.state.position + steps, true);
      return viewer.state.position;
    },
    showFinalReading: (final) => showFinalReading(viewer, final),
    handleKey: (event) => onKey(viewer, event),
    ready: drawGivenScore(viewer, input),
    drawnScore: () => viewer.state.drawn,
    soundedNotes: () => viewer.player.soundedNotes(),
    destroy: () => {
      viewer.player.stop();
      stopListening();
      viewer.parts.root.remove();
    },
  };
}

/**
 * The viewer starts on a plain time axis with the playhead at the start of the piece, which is the part in view.
 * A piece without a playhead starts with the reading ranked first at the end.
 */
function initialState(piece: Piece): ViewerState {
  const { listening } = piece;
  return {
    axis: proportionalAxis(piece.end, plainPixelsPerQuarter(piece.spanDurations)),
    lanes: lanesAt(piece, listening && { listening, slice: latestHeld(listening, 0) }),
    selection: null,
    position: 0,
    showsFinal: false,
    hasSound: true,
  };
}

/**
 * Returns the plain time axis, widened wherever a label needs more room than its chord takes.
 * The labels are measured in the page, so the viewer must be part of it.
 */
function plainAxis({ piece, parts }: Viewer): TimeAxis {
  const needs = measureLabelNeeds(parts.strip.lanesHost, piece.finalLanes);
  return roomyAxis(piece.end, plainPixelsPerQuarter(piece.spanDurations), widestRooms(needs));
}

/** Connects the viewer's keys and the strip's pointer, scrolling and resizing; returns what disconnects the resizing. */
function listen(viewer: Viewer): () => void {
  const { scroller, scoreHost } = viewer.parts.strip;
  const resizes = new ResizeObserver(() => {
    showPieceMap(viewer);
    showMapWindow(viewer);
  });
  scroller.addEventListener("scroll", () => showMapWindow(viewer), { passive: true });
  viewer.parts.root.addEventListener("keydown", (event) => onKey(viewer, event));
  scoreHost.addEventListener("pointerdown", (event) => onScorePointer(viewer, event));
  scoreHost.addEventListener("pointermove", (event) => onScorePointer(viewer, event));
  resizes.observe(scroller);
  return () => resizes.disconnect();
}

function drawGivenScore(viewer: Viewer, input: ViewerInput): Promise<void> {
  if (input.score && input.verovioUrl) return showScore(viewer, input.score, input.verovioUrl);
  viewer.parts.notice.textContent = "No score to draw: the analysis is shown on a plain time axis.";
  return Promise.resolve();
}
