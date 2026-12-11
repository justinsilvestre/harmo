import type {
  AnalysisDocument,
  Reading,
  Revision,
  RuleFinding,
  Segment,
} from "../analysisDocument";
import { capitalized, listWords } from "./grammar";
import { keyWords } from "./keyWords";
import { notesOutsideKey } from "./keyMembership";
import { measuresWords } from "./measuresWords";
import { cadenceInKeyWords } from "./readingWords";
import { figureWords, noteWords, pitchName, readingName, shareWords } from "./explanationNotes";
import type { Question } from "./explanationQuestions";
import { hasSeventh } from "./explanationQuestions";
import {
  type ExplanationInput,
  type ExplanationSection,
  type Sentence,
  type Source,
  has,
} from "./explanationTypes";

/** What the whole-piece view adds: the document and the span of the reading ranked first at the end. */
export interface Hindsight {
  document: AnalysisDocument;
  segment: Segment;
  place(time: number, measure: string): string;
}

/**
 * Writes what later music did: why the hearing changed, from the rules that part the new hearing from the
 * old, and which questions later music settles, from the cadences that confirm a key. A question no finding
 * settles is said to stay open.
 */
export function hindsightSections(
  input: ExplanationInput,
  questions: Question[],
  hindsight: Hindsight,
): ExplanationSection[] {
  const revisions = hindsight.segment.revisions ?? [];
  const changed = revisions.flatMap((revision, index) =>
    revisionSentences(input, hindsight, revision, index, index > 0),
  );
  const settled = questions.flatMap((question) => answerSentences(input, question, hindsight));
  return [
    changed.length > 0 ? { title: "Why the hearing changed", sentences: changed } : null,
    settled.length > 0 ? { title: "What later music settles", sentences: settled } : null,
  ].filter((section): section is ExplanationSection => section !== null);
}

/** What a rule found that bears on a change of hearing, as a clause, with the principle it rests on. */
export interface Reason {
  clause: string;
  rule: string;
  about: string;
  source: Source;
  amount: number;
}

/**
 * Tells how one change of hearing came about, in musical order: what happened in the music, which way
 * that tipped the hearing and why, the reasons for the other side once, then what is heard from there.
 * `then` marks a change that follows another in the same story.
 */
function revisionSentences(
  input: ExplanationInput,
  { place }: Hindsight,
  revision: Revision,
  index: number,
  then: boolean,
): Sentence[] {
  const at = place(revision.time, revision.measure);
  const whole: Source[] = [{ kind: "revision", revision: index, rule: -1 }];
  const isKey = revision.about.includes("key");
  const reasons = revision.rules.flatMap((share, rule) =>
    reasonClause(
      input,
      revision,
      rule,
      { kind: "revision", revision: index, rule },
      share.amount > 0,
    ).map((found) => ({
      ...found,
      amount: share.amount,
    })),
  );
  const toward = reasons.filter((r) => r.amount > 0).sort((a, b) => b.amount - a.amount);
  const against = reasons.filter((r) => r.amount < 0).sort((a, b) => a.amount - b.amount);
  const story: Sentence[] = [];
  const said = (text: string, from: Reason[], more = false): Sentence => ({
    text,
    sources: from.length > 0 ? from.map((r) => r.source) : whole,
    notes: [],
    ...(more ? { more } : {}),
  });
  const withWhy = (item: Sentence, reason: Reason): Sentence => {
    const stated =
      input.principle?.(reason.rule, reason.about) ??
      input.principle?.(reason.rule, reason.about.split(".")[0]!);
    return stated ? { ...item, why: { ...stated, rule: reason.rule } } : item;
  };
  const opening = (where: string) => (then ? `Then, ${where}` : capitalized(where));
  const event = eventWords(input, revision, at, toward);
  if (event) story.push(said(`${opening(event.at)}, ${event.rest}`, event.from));
  const shown = toward.filter((r) => !event?.from.includes(r)).slice(0, event ? 1 : 2);
  shown.forEach((reason, order) => {
    const text =
      !event && order === 0
        ? `${opening(`by ${at}`)}, ${reason.clause}.`
        : `${capitalized(reason.clause)}.`;
    const made = said(text, [reason]);
    story.push(order === 0 ? withWhy(made, reason) : made);
  });
  const keyOnly = isKey && !revision.about.includes("chord");
  const [was, heard] = [revision.from, revision.to].map((reading) =>
    keyOnly ? keyWords(reading.key) : readingName(reading),
  ) as [string, string];
  const concessions = against.slice(0, 2);
  const though =
    concessions.length > 0 ? `, even though ${listWords(concessions.map((r) => r.clause))}` : "";
  const where = story.length === 0 ? `${opening(`at ${at}`)}, ` : "";
  const outcome = isKey
    ? `${where ? `${where}the hearing` : "The hearing"} turns from ${was} to ${heard}${where ? "" : " there"}${though}.`
    : `${where || "From there "}the chord is heard as ${heard} rather than ${was}${though}.`;
  story.push(said(outcome, concessions));
  const further = [
    ...toward.filter((r) => !shown.includes(r) && !event?.from.includes(r)),
    ...against.slice(2),
  ];
  for (const reason of further)
    story.push(withWhy(said(`${capitalized(reason.clause)}.`, [reason], true), reason));
  if (revision.kept_from)
    story.push(
      said(
        `The hearing goes back and forth between ${was} and ${heard} until ${place(revision.kept_from.time, revision.kept_from.measure)}, and from there stays with ${heard}.`,
        [],
      ),
    );
  return story;
}

/**
 * Says what happened in the music where the hearing changed: the chord ending, a bar that repeats an
 * earlier one and the notes that come back with it, or a chord that comes back. Gives the place, as
 * "in m. 17" or "at m. 16, beat 1", apart from the rest of the sentence, and the reasons it already tells.
 */
function eventWords(
  input: ExplanationInput,
  revision: Revision,
  at: string,
  toward: Reason[],
): { at: string; rest: string; from: Reason[] } | null {
  const seventh = toward.find((r) => r.rule === "chord.seventh_evidence");
  if (seventh)
    return { at: `at ${at}`, rest: `the chord ends: ${seventh.clause}.`, from: [seventh] };
  if (revision.repeats) {
    const notes = foreignNotes(revision).map(noteWords);
    const verb = notes.length > 1 ? "come" : "comes";
    const back = notes.length > 0 ? `, and the ${listWords(notes)} ${verb} back` : "";
    return {
      at: `in m. ${revision.measure}`,
      rest: `the music repeats m. ${revision.repeats}${back}.`,
      from: [],
    };
  }
  const returns =
    revision.heard_there.root === revision.to.root &&
    revision.time > (input.offers[input.inspected]?.span?.[1] ?? 0);
  if (returns && revision.to.root)
    return {
      at: `at ${at}`,
      rest: `the ${noteWords(revision.to.root)} chord comes back.`,
      from: [],
    };
  return null;
}

/** The notes the new hearing's key has and the old one's lacks, as the key rule found them since the two parted. */
function foreignNotes(revision: Revision): string[] {
  const share = revision.rules.find((r) => r.rule === "key.segment_profile");
  if (!share) return [];
  const outsideOf = (key: string) => (f: RuleFinding) =>
    notesOutsideKey((f.values?.outside_key as string[] | undefined) ?? [], key);
  const alsoOutside = new Set(share.to.flatMap(outsideOf(revision.to.key)));
  const outside = share.from.flatMap(outsideOf(revision.from.key));
  return [...new Set(outside.filter((note) => !alsoOutside.has(note)))];
}

/** The measures of some findings, once each, in order: "mm. 15 and 17". */
function measuresOf(input: ExplanationInput, findings: RuleFinding[]): string {
  return measuresWords(findings.flatMap((f) => input.measureOf(f.slice ?? -1) ?? []));
}

/**
 * Writes one rule's part in a change of hearing as a clause, from what it found in the new hearing and the
 * old. `favoursNew` says which way the rule's share points. A reading not offered is told the same way, as
 * the old hearing against the reading ranked first.
 */
export function reasonClause(
  input: ExplanationInput,
  revision: Pick<Revision, "rules" | "to" | "from">,
  index: number,
  source: Source,
  favoursNew: boolean,
): Omit<Reason, "amount">[] {
  const share = revision.rules[index]!;
  const [winner, loser]: [Reading, Reading] = favoursNew
    ? [revision.to, revision.from]
    : [revision.from, revision.to];
  const [won, lost] = favoursNew ? [share.to, share.from] : [share.from, share.to];
  const rule = share.rule;
  const reason = (clause: string, about: string) => [{ clause, rule, about, source }];
  if (rule.startsWith("key.") && winner.key === loser.key) return [];
  if (rule === "function.diatonic_preference") {
    const altered = lost.filter((f) => !has(f, "diatonic"));
    if (altered.length === 0) return [];
    const borrowed = altered.filter((f) => !has(f, "notes_in_key"));
    const named = borrowed.length > 0 ? borrowed : altered;
    const heard =
      borrowed.length > 0 ? "be borrowed" : "be heard as pointing toward another degree";
    const where = measuresOf(input, named);
    const roots = [...new Set(named.map((f) => f.values?.chord as string | undefined))];
    const chord = roots.length === 1 && roots[0] ? `${noteWords(roots[0])} chord` : "chord";
    return reason(
      named.length > 1
        ? `in ${keyWords(loser.key)} the ${chord}s of ${where} would each ${heard}`
        : `in ${keyWords(loser.key)} the ${chord} in ${where} would ${heard}`,
      borrowed.length > 0 ? "category.altered" : "category.applied",
    );
  }
  if (rule === "key.segment_profile") {
    const outsideOf = (f: RuleFinding) =>
      notesOutsideKey((f.values?.outside_key as string[] | undefined) ?? [], loser.key);
    const alsoOutside = new Set(
      won.flatMap((f) =>
        notesOutsideKey((f.values?.outside_key as string[] | undefined) ?? [], winner.key),
      ),
    );
    const outside = lost.filter((f) => outsideOf(f).some((note) => !alsoOutside.has(note)));
    if (outside.length === 0) {
      if (won.length === 0) return [];
      return reason(
        `the notes of ${measuresOf(input, won)} fit ${keyWords(winner.key)} better than ${keyWords(loser.key)}`,
        "measure_set",
      );
    }
    const notes = [
      ...new Set(outside.flatMap((f) => outsideOf(f).filter((note) => !alsoOutside.has(note)))),
    ].map(noteWords);
    const plural = notes.length > 1;
    return reason(
      `the ${listWords(notes)} of ${measuresOf(input, outside)} ${plural ? "lie" : "lies"} outside ${keyWords(loser.key)} but ${plural ? "belong" : "belongs"} to ${keyWords(winner.key)}`,
      "measure_set",
    );
  }
  if (rule === "key.modulation") {
    const change = lost.find((f) => f.kind === "change_of_key");
    if (!change) return [];
    return reason(
      `hearing ${keyWords(String(change.values?.to))} means a change of key`,
      "change_of_key",
    );
  }
  if (rule === "key.signature") {
    if (!won.some((f) => has(f, "names_key"))) return [];
    return reason(`the key signature names ${keyWords(winner.key)}`, "signature");
  }
  if (rule === "key.area_evidence") {
    if (won.some((f) => f.kind === "evidence_heard" && has(f, "new_cadence")))
      return reason(`a cadence confirms ${keyWords(winner.key)}`, "evidence_heard");
    const unconfirmed = (f: RuleFinding) =>
      (f.kind === "area_entered" || f.kind === "area_left") && has(f, "no_cadence");
    if (!lost.some(unconfirmed)) return [];
    return reason(`no cadence has confirmed ${keyWords(loser.key)} yet`, "area_entered");
  }
  if (rule === "key.context_profile") {
    const latest = won.at(-1);
    if (latest?.values?.best_key !== winner.key) return [];
    return reason(
      `the music heard so far, the latest counting most, fits ${keyWords(winner.key)} best`,
      "music_so_far",
    );
  }
  if (rule === "chord.seventh_evidence") {
    const seventh = lost.find((f) => f.kind === "seventh" && has(f, "short"));
    if (!seventh || hasSeventh(winner)) return [];
    const notes = seventh.found_notes ?? [];
    const pitch = noteWords(pitchName(notes[0]?.name ?? ""));
    const root = noteWords(loser.root ?? "");
    const portion = shareWords(
      Number(seventh.values?.heard ?? 0),
      Number(seventh.values?.duration ?? 1),
    );
    const struck = has(seventh, "never_struck_with_root")
      ? ` and was never struck together with the ${root}`
      : "";
    return reason(
      `its ${pitch} has sounded for ${portion} of it${struck}, so the ${pitch} is heard as a note outside the chord`,
      "seventh.short",
    );
  }
  return [];
}

const QUESTION_WORDS: Record<string, (input: ExplanationInput, question: Question) => string> = {
  chord: () => "which chord this is",
  change: () => "where the chord changes",
  bass: () => "which note is the bass",
  seventh: (input, question) => {
    const offer = question.pair.find((o) => hasSeventh(input.offers[o]!.reading));
    const note = input.offers[offer ?? 0]?.findings?.find(
      (f) => f.rule === "chord.seventh_evidence",
    )?.found_notes?.[0];
    return note
      ? `whether the ${noteWords(pitchName(note.name))} is a seventh`
      : "whether the chord has a seventh";
  },
};

/** Says whether later music settles a question, and by what: only a finding that settles it counts. */
function answerSentences(
  input: ExplanationInput,
  question: Question,
  hindsight: Hindsight,
): Sentence[] {
  const { document, segment, place } = hindsight;
  if (question.kind === "key") {
    const key = segment.reading.key;
    const changes = document.key_changes?.top ?? [];
    const index = changes.findLastIndex((change) => change.time <= segment.start + 1e-6);
    const change = changes[index];
    const sentences: Sentence[] = [];
    const keys = question.answers.map((answer) => answer.value);
    if (change?.pivot && change.to === key && keys.includes(change.from)) {
      const span = input.offers[input.inspected]?.span;
      const both = `${figureWords(change.pivot.from_figure)} in ${keyWords(change.from)} and ${figureWords(change.pivot.to_figure)} in ${keyWords(change.to)}`;
      const isThis =
        span !== undefined &&
        change.pivot.time >= span[0] - 1e-6 &&
        change.pivot.time < span[1] - 1e-6;
      const root = /^[A-G][#b]*/.exec(change.pivot.chord)?.[0] ?? change.pivot.chord;
      const chord = `${noteWords(root)} chord`;
      sentences.push({
        text: isThis
          ? `Looking back, this chord is the pivot of the change of key: it is ${both}.`
          : `Looking back, the change of key turns on the ${chord} at ${place(change.pivot.time, change.pivot.measure)}, which is ${both}.`,
        sources: [{ kind: "keyChange", index }],
        notes: [],
      });
    }
    const cadences = document.cadences.top;
    const confirming = cadences.findIndex(
      (cadence) =>
        cadence.key === key &&
        cadence.time > segment.start &&
        ["PAC", "IAC"].includes(cadence.kind),
    );
    const cadence = cadences[confirming];
    if (cadence)
      sentences.push({
        text:
          cadence.status === "Determined"
            ? `${capitalized(cadenceInKeyWords(cadence))} at ${place(cadence.time, cadence.measure)} confirms ${keyWords(key)}, which settles the key.`
            : `${capitalized(cadenceInKeyWords(cadence))} at ${place(cadence.time, cadence.measure)} confirms ${keyWords(key)} in the reading ranked first, but other readings hear that arrival otherwise, so the key stays open to interpretation.`,
        sources: [{ kind: "cadence", index: confirming }],
        notes: [],
      });
    else
      sentences.push({
        text: `No later cadence confirms the key, so the music leaves this question open.`,
        sources: [{ kind: "rank", offer: input.inspected }],
        notes: [],
      });
    return sentences;
  }
  const words = QUESTION_WORDS[question.kind]?.(input, question);
  if (!words) return [];
  const revised = (segment.revisions ?? []).some((r) => r.about.includes("chord"));
  return [
    {
      text: revised
        ? `Nothing later settles ${words}; the hearing that follows favours ${readingName(segment.reading)}, for the reasons above.`
        : `Nothing later in the music settles ${words}: the question stays open.`,
      sources: [{ kind: "rank", offer: input.inspected }],
      notes: [],
    },
  ];
}
