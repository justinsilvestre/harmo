import { listWords } from "./grammar";
import { readingName } from "./explanationNotes";
import { keyWords } from "./keyWords";
import type { Reading } from "../analysisDocument";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";

/**
 * Why a reading is not offered at a moment: the listener held it but did not offer it (`held`), held it
 * for the moment and dropped it before the readings were offered (`dropped`), or never held it (`never_held`).
 */
export interface Unoffered {
  status: "held" | "dropped" | "never_held";
  /**
   * Why a held reading is left out: the notes do not support its chord, its chord is offered otherwise,
   * the list is full, a filter, or it costs too much to believe beside the cheapest reading.
   */
  left_out_by?: "evidence" | "figure" | "named" | "count" | "filter" | "cost";
  /** For a reading left out by its cost, the reason in the engine's own words. */
  reason?: string;
  /** For a reading the filter leaves out, the member of its chord that has not sounded yet. */
  unheard?: "root" | "seventh";
  /** Where the reading was dropped, for a reading held for the moment and not offered. */
  dropped?: { time: number; measure: string };
  /** For a reading that no interpretation holds when the readings are offered, what the listener did with it. */
  never_held?: NeverHeld;
}

/** What the listener did with a reading that no interpretation holds when the readings are offered. */
export interface NeverHeld {
  /** The last moment an interpretation held it. */
  last_held?: { time: number; measure: string };
  /** Whether every interpretation holding it then was held beside the others, at another level of detail. */
  beside_beam?: boolean;
  /** How the interpretations that held it went on to hear the chord, when they did not drop it. */
  then_heard_as?: Reading;
  /** Whether the limit on the new readings proposed at once left it out. */
  cut_at_proposal: boolean;
  /** The keys in which the interpretations held hear the same chord. */
  chord_keys: string[];
  /** What a rule found against opening the reading after the interpretation held just before it. */
  ruled_out?: RuledOut;
}

/** A rule's finding against opening a reading after the interpretation held just before the moment. */
export interface RuledOut {
  rule: string;
  /** The kind of the finding, as the rule's principles name it. */
  kind: string;
  /** The key of the reading. */
  key: string;
  /** The key that the interpretation held just before it holds. */
  held: string;
  /** Whether no interpretation held just before the moment may open the reading. */
  by_all: boolean;
}

/** What the section needs besides the explanation's input. */
export interface UnofferedContext {
  /** The reading asked about, as named on the command line or heard first at the end. */
  name: string;
  count: number;
  place(time: number, measure: string): string;
}

/** Says why a reading is not offered. */
export function unofferedSection(
  input: ExplanationInput,
  unoffered: Unoffered,
  context: UnofferedContext,
): ExplanationSection {
  return {
    title: "Why this reading is not offered",
    sentences: [standingSentence(input, unoffered, context)],
  };
}

/** Says where the listener let the reading go, or why it is held and not offered. */
function standingSentence(
  input: ExplanationInput,
  unoffered: Unoffered,
  context: UnofferedContext,
): Sentence {
  const said = (text: string): Sentence => ({ text, sources: [], notes: [] });
  const ruled = unoffered.never_held?.ruled_out;
  const stated = ruled && input.principle?.(ruled.rule, ruled.kind);
  const principle = ruled && stated ? { why: { ...stated, rule: ruled.rule } } : {};
  const { name, count } = context;
  if (unoffered.status === "never_held")
    return { ...said(neverHeldWords(unoffered, context)), ...principle };
  if (unoffered.status === "dropped") {
    const dropped = unoffered.dropped!;
    return said(
      `The listener held ${name} for this moment until ${context.place(dropped.time, dropped.measure)}, where it was dropped.`,
    );
  }
  if (unoffered.left_out_by === "cost" && unoffered.reason) return said(unoffered.reason);
  const why =
    unoffered.left_out_by === "evidence"
      ? "The notes heard do not support its chord: its root, third or seventh does not sound, the bass it names does not sound lowest, or another chord fits the notes better."
      : unoffered.left_out_by === "figure"
        ? "The note in its bass is only one note of a broken chord, struck off the beat, and the chord is offered over the lowest bass it has had."
        : unoffered.left_out_by === "named"
          ? "The notes support its chord, but such a chord is offered once, named in a key already offered or in a key that the recent notes favour as much as any."
          : unoffered.left_out_by === "count"
            ? `The ${count} places of the list are taken by other readings.`
            : unoffered.unheard === "root"
              ? "It names a seventh chord whose root has not sounded yet, and such a reading is left out."
              : "It names a seventh chord whose seventh has not sounded yet, and such a reading is left out.";
  return said(`Heard as ${name}, the chord is held but not offered. ${why}`);
}

/** Says what the listener did with a reading that no interpretation holds when the readings are offered. */
function neverHeldWords(unoffered: Unoffered, context: UnofferedContext): string {
  const never = unoffered.never_held;
  const { name } = context;
  const none = `No interpretation the listener holds when the readings are offered hears the chord as ${name}.`;
  if (!never) return none;
  const chord = chordKeysWords(never.chord_keys);
  const ruled = never.ruled_out ? ruledOutWords(never.ruled_out) : "";
  if (never.ruled_out?.by_all) return `${none}${ruled}${chord}`;
  if (never.last_held) {
    const held = `The listener held ${name} for this moment until ${context.place(never.last_held.time, never.last_held.measure)}.`;
    const heardAs = never.then_heard_as && readingName(never.then_heard_as);
    const then = unoffered.dropped
      ? ` Then it was dropped.`
      : heardAs
        ? ` After that, the interpretations that held it hear the chord as ${heardAs} instead.`
        : never.beside_beam
          ? " After that, no interpretation holds it. It was held only beside the others, at another level of detail."
          : " After that, no interpretation holds it.";
    return `${held}${then}`;
  }
  if (never.cut_at_proposal)
    return `${none}${ruled} More new readings were proposed at once than the listener considers, and only those that fit the notes best were kept.${chord}`;
  const unopened = ruled
    ? " No other interpretation opened it either."
    : " No interpretation opened it here.";
  return `${none}${ruled}${unopened}${chord}`;
}

/** Says why a reading may not open after the interpretation held just before the moment, or after any. */
function ruledOutWords(ruled: RuledOut): string {
  const [key, held] = [keyWords(ruled.key), keyWords(ruled.held)];
  if (ruled.by_all)
    return ` No interpretation held just before it may hear the chord in ${key}: the chord's notes do not all lie in that key's scale, and it is a chord of none of the keys they hold, so the music cannot enter ${key} at this chord.`;
  return ` The interpretation held just before it holds ${held}, and may not hear the chord in ${key}: the chord's notes do not all lie in that key's scale, and it is not a chord of ${held}, so the music cannot enter ${key} from there at this chord.`;
}

function chordKeysWords(keys: string[]): string {
  if (keys.length === 0) return "";
  return ` The interpretations held hear the same chord in ${listWords(keys.map((key) => keyWords(key)))}.`;
}
