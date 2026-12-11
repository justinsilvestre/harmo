import type { JointOffer, Reading, RevisionRule } from "../analysisDocument";
import { capitalized, listWords } from "./grammar";
import { readingName } from "./explanationNotes";
import { keyWords } from "./keyWords";
import { type Reason, reasonClause } from "./explanationHindsight";
import type { ExplanationInput, ExplanationSection, Sentence, Source } from "./explanationTypes";
import { type Merge, mergeWords, newChordWords } from "./explanationMerge";

/**
 * Why a reading is not offered at a moment: the search held it below the readings offered (`held`), held it
 * for the moment and dropped it before the readings were offered (`dropped`), or never held it (`never_held`).
 * The rules' shares are of the gap between the reading ranked first and this one, positive where a rule
 * favours the first; `to` holds what each found in the first, `from` what it found in this reading.
 */
export interface Unoffered {
  status: "held" | "dropped" | "never_held";
  /**
   * Why a held reading is left out: the notes do not support its chord, its chord is offered otherwise, it lies
   * beyond the offer margin where the notes state no chord, the list is full, or a filter.
   */
  left_out_by?: "evidence" | "named" | "margin" | "count" | "filter";
  /** For a reading the filter leaves out, the member of its chord that has not sounded yet. */
  unheard?: "root" | "seventh";
  /** The reading as its best holder heard it when it was last held. */
  offer?: JointOffer;
  /** The reading ranked first in the same beam. */
  first?: Reading;
  /** Its place among the readings of that beam, the first being 1. */
  rank?: number;
  gap?: number;
  dropped?: { time: number; measure: string; cause: string; score_gap: number };
  rules: RevisionRule[];
  /**
   * Where it was dropped, when a new chord began there after another interpretation than the one holding
   * it; its rules then take the place of `rules` among the reasons.
   */
  merge?: Merge;
  /** For a reading that no interpretation holds when the readings are offered, what the search did with it. */
  never_held?: NeverHeld;
}

/** What the search did with a reading that no interpretation holds when the readings are offered. */
export interface NeverHeld {
  /** The last moment an interpretation held it; `rank`, `gap` and `rules` above describe it then. */
  last_held?: { time: number; measure: string };
  /** Whether every interpretation holding it then was held beside the beam, at another level of detail. */
  beside_beam?: boolean;
  /** How the interpretations that held it went on to hear the chord, when they did not drop it. */
  then_heard_as?: Reading;
  /** Where the search proposed it and dropped it at once, when no interpretation ever held it. */
  proposed?: { time: number; measure: string; cause: string; rank: number; gap: number };
  /** Whether the limit on the new readings proposed at once left it out. */
  cut_at_proposal: boolean;
  /** The keys in which the interpretations held hear the same chord. */
  chord_keys: string[];
  /** The reading as held by a search that keeps the best interpretation holding it. */
  forced?: Unoffered;
  /** What a rule found against opening the reading after the interpretation ranked first just before it. */
  ruled_out?: RuledOut;
}

/** A rule's finding against opening a reading after the interpretation ranked first just before the moment. */
export interface RuledOut {
  rule: string;
  /** The kind of the finding, as the rule's principles name it. */
  kind: string;
  /** The key of the reading. */
  key: string;
  /** The key that the interpretation ranked first holds. */
  held: string;
  /** Whether no interpretation held just before the moment may open the reading. */
  by_all: boolean;
}

/**
 * Takes the comparison with the reading ranked first from the search that kept the reading, where the real
 * search never held it, so that the reasons can be given.
 */
export function withForced(unoffered: Unoffered): Unoffered {
  const forced = unoffered.never_held?.forced;
  if (!forced) return unoffered;
  const { offer, first, rank, gap, rules } = forced;
  return { ...unoffered, offer, first, rank, gap, rules };
}

/** What the section needs besides the explanation's input. */
export interface UnofferedContext {
  /** The reading asked about, as named on the command line or heard first at the end. */
  name: string;
  margin: number;
  count: number;
  place(time: number, measure: string): string;
  /** A rule's summary, from the catalog. */
  summary(rule: string): string | undefined;
}

/** The most reasons for the reading ranked first that the section gives in its text; the rest are folded. */
const SHOWN_REASONS = 2;

/**
 * Says why a reading is not offered, and which rules put it there, in the words the rest of the explanation
 * uses for a change of hearing.
 */
export function unofferedSection(
  input: ExplanationInput,
  unoffered: Unoffered,
  context: UnofferedContext,
): ExplanationSection {
  const merge = unoffered.merge;
  const reasons =
    merge && unoffered.offer
      ? reasonSentences(
          input,
          { rules: merge.rules, to: merge.after, from: unoffered.offer.reading },
          context,
          {
            source: (rule) => ({ kind: "merge", rule }),
          },
        )
      : reasonSentences(input, unoffered, context);
  const sentences = [standingSentence(input, unoffered, context), ...reasons];
  return { title: "Why this reading is not offered", sentences };
}

/** Says where the reading stood, or where the search let it go. */
function standingSentence(
  input: ExplanationInput,
  unoffered: Unoffered,
  context: UnofferedContext,
): Sentence {
  const said = (text: string): Sentence => ({ text, sources: [], notes: [] });
  const ruled = unoffered.never_held?.ruled_out;
  const stated = ruled && input.principle?.(ruled.rule, ruled.kind);
  const principle = ruled && stated ? { why: { ...stated, rule: ruled.rule } } : {};
  const { name, margin, count } = context;
  const first = unoffered.first ? readingName(unoffered.first) : "the reading ranked first";
  const standing = `${ordinal(unoffered.rank ?? 0)} among the readings held, ${gapWords(unoffered.gap ?? 0)} below ${first}`;
  if (unoffered.status === "never_held")
    return { ...said(neverHeldWords(unoffered, context, standing)), ...principle };
  if (unoffered.status === "dropped") {
    const dropped = unoffered.dropped!;
    const merge = unoffered.merge;
    const cause = CAUSE_WORDS[dropped.cause] ?? dropped.cause;
    if (merge)
      return said(
        `The listener held ${name} for this moment until ${context.place(dropped.time, dropped.measure)}, where ${newChordWords(merge)}. Just before, it stood ${standing}. There it fell ${gapWords(dropped.score_gap)} below the best interpretation and was dropped: ${cause}. ${mergeWords(merge, name)}`,
      );
    return said(
      `The listener held ${name} for this moment until ${context.place(dropped.time, dropped.measure)}, where it fell ${gapWords(dropped.score_gap)} below the best interpretation and was dropped: ${CAUSE_WORDS[dropped.cause] ?? dropped.cause}. Just before, it stood ${standing}.`,
    );
  }
  const why =
    unoffered.left_out_by === "evidence"
      ? "The notes heard do not support its chord: its root, third or seventh does not sound, the bass it names does not sound lowest, or another chord fits the notes better."
      : unoffered.left_out_by === "named"
        ? `The notes support its chord, but it lies more than ${margin} below the first, and such a chord is offered once, named in a key already offered or in a key that the recent notes favour as much as any.`
        : unoffered.left_out_by === "margin"
          ? `The notes here state no chord, and then only readings within ${margin} of the first are offered.`
          : unoffered.left_out_by === "count"
            ? `It lies within ${margin} of the first, but the ${count} places of the list are taken by readings ranked above it.`
            : unoffered.unheard === "root"
              ? `It lies within ${margin} of the first, but it names a seventh chord whose root has not sounded yet, and such a reading is left out.`
              : `It lies within ${margin} of the first, but it names a seventh chord whose seventh has not sounded yet, and such a reading is left out.`;
  return said(`Heard as ${name}, the chord stands ${standing}. ${why}`);
}

/** Says what the search did with a reading that no interpretation holds when the readings are offered. */
function neverHeldWords(unoffered: Unoffered, context: UnofferedContext, standing: string): string {
  const never = unoffered.never_held;
  const { name } = context;
  const none = `No interpretation the listener holds when the readings are offered hears the chord as ${name}.`;
  if (!never) return none;
  const chord = chordKeysWords(never.chord_keys);
  const ruled = never.ruled_out ? ruledOutWords(never.ruled_out) : "";
  if (never.ruled_out?.by_all) return `${none}${ruled}${chord}`;
  if (never.last_held) {
    const held = `The listener held ${name} for this moment until ${context.place(never.last_held.time, never.last_held.measure)}, where it stood ${standing}.`;
    const dropped = unoffered.dropped;
    const cause = dropped && (CAUSE_WORDS[dropped.cause] ?? dropped.cause);
    const heardAs = never.then_heard_as && readingName(never.then_heard_as);
    const merge = unoffered.merge;
    if (merge) {
      const where = context.place(merge.time, merge.measure);
      const went = dropped
        ? `; there it fell ${gapWords(dropped.score_gap)} below the best interpretation and was dropped: ${cause}`
        : "";
      return `${held} At ${where}, ${newChordWords(merge)}${went}. ${mergeWords(merge, name)}`;
    }
    const then =
      dropped && heardAs
        ? ` Then the interpretations that held it heard the chord as ${heardAs} instead, fell ${gapWords(dropped.score_gap)} below the best interpretation and were dropped: ${cause}.`
        : dropped
          ? ` Then it fell ${gapWords(dropped.score_gap)} below the best interpretation and was dropped: ${cause}.`
          : heardAs
            ? ` After that, the interpretations that held it hear the chord as ${heardAs} instead.`
            : never.beside_beam
              ? " After that, no interpretation holds it. It was held only beside the beam, at another level of detail, where the search does not record why it drops an interpretation."
              : " After that, no interpretation holds it.";
    return `${held}${then}`;
  }
  if (never.proposed) {
    const proposed = never.proposed;
    const dropped = `The search proposed it at ${context.place(proposed.time, proposed.measure)}, but it ranked ${ordinal(proposed.rank)} among the interpretations competing there, ${gapWords(proposed.gap)} below the best, and was dropped at once: ${CAUSE_WORDS[proposed.cause] ?? proposed.cause}.`;
    const forced = never.forced;
    const kept = forced
      ? ` A search that keeps the best interpretation hearing it finds it ${ordinal(forced.rank ?? 0)} among the readings held when the readings are offered, ${gapWords(forced.gap ?? 0)} below ${forced.first ? readingName(forced.first) : "the reading ranked first"}, for these reasons.`
      : "";
    return `${none}${ruled} ${dropped}${kept}`;
  }
  if (never.cut_at_proposal)
    return `${none}${ruled} The search proposed it, but more new readings were proposed at once than it considers, and only those that fit the notes best were kept.${chord}`;
  const unopened = ruled
    ? " The search did not open it after any other interpretation either."
    : " The search never proposed it here.";
  return `${none}${ruled}${unopened}${chord}`;
}

/** Says why a reading may not open after the interpretation ranked first just before the moment, or after any. */
function ruledOutWords(ruled: RuledOut): string {
  const [key, held] = [keyWords(ruled.key), keyWords(ruled.held)];
  if (ruled.kind === "unentered")
    return ` The interpretation ranked first just before it holds ${held}, but has heard no chord of that key's scale there yet, so it may not leave ${held} for ${key} at this chord.`;
  if (ruled.by_all)
    return ` No interpretation held just before it may hear the chord in ${key}: the chord's notes do not all lie in that key's scale, and it is a chord of none of the keys they hold, so the music cannot enter ${key} at this chord.`;
  return ` The interpretation ranked first just before it holds ${held}, and may not hear the chord in ${key}: the chord's notes do not all lie in that key's scale, and it is not a chord of ${held}, so the music cannot enter ${key} from there at this chord.`;
}

function chordKeysWords(keys: string[]): string {
  if (keys.length === 0) return "";
  return ` The interpretations held hear the same chord in ${listWords(keys.map((key) => keyWords(key)))}.`;
}

const CAUSE_WORDS: Record<string, string> = {
  beam_margin: "the search keeps only interpretations within reach of the best",
  beam_width: "the search keeps only so many interpretations, and enough others scored better",
  chord_hypothesis_width:
    "the search keeps only so many ways of hearing the chords, and enough others scored better",
};

/**
 * Gives the rules that put the reading below the first, strongest first, then those on its side once,
 * each as a clause in the words of a change of hearing where the rule's findings allow, else by its summary.
 */
function reasonSentences(
  input: ExplanationInput,
  compared: Pick<Unoffered, "rules" | "offer" | "first"> | Contest,
  context: UnofferedContext,
  told: Told = { source: (rule) => ({ kind: "unoffered", rule }) },
): Sentence[] {
  const contest = "to" in compared ? compared : contestOf(compared);
  if (!contest) return [];
  const reasons: Reason[] = contest.rules.map((share, index) => {
    const source = told.source(index);
    const [found] = reasonClause(input, contest, index, source, share.amount > 0);
    const side = share.amount > 0 ? readingName(contest.to) : readingName(contest.from);
    const clause = found?.clause ?? summaryClause(share.rule, side, context);
    return { clause, rule: share.rule, about: found?.about ?? "", source, amount: share.amount };
  });
  const toward = reasons.filter((r) => r.amount > 0);
  const against = reasons.filter((r) => r.amount < 0);
  const sentence = (reason: Reason, more: boolean): Sentence => {
    const item: Sentence = {
      text: `${capitalized(reason.clause)} (by ${gapWords(Math.abs(reason.amount))}).`,
      sources: [reason.source],
      notes: [],
      ...(more ? { more } : {}),
    };
    const stated = reason.about
      ? (input.principle?.(reason.rule, reason.about) ??
        input.principle?.(reason.rule, reason.about.split(".")[0]!))
      : undefined;
    return stated ? { ...item, why: { ...stated, rule: reason.rule } } : item;
  };
  const shown = toward.slice(0, SHOWN_REASONS).map((reason) => sentence(reason, false));
  const sides = against.slice(0, SHOWN_REASONS);
  const concession: Sentence[] =
    sides.length > 0
      ? [
          {
            text: `On its side, ${listWords(sides.map((r) => `${r.clause} (by ${gapWords(-r.amount)})`))}.`,
            sources: sides.map((r) => r.source),
            notes: [],
          },
        ]
      : [];
  const further = [...toward.slice(SHOWN_REASONS), ...against.slice(SHOWN_REASONS)];
  return [...shown, ...concession, ...further.map((reason) => sentence(reason, true))];
}

/** The readings a rule's share is told between: the reading ranked first (`to`) and this one (`from`). */
interface Contest {
  rules: RevisionRule[];
  to: Reading;
  from: Reading;
}

/** How a list of reasons is told: the source of each rule's share. */
interface Told {
  source: (rule: number) => Source;
}

function contestOf(unoffered: Pick<Unoffered, "rules" | "offer" | "first">): Contest | undefined {
  const { offer, first, rules } = unoffered;
  return offer && first ? { rules, to: first, from: offer.reading } : undefined;
}

/** A rule's part as a clause from its summary's first sentence, for rules whose findings are not worded. */
function summaryClause(rule: string, side: string, context: UnofferedContext): string {
  const summary = context
    .summary(rule)
    ?.split(/(?<=\.)\s/)[0]
    ?.replace(/\.$/, "");
  const what = summary ? `the rule “${summary}”` : `the rule ${rule}`;
  return `${what} favours ${side}`;
}

function gapWords(gap: number): string {
  return gap.toFixed(2);
}

function ordinal(rank: number): string {
  const words = [
    "",
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
  ];
  const teen = rank % 100 >= 11 && rank % 100 <= 13;
  const suffix = teen ? "th" : (["th", "st", "nd", "rd"][rank % 10] ?? "th");
  return words[rank] ?? `${rank}${suffix}`;
}

/**
 * Says how a reading that no interpretation held now hears is still offered: a new chord began since the
 * moment after another interpretation, and the one that heard the reading, merged away there, is counted
 * at the score of the interpretation it was merged into less how much less well it led into the new chord.
 */
export function mergedOfferSection(
  input: ExplanationInput,
  merge: Merge,
  offer: JointOffer,
  context: UnofferedContext,
): ExplanationSection {
  const { name } = context;
  const where = context.place(merge.time, merge.measure);
  const text =
    `No interpretation held now hears this moment as ${name}. At ${where}, ${newChordWords(merge)}. ${mergeWords(merge, name)} ` +
    `The search counts the music heard since alike after either, so the interpretation that heard ${name} is counted at the score of the one the new chord followed, less ${gapWords(merge.gap)}: ` +
    `${gapWords(offer.score_gap)} below the reading ranked first. It is offered at the end of the list, after the readings held.`;
  const reasons = reasonSentences(
    input,
    { rules: merge.rules, to: merge.after, from: offer.reading },
    context,
    { source: (rule) => ({ kind: "merge", rule }) },
  );
  return {
    title: "How this reading is still offered",
    sentences: [{ text, sources: [], notes: [] }, ...reasons],
  };
}
