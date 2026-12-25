import type { Listening } from "../listening/listening";

/**
 * The point of view of the lanes: what the listener held after a slice, which is -1 before anything can be given,
 * or undefined for the reading ranked first at the end of the whole piece.
 */
export type Heard = { listening: Listening; slice: number } | undefined;

/** Returns the time up to which the listener gives readings of the piece. */
export function heardUntil(heard: Heard): number {
  return heard ? (heard.listening.slices[heard.slice]?.end ?? 0) : Infinity;
}
