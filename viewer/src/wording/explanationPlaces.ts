import { listWords } from "./grammar";
import { measureRangeWords } from "./measuresWords";
import type { ExplanationInput } from "./explanationTypes";

/** The most places named one by one; beyond it a list of places is summed up by its count and its measures. */
const PLACES_NAMED = 4;

type Place = { measure: string; beat: number };

/** The stretch of music that the offered readings share: from the latest start to the latest end of their chords. */
function stretchOf(input: ExplanationInput): [number, number] {
  const spans = input.offers.flatMap((offer) => (offer.span ? [offer.span] : []));
  if (spans.length === 0) return [0, 0];
  return [Math.max(...spans.map((s) => s[0])), Math.max(...spans.map((s) => s[1]))];
}

/**
 * Reports whether a place in a measure must name it: unless the stretch the readings share lies within that
 * one measure, beats alone would not say where the place is.
 */
export function needsMeasure(input: ExplanationInput, measure: string): boolean {
  const [start, end] = stretchOf(input);
  const first = input.beatOf(start)?.measure;
  const last = input.beatOf(Math.max(start, end - 1e-3))?.measure;
  return first !== last || measure !== first;
}

function placesOf(input: ExplanationInput, onsets: number[]): Place[] | undefined {
  const places = [...new Set(onsets)].sort((a, b) => a - b).map((time) => input.beatOf(time));
  return places.some((place) => place === undefined) ? undefined : (places as Place[]);
}

/** Writes a beat number with at most two decimals. */
function beatNumber(beat: number): string {
  return String(Math.round(beat * 100) / 100);
}

/** Sums up many places: "at 12 places across mm. 91–128". */
function manyPlacesWords(places: Place[]): string {
  const [first, last] = [places[0]!.measure, places.at(-1)!.measure];
  const across = first === last ? "in" : "across";
  return `at ${places.length} places ${across} ${measureRangeWords(first, last)}`;
}

/**
 * Names the places of a set of onsets: "beat 3", "beats 3 and 4", or "m. 15, beat 3" when asked for the
 * measure, or where the place lies outside the one measure of the stretch the readings share.
 */
export function onsetsWords(
  input: ExplanationInput,
  onsets: number[],
  withMeasure = false,
): string {
  const known = placesOf(input, onsets);
  if (!known) return "";
  const measures = [...new Set(known.map((place) => place.measure))];
  const beats = listWords(known.map((place) => beatNumber(place.beat)));
  const beatWord = known.length > 1 ? "beats" : "beat";
  if (measures.length > 1)
    return listWords(known.map((p) => `m. ${p.measure}, beat ${beatNumber(p.beat)}`));
  const named = withMeasure || needsMeasure(input, measures[0]!);
  return named ? `m. ${measures[0]}, ${beatWord} ${beats}` : `${beatWord} ${beats}`;
}

/**
 * Says where some notes are struck, as a teacher would, with its preposition: "on beat 2", "on beats 2 and 4",
 * "on the off-beat after beat 2", "on the last sixteenth of beat 2", or "in beat 2" for other fractions.
 * It names the measure unless the stretch the readings share lies within it: "on beat 2 of m. 15".
 * Many places are summed up: "at 12 places across mm. 91–128".
 */
export function atWords(input: ExplanationInput, onsets: number[]): string {
  const known = placesOf(input, onsets);
  if (!known) return "";
  if (known.length > PLACES_NAMED) return manyPlacesWords(known);
  if (new Set(known.map((place) => place.measure)).size > 1)
    return `at ${listWords(known.map((p) => `m. ${p.measure}, beat ${beatNumber(p.beat)}`))}`;
  const inMeasure = needsMeasure(input, known[0]!.measure) ? ` of m. ${known[0]!.measure}` : "";
  return `${beatsWords(known)}${inMeasure}`;
}

/** Says where in one measure some notes are struck, by their beats alone: "on the off-beats after beats 2 and 3". */
function beatsWords(known: Place[]): string {
  const fraction = (beat: number) => Math.round((beat % 1) * 100) / 100;
  const kinds = new Set(known.map((place) => fraction(place.beat)));
  const whole = known.map((place) => String(Math.floor(place.beat)));
  const beats = (count: number) => (count > 1 ? "beats" : "beat");
  if (kinds.size === 1 && kinds.has(0)) return `on ${beats(whole.length)} ${listWords(whole)}`;
  if (kinds.size === 1 && kinds.has(0.5))
    return `on the off-beat${whole.length > 1 ? "s" : ""} after ${beats(whole.length)} ${listWords(whole)}`;
  const each = known.map((place) => partOfBeatWords(fraction(place.beat), Math.floor(place.beat)));
  return listWords([...new Set(each)]);
}

function partOfBeatWords(part: number, beat: number): string {
  if (part === 0) return `on beat ${beat}`;
  if (part === 0.5) return `on the off-beat after beat ${beat}`;
  if (part === 0.25) return `on the second sixteenth of beat ${beat}`;
  if (part === 0.75) return `on the last sixteenth of beat ${beat}`;
  return `in beat ${beat}`;
}
