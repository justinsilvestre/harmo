import type { AnalysisDocument, CadencePlace, Revision, Segment } from "../analysisDocument";
import { capitalized } from "./grammar";
import { keyWords } from "./keyWords";
import { cadenceInKeyWords } from "./readingWords";
import { figureWords, noteWords, readingName } from "./explanationNotes";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput, ExplanationSection, Sentence, Source } from "./explanationTypes";

/** What the whole-piece view adds: the document and the span of the reading ranked first at the end. */
export interface Hindsight {
  document: AnalysisDocument;
  segment: Segment;
  place(time: number, measure: string): string;
}

/**
 * Writes what later music did: how the hearing changed, and which questions later music settles, from the
 * cadences that confirm a key. A question nothing settles is said to stay open.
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

/**
 * Tells how one change of hearing came about, in musical order: what happened in the music, then what is
 * heard from there.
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
  const story: Sentence[] = [];
  const said = (text: string): Sentence => ({ text, sources: whole, notes: [] });
  const opening = (where: string) => (then ? `Then, ${where}` : capitalized(where));
  const event = eventWords(input, revision, at);
  if (event) story.push(said(`${opening(event.at)}, ${event.rest}`));
  const keyOnly = isKey && !revision.about.includes("chord");
  const [was, heard] = [revision.from, revision.to].map((reading) =>
    keyOnly ? keyWords(reading.key) : readingName(reading),
  ) as [string, string];
  const where = story.length === 0 ? `${opening(`at ${at}`)}, ` : "";
  const outcome = isKey
    ? `${where ? `${where}the hearing` : "The hearing"} turns from ${was} to ${heard}${where ? "" : " there"}.`
    : `${where || "From there "}the chord is heard as ${heard} rather than ${was}.`;
  story.push(said(outcome));
  if (revision.kept_from)
    story.push(
      said(
        `The hearing goes back and forth between ${was} and ${heard} until ${place(revision.kept_from.time, revision.kept_from.measure)}, and from there stays with ${heard}.`,
      ),
    );
  return story;
}

/**
 * Says what happened in the music where the hearing changed: a bar that repeats an earlier one, or a chord
 * that comes back. Gives the place, as "in m. 17" or "at m. 16, beat 1", apart from the rest of the sentence.
 */
function eventWords(
  input: ExplanationInput,
  revision: Revision,
  at: string,
): { at: string; rest: string } | null {
  if (revision.repeats)
    return { at: `in m. ${revision.measure}`, rest: `the music repeats m. ${revision.repeats}.` };
  const returns =
    revision.heard_there.root === revision.to.root &&
    revision.time > (input.offers[input.inspected]?.span?.[1] ?? 0);
  if (returns && revision.to.root)
    return { at: `at ${at}`, rest: `the ${noteWords(revision.to.root)} chord comes back.` };
  return null;
}

const QUESTION_WORDS: Record<string, string> = {
  chord: "which chord this is",
  change: "where the chord changes",
  bass: "which note is the bass",
  seventh: "whether the chord has a seventh",
};

/**
 * Tells which key in question a later cadence confirms. The next authentic cadence that the reading ranked first at the
 * end or a reading offered hears closes the chord's passage, so where it is in another key in question it leaves the key
 * open; otherwise the next one in the key of the reading ranked first decides. Where only readings offered hear that one,
 * it leaves the key open too.
 */
function nextCadenceSentence(keys: string[], { document, segment, place }: Hindsight): Sentence {
  const key = segment.reading.key;
  const isNext = (cadence: CadencePlace) =>
    cadence.time > segment.start && ["PAC", "IAC"].includes(cadence.kind);
  const index = document.cadences.top.findIndex((c) => c.key === key && isNext(c));
  const own = document.cadences.top[index];
  // Where readings hear one arrival in different keys, that of the reading ranked first comes before the others in question.
  const rank = (k: string) => (k === key ? 0 : keys.includes(k) ? 1 : 2);
  const next = [...document.cadences.top, ...(document.cadences.offered ?? [])]
    .filter(isNext)
    .sort((a, b) => a.time - b.time || rank(a.key) - rank(b.key))[0];
  const other = next && next.key !== key && keys.includes(next.key) ? next : undefined;
  const said = (text: string, sources: Source[]): Sentence => ({ text, sources, notes: [] });
  const confirms = (cadence: CadencePlace) =>
    `${capitalized(cadenceInKeyWords(cadence))} at ${place(cadence.time, cadence.measure)} confirms ${keyWords(cadence.key)}`;
  if (other)
    return said(
      `${confirms(other)} in a reading offered there, but the reading ranked first hears this chord in ${keyWords(key)}, so the key stays open to interpretation.`,
      [],
    );
  const heardByOthers = next && next.key === key && next.time < (own?.time ?? Infinity) - 1e-6;
  if (heardByOthers)
    return said(
      `${confirms(next)} in a reading offered there, but the reading ranked first does not hear that cadence, so the key stays open to interpretation.`,
      [],
    );
  if (!own)
    return said(`No later cadence confirms the key, so the music leaves this question open.`, []);
  const outcome =
    own.status === "Determined"
      ? ", which settles the key."
      : " in the reading ranked first, but other readings hear that arrival otherwise, so the key stays open to interpretation.";
  return said(`${confirms(own)}${outcome}`, [{ kind: "cadence", index }]);
}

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
    sentences.push(nextCadenceSentence(keys, hindsight));
    return sentences;
  }
  const words = QUESTION_WORDS[question.kind];
  if (!words) return [];
  const revised = (segment.revisions ?? []).some((r) => r.about.includes("chord"));
  return [
    {
      text: revised
        ? `Nothing later settles ${words}; the hearing that follows favours ${readingName(segment.reading)}.`
        : `Nothing later in the music settles ${words}: the question stays open.`,
      sources: [],
      notes: [],
    },
  ];
}
