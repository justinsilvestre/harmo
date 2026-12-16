import type { Reading } from "../analysisDocument";
import { listWords } from "./grammar";
import { goalClause, reachedAt } from "./explanationGoal";
import { heldDepartureWords } from "./heldDepartureWords";
import { keyWords } from "./keyWords";
import { notesOutsideKey } from "./keyMembership";
import { measuresWords } from "./measuresWords";
import { figureWords, noteWords } from "./explanationNotes";
import type { Question } from "./explanationQuestions";
import {
  type ExplanationInput,
  type ExplanationSection,
  type Located,
  type Sentence,
  because,
  findingsOf,
  has,
  sentence,
} from "./explanationTypes";

/** The smallest difference in a rule's contribution that counts as favouring one key. */
const FAVOURS = 0.005;

/** The rules whose findings can favour one key over another, in the order their sentences are given. */
const KEY_RULES = [
  "key.segment_profile",
  "key.context_profile",
  "key.signature",
  "key.modulation",
  "key.unconfirmed_departure",
  "key.held_departure",
  "function.goal_reached",
];

/** Writes the section on which key the chord is heard in: what it is in each, and what favours each. */
export function keySection(input: ExplanationInput, question: Question): ExplanationSection | null {
  const [home, away] = ordered(input, question.pair);
  const keys = [home, away].map((offer) => input.offers[offer]!.reading.key);
  const evidence = KEY_RULES.flatMap((rule) => favourSentence(input, [home, away], rule)).sort(
    (x, y) => Math.abs(y.size) - Math.abs(x.size),
  );
  const strongest = evidence[0];
  const answer = evidence.find((item) => item.side !== strongest?.side);
  const shown = [strongest, answer].filter((item) => item !== undefined);
  const sentences = [
    ...functionSentences(input, [home, away]),
    ...shown.map((item, index) =>
      index === 0 ? item.sentence : { ...item.sentence, text: onTheOtherSide(item.sentence.text) },
    ),
    ...evidence
      .filter((item) => !shown.includes(item))
      .map((item) => ({ ...item.sentence, more: true })),
  ];
  if (evidence.length > 0)
    sentences.push(
      sentence(
        "So far the music leaves the question open.",
        evidence.flatMap((item) => item.from.slice(0, 1)),
      ),
    );
  const settle = settleSentence(input, away);
  if (settle) sentences.push(settle);
  if (isOneReading(input, [home, away]))
    sentences.push(
      sentence(
        `Both name the chord as it is heard, so either is a correct analysis: whether the music turns to ${keyWords(keys[1]!)} or is heard within ${keyWords(keys[0]!)} is a matter of hearing.`,
        [],
      ),
    );
  return { title: `${keyWords(keys[0]!)} or ${keyWords(keys[1]!)}?`, sentences };
}

/** Whether two readings offered are answers of one reading to the question of which key names the chord. */
function isOneReading(input: ExplanationInput, [a, b]: [number, number]): boolean {
  const reading = (offer: number) => input.offers[offer]!.same_reading_as ?? offer;
  return reading(a) === reading(b);
}

/** Sets "On the other side," before a sentence that answers the one before it. */
function onTheOtherSide(text: string): string {
  return `On the other side, ${text.charAt(0).toLowerCase()}${text.slice(1)}`;
}

/** Puts first the reading that stays in the key heard before, if one of them changes key. */
function ordered(input: ExplanationInput, [a, b]: [number, number]): [number, number] {
  return findingsOf(input, a, "key.modulation", "change_of_key").length > 0 ? [b, a] : [a, b];
}

const DEGREE_NAMES: Record<string, string> = {
  i: "tonic",
  ii: "supertonic",
  iii: "mediant",
  iv: "subdominant",
  v: "dominant",
  vi: "submediant",
  vii: "leading-tone chord",
};

/** Names the function of a Roman numeral: "dominant" for V7, "dominant of the dominant" for V/V. */
export function functionName(figure: string): string | undefined {
  const [own, target] = figure.split("/");
  const name = (numeral: string) => DEGREE_NAMES[numeral.replace(/[^ivIV]/g, "").toLowerCase()];
  const ownName = own && name(own);
  if (!ownName) return undefined;
  if (!target) return ownName;
  const targetName = name(target);
  return targetName ? `${ownName} of the ${targetName}` : undefined;
}

/** Says what the chord is in each key, from what the diatonic preference found about each reading. */
function functionSentences(input: ExplanationInput, offers: [number, number]): Sentence[] {
  const isDiatonic = (offer: number) =>
    findingsOf(
      input,
      offer,
      "function.diatonic_preference",
      "category",
    )[0]?.finding.conditions?.some((c) => c.name === "diatonic") ?? false;
  const diatonicFirst = [...offers].sort((a, b) => Number(isDiatonic(b)) - Number(isDiatonic(a)));
  return diatonicFirst.flatMap((offer) => {
    const category = findingsOf(input, offer, "function.diatonic_preference", "category")[0];
    if (!category) return [];
    const reading = category.reading;
    const name = functionName(reading.figure);
    const figure = figureWords(reading.figure);
    const what = name ? `the ${name}, ${figure}` : figure;
    const tonicized = category.finding.values?.tonicized as string | undefined;
    if (category.finding.conditions?.some((c) => c.name === "diatonic"))
      return [
        sentence(
          `In ${noteWords(reading.key)}, the ${chordName(reading)} chord belongs to the key: it is ${what}.`,
          [category],
        ),
      ];
    if (tonicized) {
      const profile = findingsOf(input, offer, "key.segment_profile", "measure_set")[0];
      const outside = notesOutsideKey(
        (profile?.finding.values?.outside_key as string[] | undefined) ?? [],
        reading.key,
      );
      const lacking =
        outside.length > 0 ? `, which has no ${listWords(outside.map(noteWords), "or")},` : "";
      const continues = category.finding.conditions?.some(
        (c) => c.name === "continues_tonicization",
      )
        ? `, continuing a turn toward ${tonicized} already under way`
        : "";
      if (has(category.finding, "notes_in_key"))
        return [
          sentence(
            `In ${noteWords(reading.key)}, its notes all lie in the key, but it is heard as pointing toward ${noteWords(tonicized)}: ${what}${continues}.`,
            [category],
          ),
        ];
      return [
        sentence(
          `In ${noteWords(reading.key)}${lacking} it is borrowed from ${noteWords(tonicized)} to point toward it: ${what}${continues}.`,
          profile ? [category, profile] : [category],
        ),
      ];
    }
    const sounds = category.finding.conditions?.some((c) => c.name === "altered_tone_sounds")
      ? ", and its altered tone sounds as it begins"
      : "";
    return [
      sentence(`In ${noteWords(reading.key)}, it is an altered chord, ${what}${sounds}.`, [
        category,
      ]),
    ];
  });
}

function chordName(reading: Reading): string {
  return noteWords(reading.root ?? reading.chord);
}

/** Sums a rule's weighted findings over the slices that both offers' segments cover. */
function sharedSum(
  input: ExplanationInput,
  offer: number,
  rule: string,
  shared: [number, number],
): Located[] {
  return findingsOf(input, offer, rule).filter((located) => {
    const first = located.finding.slice ?? 0;
    return first >= shared[0] && first <= shared[1];
  });
}

/** Returns the share of a finding's weight that falls within the shared slices. */
function weightWithin(located: Located, shared: [number, number]): number {
  const first = located.finding.slice ?? 0;
  const last = (located.finding.values?.last_slice as number | undefined) ?? first;
  const covered = Math.min(last, shared[1]) - Math.max(first, shared[0]) + 1;
  return (located.finding.weighted * Math.max(0, covered)) / (last - first + 1);
}

/** The slices that both offers' findings cover. */
function sharedSlices(input: ExplanationInput, offers: [number, number]): [number, number] {
  const range = (offer: number): [number, number] => {
    const slices = (input.offers[offer]!.findings ?? []).flatMap((f) => [
      f.slice ?? 0,
      (f.values?.last_slice as number | undefined) ?? f.slice ?? 0,
    ]);
    return [Math.min(...slices), Math.max(...slices)];
  };
  const [a, b] = offers.map(range) as [[number, number], [number, number]];
  return [Math.max(a[0], b[0]), Math.min(a[1], b[1])];
}

/** Writes what a rule found that favours one of the two keys, and which, if its findings differ. */
function favourSentence(
  input: ExplanationInput,
  offers: [number, number],
  rule: string,
): { side: number; sentence: Sentence; from: Located[]; size: number }[] {
  const shared = sharedSlices(input, offers);
  const found = offers.map((offer) => sharedSum(input, offer, rule, shared));
  const sums = found.map((list) => list.reduce((sum, l) => sum + weightWithin(l, shared), 0));
  const difference = sums[0]! - sums[1]!;
  if (Math.abs(difference) < FAVOURS) return [];
  const side = difference > 0 ? 0 : 1;
  const from = [...found[0]!, ...found[1]!];
  const keys = offers.map((offer) => input.offers[offer]!.reading.key);
  const worded =
    rule === "key.held_departure"
      ? heldDepartureWords(
          input.measureOf,
          found[side]!.map((l) => l.finding),
          found[1 - side]!.map((l) => l.finding),
        )
      : favourWords(input, rule, found, [keys[side]!, keys[1 - side]!]);
  if (!worded) return [];
  const [text, about] =
    typeof worded === "string" ? [worded, PRINCIPLE_OF[rule] ?? ""] : [worded.text, worded.about];
  const made = because(input, sentence(text, from), rule, about);
  return [{ side, sentence: made, from, size: difference }];
}

/** The principle each key rule's sentence gives as its reason, for the rules whose sentence has one kind. */
const PRINCIPLE_OF: Record<string, string> = {
  "key.segment_profile": "measure_set",
  "key.context_profile": "music_so_far",
  "key.signature": "signature",
  "key.modulation": "change_of_key",
  "key.unconfirmed_departure": "unconfirmed_area",
  "function.goal_reached": "goal_reached",
};

/** Words for what a rule found, given the key it favours and the other: one reason, in one sentence. */
function favourWords(
  input: ExplanationInput,
  rule: string,
  found: Located[][],
  [favoured, other]: [string, string],
): string | undefined {
  const all = found.flat();
  const values = (kind: string) => all.find((l) => l.finding.kind === kind)?.finding.values ?? {};
  if (rule === "key.segment_profile") {
    const measures = [
      ...new Set(all.map((l) => input.measureOf(l.finding.slice ?? 0)).filter(Boolean)),
    ];
    const pitches = sortedFromC((values("measure_set").pitches as string[] | undefined) ?? []).map(
      noteWords,
    );
    const outsideOf = (key: string) =>
      all
        .filter((l) => l.reading.key === key)
        .flatMap((l) =>
          notesOutsideKey((l.finding.values?.outside_key as string[] | undefined) ?? [], key),
        );
    const alsoOutside = new Set(outsideOf(favoured));
    const foreign = [...new Set(outsideOf(other))]
      .filter((note) => !alsoOutside.has(note))
      .map(noteWords);
    const place = measures.length > 0 ? ` in ${measuresWords(measures as string[])}` : "";
    if (foreign.length > 0)
      return `The ${listWords(foreign)}${place} ${foreign.length > 1 ? "belong" : "belongs"} to ${keyWords(favoured)} but not to ${keyWords(other)}.`;
    const heard = new Set(
      all.flatMap((l) => (l.finding.values?.pitches as string[] | undefined) ?? []),
    );
    const first = heard.size > pitches.length ? " first heard" : "";
    return `The notes${first}${place} (${listWords(pitches)}) fit ${keyWords(favoured)} better than ${keyWords(other)}.`;
  }
  if (rule === "key.context_profile") {
    const bests = new Set(all.map((l) => l.finding.values?.best_key));
    const fits =
      bests.size === 1 && bests.has(favoured)
        ? `fits ${keyWords(favoured)} best`
        : `fits ${keyWords(favoured)} better than ${keyWords(other)}`;
    return `The music heard so far, the latest counting most, ${fits}.`;
  }
  if (rule === "key.signature") {
    const signature = values("signature");
    const names = ((signature.names as string[] | undefined) ?? []).map(keyWords);
    const fifths = (signature.fifths as number | undefined) ?? 0;
    return `The key signature, with ${signatureWords(fifths)}, names ${listWords(names)}.`;
  }
  if (rule === "key.modulation") {
    const change = values("change_of_key");
    return `Hearing ${keyWords(String(change.to))} means a change of key from ${keyWords(String(change.from))}.`;
  }
  if (rule === "key.unconfirmed_departure") {
    if (all.some((l) => l.finding.kind === "area_confirmed"))
      return `A cadence in ${keyWords(favoured)} confirms it here.`;
    return `No cadence in ${keyWords(other)} has confirmed it yet.`;
  }
  if (rule === "function.goal_reached") {
    const source = all.find((l) => l.reading.key === favoured)?.source;
    const offer = source?.kind === "finding" ? source.offer : undefined;
    const reached = offer === undefined ? null : reachedAt(input, offer);
    const held = offer === undefined ? undefined : input.offers[offer]!.remembered?.key;
    return reached ? `In ${favoured}, ${goalClause(input, reached, held)}.` : undefined;
  }
  return undefined;
}

/** Orders note names as a scale from C: C, D, F#, G, A, B. */
function sortedFromC(names: string[]): string[] {
  const letter = (name: string) => "CDEFGAB".indexOf(name.charAt(0));
  return [...names].sort((a, b) => letter(a) - letter(b) || a.localeCompare(b));
}

function signatureWords(fifths: number): string {
  if (fifths === 0) return "no sharps or flats";
  const count = Math.abs(fifths);
  const sign = fifths > 0 ? "sharp" : "flat";
  const number =
    ["one", "two", "three", "four", "five", "six", "seven"][count - 1] ?? String(count);
  return `${number} ${sign}${count === 1 ? "" : "s"}`;
}

/** Says what would settle the key, from the finding that the new key is not yet confirmed. */
function settleSentence(input: ExplanationInput, away: number): Sentence | null {
  const unconfirmed = findingsOf(input, away, "key.unconfirmed_departure", "unconfirmed_area")[0];
  if (!unconfirmed) return null;
  const to = keyWords(unconfirmed.reading.key);
  const from = keyWords(unconfirmed.finding.values?.left as string);
  return sentence(
    `A cadence in ${to} would settle the key as ${to}. A return to ${from} before any cadence in ${to} would make the passage a brief turn toward ${to} within ${from}.`,
    [unconfirmed],
  );
}
