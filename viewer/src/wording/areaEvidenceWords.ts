import type { RuleFinding } from "../analysisDocument";
import { qualityWords } from "./chordSymbol";
import { capitalized, listWords } from "./grammar";
import { keyWords } from "./keyWords";
import { noteWords } from "./explanationNotes";
import { has } from "./explanationTypes";

/** Gives the measure in which a slice lies, if known. */
type MeasureOf = (slice: number) => string | undefined;

/** A sentence worded from a finding of `key.area_evidence`, with the kind of finding whose principle it rests on. */
export interface AreaEvidenceWords {
  text: string;
  about: string;
}

/**
 * Words what `key.area_evidence` found at the chord explained, given the findings for the key it favours and
 * for the other: the evidence heard that establishes the favoured key, or else what the other key still lacks
 * as the music turns to it or leaves it.
 */
export function areaEvidenceWords(
  measureOf: MeasureOf,
  favouring: RuleFinding[],
  against: RuleFinding[],
): AreaEvidenceWords | undefined {
  const sentence = (clause: string, about: string) => ({ text: `${capitalized(clause)}.`, about });
  const heard = favouring.find((f) => f.kind === "evidence_heard");
  if (heard) return sentence(heardClause(measureOf, heard), "evidence_heard");
  const entered = against.find((f) => f.kind === "area_entered");
  const enteredWords = entered && enteredClause(entered);
  if (enteredWords) return sentence(enteredWords, "area_entered");
  const left = against.find((f) => f.kind === "area_left");
  const leftWords = left && leftClause(left);
  if (leftWords) return sentence(leftWords, "area_left");
  return undefined;
}

/** Says what the music heard in a key area adds to establish it: a cadence, a chord of its own or its tonic. */
function heardClause(measureOf: MeasureOf, found: RuleFinding): string {
  const key = keyWords(String(found.values?.key));
  const measure = measureOf(found.slice ?? -1);
  if (has(found, "new_cadence"))
    return measure
      ? `by m. ${measure}, a cadence in ${key} has confirmed the key`
      : `a cadence in ${key} has confirmed the key`;
  const place = measure ? ` in m. ${measure}` : "";
  const outside = ((found.values?.outside_key as string[] | undefined) ?? []).map(noteWords);
  const from = found.values?.from ? keyWords(String(found.values.from)) : undefined;
  if (has(found, "new_own_chord") && outside.length > 0 && from) {
    const verb = outside.length > 1 ? "do" : "does";
    return `the ${chordOf(found)}${place} helps establish ${key}: its ${listWords(outside)} ${verb} not belong to ${from}`;
  }
  return `the tonic chord of ${key}${place} helps establish the key`;
}

/** Says that the music turns to a key at a chord that does not yet establish it, and what it lacks. */
function enteredClause(found: RuleFinding): string | undefined {
  const [from, to] = [keyWords(String(found.values?.from)), keyWords(String(found.values?.to))];
  const missing = missingWords(found, from, to);
  if (missing.length === 0) return undefined;
  return `hearing ${to} here means turning to it from ${from} at the ${chordOf(found)}, with no ${listWords(missing, "or")} heard yet`;
}

/** Says that the music leaves a key area before it was established, and what it lacked. */
function leftClause(found: RuleFinding): string | undefined {
  const left = keyWords(String(found.values?.left));
  const missing = missingWords(found, "the key before it", left);
  if (missing.length === 0) return undefined;
  return `the music leaves ${left} with no ${listWords(missing, "or")} heard in it`;
}

/** Names the kinds of evidence that a finding records as missing for the area in `key`, entered from `from`. */
function missingWords(found: RuleFinding, from: string, key: string): string[] {
  const words = [
    has(found, "no_tonic") ? `tonic chord of ${key}` : "",
    has(found, "no_cadence") ? `cadence in ${key}` : "",
    has(found, "no_own_chord") ? `chord that ${from} lacks` : "",
  ];
  return words.filter((w) => w !== "");
}

/** Names the chord found, as "C minor triad", or "C chord" if its quality has no name. */
function chordOf(found: RuleFinding): string {
  const quality = qualityWords(String(found.values?.quality)) ?? "chord";
  return `${noteWords(String(found.values?.root))} ${quality}`;
}
