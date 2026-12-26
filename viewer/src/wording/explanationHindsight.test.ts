import { expect, test } from "vitest";
import type { AnalysisDocument, Revision } from "../analysisDocument";
import { offer, reading, segment } from "../testing/documentBuilders";
import { hindsightSections } from "./explanationHindsight";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput } from "./explanationTypes";

const INPUT: ExplanationInput = {
  offers: [offer("G", "V", { span: [0, 4] })],
  inspected: 0,
  beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
  measureOf: (slice) => String(Math.floor(slice / 4) + 1),
};

/** A change of hearing at m. 3 from V⁷ to V in G. */
function chordRevision(): Revision {
  const [from, to] = [reading("G", "V7", { root: "D" }), reading("G", "V", { root: "D" })];
  const there = reading("G", "I", { root: "G" });
  return {
    about: ["chord"],
    slice: 8,
    time: 8,
    measure: "3",
    from,
    to,
    heard_there: there,
    rules: [],
  };
}

function changedTexts(): string[] {
  const hindsight = {
    document: { cadences: { top: [] }, key_changes: { top: [] } } as unknown as AnalysisDocument,
    segment: segment(0, 4, "V", { revisions: [chordRevision()] }),
    place: (time: number, measure: string) => `m. ${measure}, beat ${1 + (time % 4)}`,
  };
  const sections = hindsightSections(INPUT, [], hindsight);
  return sections.flatMap((section) => section.sentences.map((s) => s.text));
}

test("a change told without an event opens with its place", () => {
  expect(changedTexts()[0]).toBe(
    "At m. 3, beat 1, the chord is heard as V in G rather than V⁷ in G.",
  );
});

/** What is said to settle whether a chord heard in G is in G or C, given the cadences that follow it. */
function keyAnswer(top: object[], offered: object[]): string | undefined {
  const document = { cadences: { top, offered }, key_changes: { top: [] } };
  const hindsight = {
    document: document as unknown as AnalysisDocument,
    segment: segment(0, 4, "V"),
    place: (_time: number, measure: string) => `m. ${measure}`,
  };
  const answers = ["G", "C"].map((value) => ({ value, offers: [0] }));
  const question = { kind: "key", answers, pair: null } as unknown as Question;
  return hindsightSections(INPUT, [question], hindsight)[0]?.sentences[0]?.text;
}

const cadence = (key: string, time: number) => ({
  kind: "PAC",
  key,
  time,
  measure: String(time / 4 + 1),
  status: "Determined",
});

test("a cadence in the key of the reading ranked first settles the key", () => {
  expect(keyAnswer([cadence("G", 8)], [cadence("C", 16)])).toMatch(
    /m\. 3 confirms G major, which settles/,
  );
});

test("an earlier cadence offered in another key in question leaves the key open", () => {
  expect(keyAnswer([cadence("G", 16)], [cadence("C", 8)])).toMatch(
    /m\. 3 confirms C major in a reading offered there, but .* stays open/,
  );
});

test("a cadence that only a reading offered hears in the key of the reading ranked first leaves the key open", () => {
  expect(keyAnswer([], [cadence("G", 8)])).toMatch(
    /m\. 3 confirms G major in a reading offered there, but .* stays open/,
  );
});

test("a cadence offered in a key not in question is not told", () => {
  expect(keyAnswer([], [cadence("F", 8)])).toMatch(/^No later cadence confirms the key/);
});

test("a cadence that follows one in a third key says nothing about the chord", () => {
  expect(keyAnswer([], [cadence("D", 8), cadence("C", 16)])).toMatch(
    /^No later cadence confirms the key/,
  );
});
