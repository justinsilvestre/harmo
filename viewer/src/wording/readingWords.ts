import type { CadenceName, Reading } from "../analysisDocument";
import { capitalized, withArticle } from "./grammar";

/** Names a reading in full: "V7/IV in G". */
export function readingInKey(reading: Reading): string {
  return `${reading.figure} in ${reading.key}`;
}

/** Names a reading beside another: the Roman numeral alone in the same key, otherwise "C: V7". */
export function readingBeside(reading: Reading, contextKey: string): string {
  return reading.key === contextKey ? reading.figure : `${reading.key}: ${reading.figure}`;
}

export function isSameReading(a: Reading, b: Reading): boolean {
  return (
    a.key === b.key && a.figure === b.figure && a.chord === b.chord && a.inversion === b.inversion
  );
}

const CADENCE_KINDS: Record<string, string> = {
  PAC: "perfect authentic cadence",
  IAC: "imperfect authentic cadence",
  HC: "half cadence",
  DC: "deceptive cadence",
  EC: "evaded cadence",
  PC: "plagal cadence",
};

/** Names a cadence briefly: "PAC in G". */
export function cadenceWords(cadence: CadenceName): string {
  return `${cadence.kind} in ${cadence.key}`;
}

/** Spells out a cadence's kind: "perfect authentic cadence". */
export function cadenceKindWords(kind: string): string {
  return CADENCE_KINDS[kind] ?? kind;
}

/** Names a cadence in words with its article, to stand in a sentence: "a perfect authentic cadence in G". */
export function cadenceInKeyWords(cadence: CadenceName): string {
  return `${withArticle(cadenceKindWords(cadence.kind))} in ${cadence.key}`;
}

/** Names a cadence in words to begin a sentence: "Perfect authentic cadence in G". */
export function cadenceNameWords(cadence: CadenceName): string {
  return `${capitalized(cadenceKindWords(cadence.kind))} in ${cadence.key}`;
}

/** Says what kind of cadence arrives where: "Perfect authentic cadence, arriving at m. 4, beat 1". */
export function cadenceArrivalWords(kind: string, place: string): string {
  return `${capitalized(cadenceKindWords(kind))}, arriving at ${place}`;
}
