import type {
  FoundNote,
  JointOffer,
  Reading,
  RevisionRule,
  RuleFinding,
} from "../analysisDocument";
import { chordPhrase } from "./chordSymbol";
import { capitalized, listWords } from "./grammar";
import { reasonClause } from "./explanationHindsight";
import { distinctNotes, noteWords, onsetsWords, pitchName } from "./explanationNotes";
import { atWords } from "./explanationPlaces";
import type { ExplanationInput, ExplanationSection, Sentence, Source } from "./explanationTypes";
import { keyWords } from "./keyWords";
import { measuresWords } from "./measuresWords";
import { readingInWords } from "./readingDescription";
import { isSameReading } from "./readingWords";

/**
 * Another reading of the same place, and each rule's share of the gap between it and the reading explained,
 * positive where the rule favours the reading explained; `to` holds what each found in the reading explained
 * and `from` what it found in the other.
 */
export interface Rival {
  offer: JointOffer;
  rules: RevisionRule[];
  /** The reading that the shares compare it with, when it is not the reading explained. */
  first?: Reading;
}

/** The most reasons against the other reading given. */
const REASONS = 2;

/**
 * Writes the other way a textbook would say the passage could be heard, and the musical reasons against it:
 * the strongest two for the reading explained and the strongest one for the other, each in musical words,
 * from what the rules found. Rules whose findings cannot be put in musical words are left out.
 */
export function anotherHearingSection(input: ExplanationInput): ExplanationSection | null {
  const own = input.offers[input.inspected];
  const rival = input.rival ?? rivalFromOffers(input);
  if (!own || !rival) return null;
  const sentences: Sentence[] = [openingSentence(input, own, rival.offer)];
  const comparable = !rival.first || isSameReading(rival.first, own.reading);
  const reasons = comparable ? reasonsOf(input, own, rival) : [];
  const toward = reasons.filter((r) => r.amount > 0).slice(0, REASONS);
  const against = reasons.filter((r) => r.amount < 0).slice(0, 1);
  toward.forEach((reason, order) => {
    const stated =
      input.principle?.(reason.rule, reason.about) ??
      input.principle?.(reason.rule, reason.about.split(".")[0]!);
    sentences.push({
      text: order === 0 ? `Against it, ${reason.clause}.` : `${capitalized(reason.clause)}.`,
      sources: [reason.source],
      notes: reason.notes,
      ...(stated ? { why: { ...stated, rule: reason.rule } } : {}),
    });
  });
  if (against.length > 0)
    sentences.push({
      text: `In its favour, ${against[0]!.clause}.`,
      sources: against.map((r) => r.source),
      notes: against[0]!.notes,
    });
  return { title: "Another hearing", sentences };
}

/** Says how the other reading hears the passage: its chord, how long it lasts, and which notes it leaves outside. */
function openingSentence(input: ExplanationInput, own: JointOffer, rival: JointOffer): Sentence {
  const [start, end] = rival.span ?? own.span ?? [0, 0];
  const ownSpan = own.span ?? [start, end];
  const lasting =
    rival.span && (Math.abs(start - ownSpan[0]) > 1e-6 || Math.abs(end - ownSpan[1]) > 1e-6)
      ? ` lasting from ${onsetsWords(input, [start], true)} until ${onsetsWords(input, [end], true)}`
      : "";
  const outside = nonchordOf(rival).filter(
    (note) => note.onset >= ownSpan[0] - 1e-6 && note.onset < ownSpan[1] - 1e-6,
  );
  const pitches = [...new Set(outside.map((note) => noteWords(pitchName(note.name))))];
  const onsets = [...new Set(outside.map((note) => note.onset))];
  const places = onsets.length === 1 ? ` ${atWords(input, onsets)}` : "";
  const verb = pitches.length > 1 ? "as nonchord tones" : "as a nonchord tone";
  const leftOut = pitches.length > 0 ? `, with the ${listWords(pitches)}${places} ${verb}` : "";
  const text = `The passage could also be heard as ${readingInWords(rival.reading)}: ${chordPhrase(rival.reading).replace(/ in root position$/, "")}${lasting}${leftOut}.`;
  return { text, sources: [{ kind: "rival", rule: -1 }], notes: outside };
}

/** A rule's share of the gap, in musical words. */
interface GuideReason {
  clause: string;
  rule: string;
  about: string;
  amount: number;
  source: Source;
  notes: FoundNote[];
}

/** Puts each rule's share in musical words where its findings allow, strongest first. */
function reasonsOf(input: ExplanationInput, offer: JointOffer, rival: Rival): GuideReason[] {
  const own = offer.reading;
  const span: [number, number] = [offer.span?.[0] ?? -Infinity, offer.span?.[1] ?? Infinity];
  const revision = { rules: rival.rules, to: own, from: rival.offer.reading };
  const reasons = rival.rules.flatMap((share, index): GuideReason[] => {
    const source: Source = { kind: "rival", rule: index };
    const favoursOwn = share.amount > 0;
    const guided = guideClause(input, share, [own, rival.offer.reading], favoursOwn, span);
    if (guided) return [{ ...guided, rule: share.rule, amount: share.amount, source }];
    return reasonClause(input, revision, index, source, favoursOwn).map((reason) => ({
      clause: reason.clause.startsWith("its ")
        ? `heard as ${readingInWords(favoursOwn ? rival.offer.reading : own)}, ${reason.clause}`
        : reason.clause,
      rule: reason.rule,
      about: reason.about,
      amount: share.amount,
      source,
      notes: [],
    }));
  });
  return reasons.sort((a, b) => Math.abs(b.amount) - Math.abs(a.amount));
}

/**
 * Writes a clause for the rules that the explanation of a change of hearing does not word: notes heard
 * outside the chord, a dominant reaching its goal, how well the chords take in the notes, where the chords
 * change, and the rare mediant.
 */
function guideClause(
  input: ExplanationInput,
  share: RevisionRule,
  [own, rival]: [Reading, Reading],
  favoursOwn: boolean,
  [since, until]: [number, number],
): { clause: string; about: string; notes: FoundNote[] } | null {
  const [winner, loser] = favoursOwn ? [own, rival] : [rival, own];
  const [won, lost] = favoursOwn ? [share.to, share.from] : [share.from, share.to];
  const named = (reading: Reading) => readingInWords(reading);
  if (share.rule === "chord.ornamental_dissonance") {
    const outside = (findings: RuleFinding[]) =>
      distinctNotes(
        findings.flatMap((f) => (f.found_notes ?? []).filter((n) => n.role === "nonchord")),
      );
    const alsoOutside = new Set(outside(won).map((n) => `${n.midi} ${n.onset}`));
    const extra = outside(lost).filter(
      (n) =>
        n.onset >= since - 1e-6 &&
        n.onset < until - 1e-6 &&
        !alsoOutside.has(`${n.midi} ${n.onset}`),
    );
    if (extra.length === 0) return null;
    const pitches = [...new Set(extra.map((n) => noteWords(pitchName(n.name))))];
    const onsets = [...new Set(extra.map((n) => n.onset))];
    const where = atWords(input, onsets);
    const verb =
      pitches.length > 1 || onsets.length > 1
        ? "would be nonchord tones"
        : "would be a nonchord tone";
    return {
      clause: `heard as ${named(loser)}, the ${listWords(pitches)} ${where} ${verb}`,
      about: "nonchord_tone",
      notes: extra,
    };
  }
  if (share.rule === "function.goal_reached") {
    const reached = won.filter((f) => f.kind === "goal_reached");
    if (reached.length === 0) return null;
    const goals = [...new Set(reached.map((f) => String(f.values?.goal ?? "")))];
    const goal = goals.length === 1 ? `, the ${keyWords(goals[0]!)} chord` : "";
    const places = measuresWords(
      reached.flatMap((f) => input.measureOf(Number(f.values?.dominant_slice ?? f.slice)) ?? []),
    );
    const arrivals = reached.flatMap((f) => input.timeOf?.(f.slice ?? -1) ?? []);
    const arriving =
      reached.length === 1 && arrivals.length === 1 ? ` ${atWords(input, arrivals)}` : "";
    const clause =
      reached.length > 1
        ? `heard as ${named(winner)}, the dominant chords of ${places} each reach the chord they point to${goal}`
        : `heard as ${named(winner)}, the dominant chord of ${places} reaches the chord it points to${goal}${arriving && goal ? "," : ""}${arriving}`;
    return { clause, about: "goal_reached", notes: [] };
  }
  if (share.rule === "chord.compatibility")
    return {
      clause: `heard as ${named(winner)}, the chords take in more of the notes that sound as chord tones`,
      about: "",
      notes: [],
    };
  if (share.rule === "chord.strong_beat")
    return {
      clause: `heard as ${named(winner)}, the chords change on stronger beats`,
      about: "",
      notes: [],
    };
  if (share.rule === "function.rare_mediant") {
    const isAugmented = loser.quality === "a";
    if (!/^(III|iii)/.test(loser.figure)) return null;
    return {
      clause: isAugmented
        ? `${chordPhrase({ ...loser, inversion: 0 }).replace(/ in root position$/, "")} on the third degree is not among the common triads of ${keyWords(loser.key)}`
        : `the triad on the third degree, iii, is the least often used triad of ${keyWords(loser.key)}`,
      about: isAugmented ? "mediant.augmented" : "mediant.major",
      notes: [],
    };
  }
  return null;
}

/** The nonchord tones that a reading's own chord hears. */
function nonchordOf(offer: JointOffer): FoundNote[] {
  const found = (offer.findings ?? []).filter(
    (f) => f.rule === "chord.ornamental_dissonance" && f.kind === "nonchord_tone",
  );
  return distinctNotes(
    found.flatMap((f) => (f.found_notes ?? []).filter((n) => n.role === "nonchord")),
  );
}

/**
 * Takes the other reading from the readings offered, where no comparison is given: the first offered other
 * than the one explained, with each rule's share taken from what the rules found in each reading's own chord.
 */
function rivalFromOffers(input: ExplanationInput): Rival | null {
  const index = input.offers.findIndex((_, i) => i !== input.inspected);
  const offer = input.offers[index];
  const own = input.offers[input.inspected];
  if (!offer || !own) return null;
  const rules = [
    ...new Set([...(own.findings ?? []), ...(offer.findings ?? [])].map((f) => f.rule)),
  ];
  const of = (o: JointOffer, rule: string) => (o.findings ?? []).filter((f) => f.rule === rule);
  const sum = (findings: RuleFinding[]) => findings.reduce((total, f) => total + f.weighted, 0);
  return {
    offer,
    rules: rules.map((rule) => ({
      rule,
      amount: sum(of(own, rule)) - sum(of(offer, rule)),
      to: of(own, rule),
      from: of(offer, rule),
    })),
  };
}
