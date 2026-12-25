import { expect, test } from "vitest";
import type { JointOffer, Reading } from "../analysisDocument";
import type { ExplanationInput } from "./explanationTypes";
import { preferenceWords, preferredSection } from "./preferredWords";

const offer = (figure: string, preferred?: JointOffer["preferred"]): JointOffer => ({
  reading: { key: "A", figure } as Reading,
  preferred,
});

const inputOf = (offers: JointOffer[]): ExplanationInput => ({
  offers,
  inspected: 0,
  beatOf: () => undefined,
  measureOf: () => undefined,
});

const FIRST = { rule: "preferred.ranked_first", short: "fits best", says: "It fits best." };
const GOES_ON = { rule: "preferred.strong_beat_chord", short: "goes on", says: "It goes on." };

test("gives the reason of each preferred reading in order, then names the possible ones", () => {
  const section = preferredSection(
    inputOf([offer("V7", FIRST), offer("I", GOES_ON), offer("viio")]),
  );
  expect(section?.sentences.map((sentence) => sentence.text)).toEqual([
    "Preferred: V⁷ in A. It fits best.",
    "Preferred: I in A. It goes on.",
    "Also possible: vii° in A. It can be heard here, but nothing more speaks for it beside the readings above.",
  ]);
});

test("sets the figure of the reading that a reason names", () => {
  const beside = { key: "A", figure: "viio" };
  const reason = { rule: "", short: "", says: "It can stand for viio in A.", beside };
  expect(preferenceWords(reason)).toBe("It can stand for vii° in A.");
});

test("cites the rule that decided each", () => {
  const section = preferredSection(inputOf([offer("V7", FIRST), offer("I")]));
  expect(section?.sentences[0]!.sources).toEqual([
    { kind: "order", offer: 0, comparison: "preferred.ranked_first" },
  ]);
});

test("says nothing where the document does not tell the readings apart", () => {
  expect(preferredSection(inputOf([offer("V7"), offer("I")]))).toBeNull();
});
