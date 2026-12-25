import type { Preference } from "../analysisDocument";

/**
 * What became of every reading that harmo considered at each moment: which steps it passed, and the step that stopped it.
 * `harmo table --json` writes it. Readings, notes, sources and reasons are listed once and named by their places in the lists.
 */
export interface MomentTables {
  steps: TableStep[];
  /** How many quarter notes after each moment the states are held that offer its readings. */
  lag: number;
  readings: TableReading[];
  notes: TableNote[];
  /** The rules that the reasons rest on, each with its source and page. */
  sources: string[];
  reasons: TableReason[];
  /** Why readings offered are preferred. */
  preferences?: Preference[];
  /** What blind judges were asked about in past rounds, with their verdicts. */
  judged?: Judged[];
  moments: TableMoment[];
}

/** A step that a reading goes through, a column of the table. */
export interface TableStep {
  id: string;
  name: string;
  /** The question that the step answers. */
  asks: string;
}

export interface TableReading {
  key: string;
  figure: string;
  chord: string;
  /** The notes of its chord, from the root: "B D F# A". */
  notes: string;
}

/** A note of the score, with its octave, by the time it is struck. */
export interface TableNote {
  name: string;
  onset: number;
}

/** A reading, chord or key of one moment with the verdicts that blind judges gave on it. */
export interface Judged {
  time: number;
  subject: "reading" | "chord" | "key";
  /** The reading, chord or key as the judges were given it, such as "A: ii7". */
  named: string;
  judgements: { verdict: string; reason: string; by: string }[];
}

/** Why a reading passed a step, or why the step stopped it. */
export interface TableReason {
  step: number;
  stops: boolean;
  /** The name of the rule that decided. */
  rule: string;
  /** A few words, such as "D does not sound". */
  short: string;
  says: string;
  source?: number;
  /** The slice at which it was decided. */
  slice: number;
  notes?: number[];
  /** The notes that would have to sound and do not. `notes` then names those that do. */
  silent?: string[];
}

export interface TableRow {
  reading: number;
  /** Its rank among the readings offered, where it is offered. */
  rank?: number;
  /** Why it is preferred, by its place in the list of preferences; absent for a reading that is only possible. */
  preferred?: number;
  reasons: number[];
  /** The reading that took the earlier steps, where this one is another name for its chord. */
  through?: number;
  /** The verdicts on the reading, its chord or its key at this moment, by their places in the list of those judged. */
  judged?: number[];
}

export interface TableMoment {
  slice: number;
  /** The slice from whose states its readings are offered. */
  until: number;
  /** The last slice that must have been heard before they can be given. */
  given?: number;
  rows: TableRow[];
  experts?: number[];
  /** How many more readings stopped at the moment itself, before any interpretation held them. */
  others: number;
}

/** Reads the tables that a page carries: JSON compressed with gzip and written in base64. */
export async function readMomentTables(base64: string): Promise<MomentTables> {
  const bytes = Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
  const text = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
  return (await new Response(text).json()) as MomentTables;
}

/** Returns the reason of a row at a step, if it reached the step. */
export function reasonAt(
  tables: MomentTables,
  row: TableRow,
  step: number,
): TableReason | undefined {
  return row.reasons.map((place) => tables.reasons[place]!).find((reason) => reason.step === step);
}

/** Returns the notes that a reason names. */
export function notesOf(tables: MomentTables, reason: TableReason): TableNote[] {
  return (reason.notes ?? []).map((place) => tables.notes[place]!);
}

/** Says how many judges found a reading, or its chord or key, wrong: "judged wrong by 2 of 2". */
export function judgedWords(judged: Judged): string {
  const count = judged.judgements.length;
  const wrong = judged.judgements.filter((judgement) => judgement.verdict === "wrong").length;
  const what = judged.subject === "reading" ? "" : `${judged.subject} `;
  return wrong === 0
    ? `${what}judged not wrong by ${count}`
    : `${what}judged wrong by ${wrong} of ${count}`;
}
