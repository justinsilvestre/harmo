import { expect, test } from "vitest";
import { phraseEnding } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { phraseFavourSentence } from "./phraseFavourWords";

const finding = (rule: string) => ({ rule, found: "" });
const cadence = { kind: "IAC", key: "G" };

/** Endings favoured by the given rules, with the sentence each should give. */
const CASES: [string[], string][] = [
  [
    [],
    "An ending here is favoured by the length of the phrase and by how it lines up with the phrases around it.",
  ],
  [["phrase.cadence"], "An ending here is favoured by an imperfect authentic cadence in G."],
  [["phrase.fermata"], "An ending here is favoured by a fermata."],
  [["phrase.gap"], "An ending here is favoured by a long note or a rest in the melody."],
  [["phrase.piece_end"], "An ending here is favoured by the end of the piece."],
  [
    ["phrase.cadence", "phrase.fermata"],
    "An ending here is favoured by an imperfect authentic cadence in G and a fermata.",
  ],
  [
    ["phrase.cadence", "phrase.gap", "phrase.piece_end"],
    "An ending here is favoured by an imperfect authentic cadence in G, a long note or a rest in the melody and the end of the piece.",
  ],
];

const endingFavouredBy = (rules: string[]) =>
  phraseEnding(8, { trace: rules.map((rule) => finding(rule)), cadence });

test.each(CASES)("an ending favoured by %j says so in a sentence", (rules, text) => {
  expect(phraseFavourSentence(endingFavouredBy(rules))).toBe(text);
});

test.each(CASES)("the sentence on an ending favoured by %j is well formed", (rules) => {
  expect(sentenceFaults(phraseFavourSentence(endingFavouredBy(rules)))).toEqual([]);
});
