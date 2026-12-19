import { expect, test } from "vitest";
import type { RuleFinding } from "../analysisDocument";
import type { ExplanationInput, Located } from "./explanationTypes";
import { findingWords } from "./findingWords";

const INPUT: ExplanationInput = {
  offers: [],
  inspected: 0,
  beatOf: (time) => ({ measure: "3", beat: 1 + time }),
  measureOf: () => "3",
  timeOf: (slice) => slice,
};

function located(finding: Partial<RuleFinding>): Located {
  const whole: RuleFinding = {
    rule: "key.trial",
    kind: "melody_note",
    ...finding,
  };
  return {
    finding: whole,
    source: { kind: "finding", offer: 0, finding: 0 },
    reading: { figure: "i", key: "d" } as Located["reading"],
  };
}

const NOTE = { slice: 0, name: "F4", midi: 65, onset: 0, part: 0, melody: true, role: "in_scale" };

test("a finding names its place, notes with their roles, and values", () => {
  const finding = { slice: 0, found_notes: [NOTE], values: { degree: "3" } };
  expect(findingWords(INPUT, located(finding))).toBe(
    "At m. 3, beat 1, key.trial found a melody note: F4 in the melody, as in scale, with degree 3.",
  );
});

test("a finding gives the conditions that bear for the reading as reasons and the others as concessions", () => {
  const conditions = [
    { name: "outside_scale", bears: "against" as const },
    { name: "on_beat", bears: "for" as const },
  ];
  expect(findingWords(INPUT, located({ conditions }))).toBe(
    "The rule key.trial found a melody note, since “on beat” applied, although “outside scale” applied.",
  );
});

test("a finding that stands for a run of slices names the stretch", () => {
  expect(findingWords(INPUT, located({ slice: 0, values: { last_slice: 2 } }))).toMatch(
    /^From m\. 3, beat 1 to m\. 3, beat 3, /,
  );
});
