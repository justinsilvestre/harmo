import { expect, test } from "vitest";
import type { JointOffer, RuleFinding } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { keySection } from "./explanationKey";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput } from "./explanationTypes";

/**
 * What the key rule found over a measure of chorale 45, m. 10: the slice with A♯ fits B minor best, and the
 * finding lists A♯ as outside the scale of each key, the raised seventh of B minor among them.
 */
function measureSet(slice: number, weighted: number, outside: string[]): RuleFinding {
  const pitches = outside.length > 0 ? ["D", "F#", "A#"] : ["D", "F#"];
  const values = { measure: 10, outside_key: outside, pitches };
  return { rule: "key.segment_profile", kind: "measure_set", slice, values, raw: 1, weighted };
}

function heardIn(key: string, figure: string, weights: [number, number]): JointOffer {
  return offer(key, figure, {
    reading: reading(key, figure, { root: "D" }),
    span: [0, 2],
    findings: [measureSet(0, weights[0], []), measureSet(1, weights[1], ["A#"])],
  });
}

function sectionTexts(offers: JointOffer[]): string[] {
  const input: ExplanationInput = {
    offers,
    inspected: 1,
    beatOf: (time) => ({ measure: "10", beat: 1 + time }),
    measureOf: () => "10",
    timeOf: (slice) => slice,
  };
  const question: Question = {
    kind: "key",
    answers: [
      { value: "D", offers: [0] },
      { value: "b", offers: [1] },
    ],
    pair: [0, 1],
  };
  return keySection(input, question)!.sentences.map((s) => s.text);
}

test("the leading tone of a minor key is not said to lie outside it", () => {
  const texts = sectionTexts([heardIn("D", "I", [0.24, 0.61]), heardIn("b", "III", [0.2, 0.62])]);
  expect(texts.filter((text) => text.includes("not to B minor"))).toEqual([]);
});

test("a note outside both keys is not said to belong to the key favoured", () => {
  const texts = sectionTexts([heardIn("D", "I", [0.24, 0.61]), heardIn("b", "III", [0.2, 0.62])]);
  expect(texts.filter((text) => text.includes("A♯ in m. 10 belongs"))).toEqual([]);
});

test("the notes are said to fit the key the rule favours", () => {
  const texts = sectionTexts([heardIn("D", "I", [0.24, 0.61]), heardIn("b", "III", [0.2, 0.62])]);
  expect(texts.filter((text) => text.includes("fit D major better than B minor"))).toHaveLength(1);
});

test("notes listed from the start of a measure that later adds a pitch are called the first heard", () => {
  const texts = sectionTexts([heardIn("D", "I", [0.24, 0.61]), heardIn("b", "III", [0.2, 0.62])]);
  expect(
    texts.filter((text) => text.includes("The notes first heard in m. 10 (D and F♯)")),
  ).toHaveLength(1);
});
