import { expect, test } from "vitest";
import type { AwaitedDominant, JointOffer } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { explanation } from "./explanation";
import { awaitedSentence } from "./explanationGoal";
import type { ExplanationInput } from "./explanationTypes";

/** A dominant heard at m. 1, beat 4, the fourth slice, each slice lasting a quarter note in 4/4. */
function awaited(figure: string, extra: Partial<AwaitedDominant> = {}): AwaitedDominant {
  return { at: 3, figure, key: "C", goal: "C", applied: false, ...extra };
}

/** An offer of a C chord at m. 2, beat 1, whose hypothesis held `held` and awaited a dominant's goal. */
function heard([key, figure]: [string, string], dominant: AwaitedDominant, held = "C"): JointOffer {
  return offer(key, figure, {
    reading: reading(key, figure, { root: "C" }),
    span: [4, 6],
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

const SENTENCES: [string, string | undefined, string][] = [
  [
    "an applied chord",
    rememberedText(heard(["C", "vi"], applied)),
    "By m. 1, beat 4, it had heard an applied chord, V⁴₂/IV, which points to the F major chord.",
  ],
  [
    "a dominant",
    rememberedText(heard(["C", "vi"], awaited("V7"))),
    "By m. 1, beat 4, it had heard the dominant, V⁷, which points to the C major chord.",
  ],
  [
    "a dominant of a key no longer held",
    rememberedText(heard(["G", "IV"], awaited("V7"), "G")),
    "By m. 1, beat 4, it had heard the dominant of C major, V⁷, which points to the C major chord.",
  ],
  [
    "a leading-tone chord applied to a degree of a key no longer held",
    rememberedText(heard(["G", "IV"], awaited("viio7/V", { goal: "G", applied: true }), "G")),
    "By m. 1, beat 4, it had heard an applied chord, vii°⁷/V in C, which points to the G major chord.",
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

test("a remembered dominant is cited from the memory of open items", () => {
  const sentence = awaitedSentence(inputOf([heard(["C", "IV"], applied)]), 0)!;
  expect(sentence.sources).toEqual([{ kind: "memory", offer: 0, memory: "memory.open_items" }]);
});

test("the key so far names the dominant awaited after the key held", () => {
  const section = explanation(inputOf([heard(["C", "IV"], applied)])).find(
    (s) => s.title === "The key so far",
  );
  expect(section?.sentences.map((s) => s.text)[1]).toBe(
    "By m. 1, beat 4, it had heard an applied chord, V⁴₂/IV, which points to the F major chord.",
  );
});
