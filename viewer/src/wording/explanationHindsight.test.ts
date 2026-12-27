import { expect, test } from "vitest";
import type { AnalysisDocument } from "../analysisDocument";
import { offer, segment } from "../testing/documentBuilders";
import { hindsightSections } from "./explanationHindsight";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput } from "./explanationTypes";

const INPUT: ExplanationInput = {
  offers: [offer("G", "V", { span: [0, 4] })],
  inspected: 0,
  beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
  measureOf: (slice) => String(Math.floor(slice / 4) + 1),
};

/** What is said of the key of a chord heard in G or C, given the cadences that follow it. */
function keyAnswer(offered: object[]): string | undefined {
  const document = { cadences: { top: [], offered }, key_changes: { top: [] } };
  const hindsight = {
    document: document as unknown as AnalysisDocument,
    segment: segment(0, 4, "V"),
    place: (_time: number, measure: string) => `m. ${measure}`,
  };
  const answers = ["G", "C"].map((value) => ({ value, offers: [0] }));
  const question = { kind: "key", answers, pair: null } as unknown as Question;
  return hindsightSections(INPUT, [question], hindsight)[0]?.sentences[0]?.text;
}

const cadence = (key: string, time: number, status = "Determined") => ({
  kind: "PAC",
  key,
  time,
  measure: String(time / 4 + 1),
  status,
});

test("the next cadence offered in one of the keys in question is told", () => {
  expect(keyAnswer([cadence("G", 16), cadence("C", 8)])).toBe(
    "The next authentic cadence in one of these keys is a perfect authentic cadence in C major at m. 3. Every reading offered there hears it.",
  );
});

test("a cadence that some readings offered there do not hear is told as such", () => {
  expect(keyAnswer([cadence("G", 8, "Interpretive")])).toMatch(
    /Not every reading offered there hears it\.$/,
  );
});

test("a cadence in a key not in question is not told", () => {
  expect(keyAnswer([cadence("F", 8)])).toBe(
    "No reading offered later hears an authentic cadence in any of these keys.",
  );
});

test("nothing is said of whether later music settles which chord is heard", () => {
  const hindsight = {
    document: { cadences: { top: [] } } as unknown as AnalysisDocument,
    segment: segment(0, 4, "V"),
    place: () => "",
  };
  const question = { kind: "chord", answers: [], pair: null } as unknown as Question;
  expect(hindsightSections(INPUT, [question], hindsight)).toEqual([]);
});
