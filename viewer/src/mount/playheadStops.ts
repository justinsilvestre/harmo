import type { StepUnit } from "../keys/keyCommand";
import { type Landmark, landmarksOf } from "../lanes/landmarks";
import { isWithinNestedKey, nestedKeysAt } from "../lanes/nestedKeys";
import { firstHeldAfter } from "../listening/heldCadences";
import { endingFirstHeldAfter } from "../listening/heldPhrases";
import { givenSlice } from "../listening/listening";
import { barStep, nearestStop } from "../listening/playheadSteps";
import { beatTimes } from "../scoreOutline";
import type { Selection } from "../selection";
import type { Piece } from "./piece";
import { positionAt } from "./viewer";

/** A place for the playhead, with the label that belongs to it when it is a cadence, a phrase ending, a key change, a tonicization or an open stretch. */
export interface Stop {
  position: number;
  selection?: Selection;
}

/**
 * Returns where a step of a unit takes the playhead from a position.
 * The playhead stays where it is when the piece has no further landmark in that direction.
 */
export function stopAfterStep(
  piece: Piece,
  position: number,
  unit: StepUnit,
  direction: 1 | -1,
): Stop {
  const listening = piece.listening!;
  if (unit === "moment") return { position: position + direction };
  if (unit === "bar") return { position: barStep(listening, position, direction) };
  return nearestStop(stopsOf(piece, unit), position, direction) ?? { position };
}

/**
 * Lists the stops of a unit. Beats and chords also stop at the end of the piece.
 * A cadence, a phrase ending or a key change stops the playhead where the listener first knows of it,
 * which is after it arrives, so that the lanes show it there.
 */
function stopsOf(piece: Piece, unit: Exclude<StepUnit, "moment" | "bar">): Stop[] {
  const at = (time: number) => positionAt(piece, time);
  if (unit === "beat")
    return [...beatsOf(piece), piece.end].map((time) => ({ position: at(time) }));
  if (unit === "keyChange") return keyChangeStops(piece);
  if (unit === "tonicization") return tonicizationStops(piece);
  const landmarks = landmarksOf(piece.finalLanes, unit);
  const stops = landmarks.map((landmark) => ({
    position: knownAt(piece, firstHeardAt(piece, landmark)) ?? at(landmark.time),
    selection: landmark.selection,
  }));
  return unit === "chord" ? [...stops, { position: at(piece.end) }] : stops;
}

/** Returns the position at which the listener knows what is read from the states held after a slice. */
function knownAt({ listening }: Piece, slice: number | undefined): number | undefined {
  return slice === undefined ? undefined : givenSlice(listening!, slice);
}

/**
 * Returns the slice after which the listener first held a cadence or a phrase ending,
 * for a landmark that is one and was heard.
 */
function firstHeardAt(piece: Piece, { selection }: Landmark): number | undefined {
  const { cadences, phrases } = piece.analysis;
  if (selection?.kind === "cadence") {
    const cadence = cadences.top[selection.cadence];
    return cadence && firstHeldAfter(piece.analysis, cadence);
  }
  if (selection?.kind !== "phrase") return undefined;
  const ending = phrases.top[selection.phrase];
  return ending && endingFirstHeldAfter(piece.analysis, ending);
}

/**
 * Lists the key changes of the reading ranked first at the end, each where the listener first knows of it,
 * with its pivot chord when it has one and otherwise the first chord in the new key.
 * The way into or out of a tonicization is left out: the key around it stays, as the Key lane shows.
 */
function keyChangeStops(piece: Piece): Stop[] {
  const nested = nestedKeysAt(piece.analysis, undefined);
  return (piece.analysis.key_changes?.top ?? []).flatMap((change, index): Stop[] => {
    if (isWithinNestedKey(change, nested)) return [];
    const position = knownAt(piece, change.heard?.slice) ?? positionAt(piece, change.time);
    if (change.pivot) return [{ position, selection: { kind: "pivot", change: index } }];
    return [{ position, selection: { kind: "reading", span: change.span, offer: null } }];
  });
}

/** Lists the tonicizations of the reading ranked first at the end, each where the listener first knows of it. */
function tonicizationStops(piece: Piece): Stop[] {
  return (piece.analysis.tonicizations?.top ?? []).map((turn, index) => ({
    position: knownAt(piece, turn.heard?.slice) ?? positionAt(piece, turn.start),
    selection: { kind: "tonicization", tonicization: index },
  }));
}

/** Returns the times of the beats, or of every change in the notes when the measure layout is not known. */
function beatsOf(piece: Piece): number[] {
  if (piece.outline) return beatTimes(piece.outline);
  return piece.listening!.slices.map((slice) => slice.start);
}
