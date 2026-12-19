import { expect, test } from "vitest";
import type { AnalysisDocument, Revision, RuleFinding } from "../analysisDocument";
import { offer, reading, segment } from "../testing/documentBuilders";
import { hindsightSections } from "./explanationHindsight";
import type { ExplanationInput } from "./explanationTypes";

const INPUT: ExplanationInput = {
  offers: [offer("G", "V", { span: [0, 4] })],
  inspected: 0,
  beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
  measureOf: (slice) => String(Math.floor(slice / 4) + 1),
};

function measureSet(slice: number): RuleFinding {
  const values = { outside_key: [], pitches: ["D", "F#", "A"] };
  return { rule: "key.segment_profile", kind: "measure_set", slice, values, raw: 1, weighted: 1 };
}

/** A change of hearing at m. 3 from V⁷ to V in G, which the key rule favours a little. */
function chordRevision(): Revision {
  const [from, to] = [reading("G", "V7", { root: "D" }), reading("G", "V", { root: "D" })];
  const rules = [
    { rule: "key.segment_profile", amount: 0.1, to: [measureSet(8)], from: [measureSet(8)] },
  ];
  const there = reading("G", "I", { root: "G" });
  return { about: ["chord"], slice: 8, time: 8, measure: "3", from, to, heard_there: there, rules };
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

test("a change of chord within one key gives no reason that compares the key with itself", () => {
  expect(changedTexts().filter((text) => text.includes("better than G major"))).toEqual([]);
});

test("a change told without an event or a reason opens with its place", () => {
  expect(changedTexts()[0]).toBe(
    "At m. 3, beat 1, the chord is heard as V in G rather than V⁷ in G.",
  );
});
