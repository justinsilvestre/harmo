import type { AnalysisDocument, HeldSegment, KeyStatus, Offered, Slice } from "../analysisDocument";
import { isSameReading } from "../wording/readingWords";

/** What the listener held as the piece went on: for each slice, the whole reading held after it. */
export interface Listening {
  slices: Slice[];
  /** The segments held after each slice, in time order. Unchanged segments are shared between slices. */
  held: HeldSegment[][];
  /** What was offered for the music at each time where some reading begins a chord. */
  places: Map<number, PlaceOffers>;
}

/** The readings offered where a chord begins, at the time and once settled, and whether the key was open there. */
export interface PlaceOffers {
  measure: string;
  atTheTime: Offered;
  settled?: Offered;
  keyStatus: KeyStatus | null;
  lags: OfferLags;
}

/** How many quarter notes after a chord begins the states are held that offer its readings at the time and once settled. */
interface OfferLags {
  atTheTime: number;
  settled: number;
}

/** The readings offered where a chord begins as a listener knows them at some point, and whether the key was open there. */
export interface OfferedPlace {
  measure: string;
  offered: Offered;
  /** How many quarter notes after the chord began the readings could be given. */
  lag: number;
  keyStatus: KeyStatus | null;
}

/** The readings offered where the span of the reading ranked first at the end begins, once settled where the document gives them. */
export interface ShownOffers {
  offered: Offered;
  /** How many quarter notes after the chord began the readings could be given. */
  lag: number;
}

/**
 * Returns how many quarter notes after a chord began the readings offered for it could be given, or the lag at which
 * the states were held for a document that does not say.
 */
function givenAfter(offered: Offered, start: number, lag: number): number {
  return offered.given_at === undefined ? lag : roundedTime(offered.given_at - start);
}

/** Rounds a time so that a third of a quarter note is written in two places. */
function roundedTime(time: number): number {
  return Math.round(time * 100) / 100;
}

/** Returns the lags at which the document takes the readings offered at the time and once settled. */
function offerLagsOf(document: AnalysisDocument): OfferLags {
  const { lag, settled_lag } = document.offer_settings;
  return { atTheTime: lag, settled: settled_lag ?? lag };
}

/** Returns the readings offered for a span that the whole-piece view shows: those offered once settled. */
export function spanOffers(
  document: AnalysisDocument,
  span: { start: number; offered: Offered; settled?: Offered },
): ShownOffers {
  const { settled, start } = span;
  if (!settled) return offersAtTheTime(document, span);
  return { offered: settled, lag: givenAfter(settled, start, offerLagsOf(document).settled) };
}

/** Returns the readings offered for a span at the time. */
export function offersAtTheTime(
  document: AnalysisDocument,
  { start, offered }: { start: number; offered: Offered },
): ShownOffers {
  return { offered, lag: givenAfter(offered, start, offerLagsOf(document).atTheTime) };
}

/** Rebuilds the reading held after every slice, or returns undefined for a document without moments. */
export function listeningOf(document: AnalysisDocument): Listening | undefined {
  const { slices, moments } = document;
  if (!slices || !moments || slices.length === 0 || moments.length !== slices.length)
    return undefined;
  const held: HeldSegment[][] = [];
  let current: HeldSegment[] = [];
  for (const moment of moments) {
    current = withChangedTail(current, moment.segments);
    held.push(current);
  }
  return { slices, held, places: placesOf(document) };
}

/** Gathers what was offered at the start of each span of the reading ranked first at the end and at every other held start. */
function placesOf(document: AnalysisDocument): Map<number, PlaceOffers> {
  const lags = offerLagsOf(document);
  const places = new Map<number, PlaceOffers>();
  for (const { start, measure, offered, settled, key_status } of [
    ...document.segments,
    ...(document.held_starts ?? []),
  ])
    places.set(start, { measure, atTheTime: offered, settled, keyStatus: key_status, lags });
  return places;
}

/**
 * Returns what was offered for the chord that begins at a time, once the listener
 * who holds the states after a slice holds those that offer it:
 * the readings offered once settled when the listener has come that far, and before then those offered at the time.
 */
export function offeredBy(
  listening: Listening,
  slice: number,
  start: number,
): OfferedPlace | undefined {
  const place = listening.places.get(start);
  if (!place || place.atTheTime.beam_slice > slice) return undefined;
  const { measure, keyStatus, settled, lags } = place;
  return settled && settled.beam_slice <= slice
    ? { measure, keyStatus, offered: settled, lag: givenAfter(settled, start, lags.settled) }
    : {
        measure,
        keyStatus,
        offered: place.atTheTime,
        lag: givenAfter(place.atTheTime, start, lags.atTheTime),
      };
}

/** Returns the slice that must have been heard before what is read from the states held after a slice can be given. */
export function givenSlice(listening: Listening, slice: number): number {
  return listening.slices[slice]?.given_slice ?? slice;
}

/**
 * Returns the last slice whose states a listener who has heard up to a slice can report, or -1 where the rules have
 * not yet heard all they listen to for any.
 */
export function latestHeld(listening: Listening, slice: number): number {
  let held = slice;
  while (held >= 0 && givenSlice(listening, held) > slice) held -= 1;
  return held;
}

/** Returns the measure in which the slice sounding at a time begins. */
export function measureAtTime(listening: Listening, time: number): string {
  return listening.slices[sliceAt(listening, time)]?.measure ?? "";
}

/** Replaces the segments from the first listed one on, and keeps those before it. */
function withChangedTail(held: HeldSegment[], listed: HeldSegment[]): HeldSegment[] {
  const first = listed[0];
  if (!first) return held;
  const kept = firstIndexFrom(held, first.start);
  return [...held.slice(0, kept), ...listed];
}

/** Finds by bisection the first segment that starts at or after a time. */
function firstIndexFrom(segments: HeldSegment[], time: number): number {
  let [low, high] = [0, segments.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (segments[middle]!.start < time) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** Returns the index of the slice sounding at a time: the last slice of the piece from its end on. */
export function sliceAt(listening: Listening, time: number): number {
  const { slices } = listening;
  let [low, high] = [0, slices.length - 1];
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (slices[middle]!.start <= time) low = middle;
    else high = middle - 1;
  }
  return low;
}

/** Returns the segment that covers a time in a reading, if any. */
export function segmentAt<Segment extends HeldSegment>(
  segments: Segment[],
  time: number,
): Segment | undefined {
  const index = firstIndexFrom(segments, time + 1e-9) - 1;
  const segment = segments[index];
  return segment && time < segment.end ? segment : undefined;
}

/** Reports whether two segments are the same chord begun at the same place, whatever their length. */
export function isSameChord(a: HeldSegment, b: HeldSegment): boolean {
  return a.start === b.start && isSameReading(a.reading, b.reading);
}
