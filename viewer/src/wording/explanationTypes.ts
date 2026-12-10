import type { StatedPrinciple } from "../catalog";
import type { Condition, FoundNote, JointOffer, Reading, RuleFinding } from "../analysisDocument";
import type { Rival } from "./anotherHearing";

/**
 * Where a sentence of an explanation comes from: a rule's finding in one offered reading (or in a segment
 * that follows it, `following`), a rule's share of a change of hearing or of the gap below the reading ranked
 * first of a reading not offered (`unoffered`) or of its lead-in into a new chord (`merge`), what an offered reading's
 * hypothesis remembered, by kind of memory, or a record of the document that holds what later music did.
 */
export type Source =
  | { kind: "finding"; offer: number; finding: number; following?: number }
  | { kind: "revision"; revision: number; rule: number }
  | { kind: "unoffered"; rule: number }
  | { kind: "merge"; rule: number }
  | { kind: "rival"; rule: number }
  | { kind: "keyChange"; index: number }
  | { kind: "cadence"; index: number }
  | { kind: "rank"; offer: number }
  | {
      kind: "memory";
      offer: number;
      memory: "memory.key_held" | "memory.open_items" | "memory.cadences_heard";
    };

/**
 * The reasoning of a sentence that draws a conclusion from a finding's conditions: the conclusion is for
 * the reading the finding scores or against it, the reasons bear the same way and the concessions,
 * given after "although", the other.
 */
export interface Argument {
  conclusion: "for" | "against";
  reasons: Condition[];
  concessions: Condition[];
}

/** A sentence of an explanation with the sources it is written from and the notes it names. */
export interface Sentence {
  text: string;
  /** A further reason, given behind a "more reasons" disclosure rather than in the text. */
  more?: boolean;
  sources: Source[];
  notes: FoundNote[];
  /** The principle of the rule behind the sentence, which says why, in a teacher's words. */
  why?: StatedPrinciple & { rule: string };
  argument?: Argument;
}

/** The readings as the answers to two questions: a row for each answer to one, a column for each answer to the other. */
export interface ReadingTable {
  columns: string[];
  rows: { answer: string; cells: string[] }[];
}

export interface ExplanationSection {
  title: string;
  sentences: Sentence[];
  table?: ReadingTable;
}

/** What an explanation is written from: the readings offered for one chord, and how to name places in the score. */
export interface ExplanationInput {
  offers: JointOffer[];
  /** The index of the offer being inspected. */
  inspected: number;
  /** Gives the measure number and beat of a time. */
  beatOf(time: number): { measure: string; beat: number } | undefined;
  /** Gives the measure number of a slice. */
  measureOf(slice: number): string | undefined;
  /** Gives the time at which a slice begins. */
  timeOf?(slice: number): number | undefined;
  /** Gives the principle a rule states for a kind of finding, as "seventh.short", or for the kind alone. */
  principle?(rule: string, about: string): StatedPrinciple | undefined;
  /** Another reading of the place, with each rule's share of the gap between it and the reading explained. */
  rival?: Rival;
}

/** A finding together with where it sits in the input, so that a sentence can cite it. */
export interface Located {
  finding: RuleFinding;
  source: Source;
  reading: Reading;
}

/** Returns an offer's findings by a rule, and by kind if given, with their sources. */
export function findingsOf(
  input: ExplanationInput,
  offer: number,
  rule: string,
  kind?: string,
): Located[] {
  const found = input.offers[offer]?.findings ?? [];
  const reading = input.offers[offer]!.reading;
  return found.flatMap((finding, index) =>
    finding.rule === rule && (kind === undefined || finding.kind === kind)
      ? [{ finding, source: { kind: "finding" as const, offer, finding: index }, reading }]
      : [],
  );
}

/** Returns the findings by a rule, and by kind if given, of the segments that follow an offer's own. */
export function followingFindingsOf(
  input: ExplanationInput,
  offer: number,
  rule: string,
  kind?: string,
): Located[] {
  const following = input.offers[offer]?.following ?? [];
  return following.flatMap((segment, index) =>
    segment.findings.flatMap((finding, at) =>
      finding.rule === rule && (kind === undefined || finding.kind === kind)
        ? [
            {
              finding,
              source: { kind: "finding" as const, offer, finding: at, following: index },
              reading: segment.reading,
            },
          ]
        : [],
    ),
  );
}

/** Reports whether a condition of the given name applied in a finding. */
export function has(finding: RuleFinding, name: string): boolean {
  return (finding.conditions ?? []).some((condition) => condition.name === name);
}

/** Builds a sentence from its text and the findings it is written from. */
export function sentence(text: string, from: Located[], notes: FoundNote[] = []): Sentence {
  return { text, sources: from.map((located) => located.source), notes };
}

/**
 * Gives a sentence the principle that its rule states for a finding's kind and condition, or for its kind
 * alone, as the reason why.
 */
export function because(
  input: ExplanationInput,
  item: Sentence,
  rule: string,
  about: string,
): Sentence {
  const kind = about.split(".")[0]!;
  const stated = input.principle?.(rule, about) ?? input.principle?.(rule, kind);
  return stated ? { ...item, why: { ...stated, rule } } : item;
}
