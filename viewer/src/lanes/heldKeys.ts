import type { AnalysisDocument, HeldSegment } from "../analysisDocument";
import { type Heard, heardUntil } from "./heard";
import { type NestedKey, nestedKeysAt } from "./nestedKeys";

/** A stretch of the committed key as the listener knows it, with the key that led at the time. */
export interface KeyStretch {
  start: number;
  end: number;
  /** The committed key: the key the listener holds. */
  key: string;
  /** The key of the first reading held at the time, which may differ from the committed key. */
  leading: string;
  /** The first slice of the stretch. */
  slice: number;
}

/** A band of the Key lane: one committed key over the stretches that share it. */
export interface KeyBand {
  start: number;
  end: number;
  key: string;
  stretches: KeyStretch[];
}

/** The keys that the Key lane shows the listener at a moment. */
export interface HeldKeys {
  bands: KeyBand[];
  /** The tonicizations of the reading held that lie inside a band of the key around them. */
  nested: NestedKey[];
}

/**
 * Returns the stretches of the committed key that the listener at a moment knows of.
 * The last one lasts up to the music heard: the listener keeps a key until another takes over.
 */
export function keyStretchesAt(
  document: AnalysisDocument,
  heard: NonNullable<Heard>,
): KeyStretch[] {
  const known = (document.committed_keys ?? []).filter((entry) => entry.beam_slice <= heard.slice);
  const until = heardUntil(heard);
  return known.map((entry, index) => ({
    start: entry.time,
    end: known[index + 1]?.time ?? until,
    key: entry.key,
    leading: entry.leading_key,
    slice: entry.slice,
  }));
}

/** Joins neighbouring stretches of one committed key into bands. */
export function keyBandsOf(stretches: KeyStretch[]): KeyBand[] {
  const bands: KeyBand[] = [];
  for (const stretch of stretches) {
    const last = bands.at(-1);
    if (last && last.key === stretch.key) {
      last.end = stretch.end;
      last.stretches.push(stretch);
    } else
      bands.push({
        start: stretch.start,
        end: stretch.end,
        key: stretch.key,
        stretches: [stretch],
      });
  }
  return bands;
}

/**
 * Returns the keys shown to the listener at a moment: the bands of the committed key,
 * and the tonicizations of the reading held that begin inside a band of the key around them.
 * A tonicization is shown up to the end of its band: where the listener went on to commit to another key,
 * the band of that key takes over. One that begins under another committed key is not shown,
 * since the listener was not in the key it turns away from.
 */
export function heldKeysAt(document: AnalysisDocument, heard: NonNullable<Heard>): HeldKeys {
  const bands = keyBandsOf(keyStretchesAt(document, heard));
  const nested = nestedKeysAt(document, heard).flatMap((found) => {
    const band = bands.find(
      ({ key, start, end }) =>
        key === found.turn.home && start <= found.turn.start && found.turn.start < end,
    );
    return band ? [{ ...found, end: Math.min(found.end, band.end) }] : [];
  });
  return { bands, nested };
}

/**
 * Returns the key that the Key lane shows over the start of a segment: the key of the tonicization
 * it lies in when the reading writes that stretch in the tonicized key, otherwise the band's key.
 * Where no band is known yet, it is the segment's own key.
 */
export function shownKeyOf(keys: HeldKeys, segment: HeldSegment): string {
  const around = keys.nested.find(
    ({ turn, end }) => turn.start <= segment.start && segment.start < end,
  );
  if (around?.turn.notation === "brief_key_area") return around.turn.key;
  const band = keys.bands.find(
    (found) => found.start <= segment.start && segment.start < found.end,
  );
  return band?.key ?? segment.reading.key;
}
