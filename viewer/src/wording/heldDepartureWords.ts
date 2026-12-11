import type { RuleFinding } from "../analysisDocument";
import { qualityWords } from "./chordSymbol";
import { capitalized, listWords } from "./grammar";
import { keyWords } from "./keyWords";
import { noteWords } from "./explanationNotes";
import { has } from "./explanationTypes";

/** Gives the measure in which a slice lies, if known. */
type MeasureOf = (slice: number) => string | undefined;

/** A sentence worded from a finding of `key.held_departure`, with the kind of finding whose principle it rests on. */
export interface HeldDepartureWords {
  text: string;
  about: string;
}

/**
 * Words what `key.held_departure` found at the chord explained, given the findings for the key it favours and
 * for the other: what bore out the change to the favoured key, or else that the other key is entered at a chord
 * of the key left, or was left, before anything bore it out.
 */
export function heldDepartureWords(
  measureOf: MeasureOf,
  favouring: RuleFinding[],
  against: RuleFinding[],
): HeldDepartureWords | undefined {
  const sentence = (clause: string, about: string) => ({ text: `${capitalized(clause)}.`, about });
  const borne = favouring.find((f) => f.kind === "borne_out");
  if (borne) return sentence(borneOutClause(measureOf, borne), "borne_out");
  const charged = against.find((f) => f.kind === "held_departure");
  if (charged) return sentence(chargedClause(charged), "held_departure");
  const left = against.find((f) => f.kind === "left_unborne");
  if (left) return sentence(leftClause(left), "left_unborne");
  return undefined;
}

/** Says what bore out a change of key: a chord with notes the old key lacks, a cadence, or a six-four. */
function borneOutClause(measureOf: MeasureOf, found: RuleFinding): string {
  const [from, to] = keysOf(found);
  const measure = measureOf(found.slice ?? -1);
  const place = measure ? ` in m. ${measure}` : "";
  const change = `bears out the change to ${to}`;
  const outside = ((found.values?.outside_key as string[] | undefined) ?? []).map(noteWords);
  if (has(found, "chord_of_its_own") && outside.length > 0) {
    const verb = outside.length > 1 ? "do" : "does";
    return `the ${chordOf(found)}${place} ${change}: its ${listWords(outside)} ${verb} not belong to ${from}`;
  }
  if (has(found, "chord_of_its_own"))
    return `the ${chordOf(found)}${place}, foreign to ${from}, ${change}`;
  if (has(found, "cadence"))
    return `the authentic cadence on the ${chordOf(found)}${place} ${change}`;
  return `the dominant resolving the cadential six-four${place} ${change}`;
}

function chargedClause(found: RuleFinding): string {
  const [from, to] = keysOf(found);
  return `hearing ${to} here means leaving ${from} at the ${chordOf(found)}, ${belonging(found, from)}; nothing in ${to} has borne the change out yet`;
}

/** Says that a chord belongs to the key left; in minor, to one of its scales, such as the melodic minor. */
function belonging(found: RuleFinding, from: string): string {
  const left = String(found.values?.from);
  const isMinor = left.charAt(0) === left.charAt(0).toLowerCase();
  return isMinor
    ? `whose notes all lie in the scales of ${from}`
    : `which still belongs to ${from}`;
}

function leftClause(found: RuleFinding): string {
  const from = keyWords(String(found.values?.from));
  const left = keyWords(String(found.values?.left));
  return `the music leaves ${left} before anything in it has borne out the change from ${from}`;
}

function keysOf(found: RuleFinding): [string, string] {
  return [keyWords(String(found.values?.from)), keyWords(String(found.values?.to))];
}

/** Names the chord found, as "C minor triad", or "C chord" if its quality has no name. */
function chordOf(found: RuleFinding): string {
  const quality = qualityWords(String(found.values?.quality)) ?? "chord";
  return `${noteWords(String(found.values?.root))} ${quality}`;
}
