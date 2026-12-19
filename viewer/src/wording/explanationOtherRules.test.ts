import { expect, test } from "vitest";
import type { JointOffer, RuleFinding } from "../analysisDocument";
import { principleOf } from "../catalog";
import { otherFindingsSection, withOtherRules } from "./explanationOtherRules";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput } from "./explanationTypes";

function offer(key: string, findings: Partial<RuleFinding>[]): JointOffer {
  return {
    reading: { figure: "I", key },
    findings: findings.map((f) => ({
      rule: "key.trial",
      kind: "melody_note",
      ...f,
    })),
  } as unknown as JointOffer;
}

const TRIAL = {
  id: "key.trial",
  topic: "key",
  summary: "A trial: prefer keys that hold the melody.",
  citations: [],
};

function inputOf(offers: JointOffer[]): ExplanationInput {
  return {
    offers,
    inspected: 0,
    beatOf: () => undefined,
    measureOf: () => undefined,
    principle: (rule, about) => (rule === TRIAL.id ? principleOf(TRIAL, [], about) : undefined),
  };
}

const KEY_QUESTION: Question = {
  kind: "key",
  answers: [
    { value: "C", offers: [0] },
    { value: "G", offers: [1] },
  ],
  pair: [0, 1],
};

test("the findings of a rule without wording of its own are given behind more reasons", () => {
  const section = otherFindingsSection(inputOf([offer("C", [{}])]));
  expect(section?.sentences.every((s) => s.more)).toBe(true);
});

test("the findings of a rule with wording of its own are left to its wording", () => {
  expect(otherFindingsSection(inputOf([offer("C", [{ rule: "chord.bass_note" }])]))).toBeNull();
});

test("a rule that states no principle is explained by its summary", () => {
  const section = otherFindingsSection(inputOf([offer("C", [{}])]));
  expect(section?.sentences[0]?.why?.text).toBe(TRIAL.summary);
});

test("a key question says how many findings a rule without wording has in each reading", () => {
  const input = inputOf([offer("C", [{}]), offer("G", [{}, {}])]);
  const section = withOtherRules(input, [KEY_QUESTION], KEY_QUESTION, {
    title: "C or G?",
    sentences: [],
  });
  expect(section?.sentences[0]?.text).toBe(
    "key.trial found one finding in I in C and 2 findings in I in G.",
  );
});

test("a question leaves out a rule with as many findings in both readings", () => {
  const input = inputOf([offer("C", [{}]), offer("G", [{}])]);
  const section = withOtherRules(input, [KEY_QUESTION], KEY_QUESTION, {
    title: "C or G?",
    sentences: [],
  });
  expect(section?.sentences).toHaveLength(0);
});
