import { expect, test } from "vitest";
import type { AwaitedDominant, Condition, JointOffer, RuleFinding } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { developerExplanation } from "./explanation";
import { awaitedSentence, goalSentences } from "./explanationGoal";
import type { ExplanationInput } from "./explanationTypes";

/** A dominant heard at m. 1, beat 4, the fourth slice, each slice lasting a quarter note in 4/4. */
function awaited(figure: string, extra: Partial<AwaitedDominant> = {}): AwaitedDominant {
  return { at: 3, figure, key: "C", goal: "C", applied: false, ...extra };
}

/** The finding that credits the goal's arrival at a slice, for the dominant at the fourth slice. */
function goalReached(slice = 4, conditions: Condition[] = []): RuleFinding {
  const values = { dominant: "G", goal: "C", dominant_slice: 3 };
  return {
    rule: "function.goal_reached",
    kind: "goal_reached",
    slice,
    values,
    conditions,
    raw: 1,
    weighted: 0.75,
  };
}

/** An offer of a C chord at m. 2, beat 1, whose hypothesis held `held` and awaited a dominant's goal. */
function heard(
  [key, figure]: [string, string],
  dominant: AwaitedDominant,
  findings: RuleFinding[] = [],
  held = "C",
): JointOffer {
  return offer(key, figure, 0, {
    reading: reading(key, figure, { root: "C" }),
    span: [4, 6],
    findings,
    remembered: { key: held, since: 0, home: "C", awaited: dominant },
  });
}

function inputOf(offers: JointOffer[]): ExplanationInput {
  return {
    offers,
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: (slice) => String(Math.floor(slice / 4) + 1),
    timeOf: (slice) => slice,
  };
}

function rememberedText(offered: JointOffer): string | undefined {
  return awaitedSentence(inputOf([offered]), 0)?.text;
}

const applied = awaited("V2/IV", { goal: "F", applied: true });
const toDominant = awaited("V65/V", { goal: "G", applied: true });
const delayed = goalReached(4, [{ name: "delayed_by_six_four", bears: "for" }]);

const SENTENCES: [string, string | undefined, string][] = [
  [
    "an applied chord whose goal is the chord inspected",
    rememberedText(heard(["C", "IV"], applied, [goalReached()])),
    "At m. 1, beat 4, it heard an applied chord, V⁴₂/IV, whose goal is this F chord.",
  ],
  [
    "a dominant whose goal is the chord inspected",
    rememberedText(heard(["C", "I"], awaited("V7"), [goalReached()])),
    "At m. 1, beat 4, it heard the dominant, V⁷, whose goal is this C chord.",
  ],
  [
    "an applied chord whose goal a cadential six-four delays",
    rememberedText(heard(["C", "I64"], toDominant, [delayed])),
    "At m. 1, beat 4, it heard an applied chord, V⁶₅/V, whose goal, the G chord, this cadential six-four delays.",
  ],
  [
    "a dominant whose goal the chord inspected is not",
    rememberedText(heard(["C", "vi"], awaited("V7"))),
    "At m. 1, beat 4, it heard the dominant, V⁷, which points to the C major chord.",
  ],
  [
    "a dominant of a key no longer held",
    rememberedText(heard(["G", "IV"], awaited("V7"), [], "G")),
    "At m. 1, beat 4, it heard the dominant of C major, V⁷, which points to the C major chord.",
  ],
  [
    "a leading-tone chord applied to a degree of a key no longer held",
    rememberedText(heard(["G", "IV"], awaited("viio7/V", { goal: "G", applied: true }), [], "G")),
    "At m. 1, beat 4, it heard an applied chord, vii°⁷/V in C, which points to the G major chord.",
  ],
  [
    "the one reading of two that reaches a goal",
    goalSentences(
      inputOf([heard(["C", "IV"], applied, [goalReached()]), heard(["C", "V"], applied)]),
      [0, 1],
    )[0]?.text,
    "Heard as IV in C, this chord is the goal of the applied chord V⁴₂/IV at m. 1, beat 4.",
  ],
  [
    "the one reading of two whose cadential six-four delays a goal",
    goalSentences(
      inputOf([heard(["C", "V"], toDominant), heard(["C", "I64"], toDominant, [delayed])]),
      [0, 1],
    )[0]?.text,
    "Heard as I⁶₄ in C, this cadential six-four delays the G chord, the goal of the applied chord V⁶₅/V at m. 1, beat 4.",
  ],
];

test.each(SENTENCES)("%s reads as written", (_, sentence, expected) => {
  expect(sentence).toBe(expected);
});

test.each(SENTENCES)("%s is well formed", (_, sentence) => {
  expect(sentenceFaults(sentence ?? "")).toEqual([]);
});

test("no dominant is named where none awaits its goal", () => {
  const offered = heard(["C", "I"], awaited("V7"));
  expect(
    awaitedSentence(inputOf([{ ...offered, remembered: { key: "C", since: 0, home: "C" } }]), 0),
  ).toBeNull();
});

test("a goal reached is cited from the memory of open items and from the rule that credits it", () => {
  const sentence = awaitedSentence(inputOf([heard(["C", "IV"], applied, [goalReached()])]), 0)!;
  expect(sentence.sources).toEqual([
    { kind: "memory", offer: 0, memory: "memory.open_items" },
    { kind: "finding", offer: 0, finding: 0 },
  ]);
});

test("the key so far names the dominant awaited after the key held", () => {
  const offers = [heard(["C", "IV"], applied, [goalReached()])];
  const section = developerExplanation(inputOf(offers)).find((s) => s.title === "The key so far");
  expect(section?.sentences.map((s) => s.text)[1]).toBe(
    "At m. 1, beat 4, it heard an applied chord, V⁴₂/IV, whose goal is this F chord.",
  );
});

test("a question says nothing of a goal that both readings reach", () => {
  const both = [
    heard(["C", "IV"], applied, [goalReached()]),
    heard(["C", "V"], applied, [goalReached()]),
  ];
  expect(goalSentences(inputOf(both), [0, 1])).toEqual([]);
});

test("a question about a new chord says nothing of the goal the chord going on reached when it began", () => {
  const going = {
    ...heard(["C", "IV"], applied, [goalReached(2)]),
    span: [2, 6] as [number, number],
  };
  const fresh = heard(["C", "V"], applied);
  expect(goalSentences(inputOf([going, fresh]), [0, 1])).toEqual([]);
});

test("the key a reading's goal is heard in favours it", () => {
  const signature = { rule: "key.signature", kind: "signature", slice: 4, raw: 0, weighted: 0 };
  const offers = [
    heard(["C", "I"], awaited("V7"), [goalReached()]),
    heard(["G", "IV"], awaited("V7"), [signature], "G"),
  ];
  const section = developerExplanation(inputOf(offers)).find(
    (s) => s.title === "C major or G major?",
  );
  expect(section?.sentences.map((s) => s.text)).toContain(
    "In C, this chord is the goal of the dominant V⁷ at m. 1, beat 4.",
  );
});
