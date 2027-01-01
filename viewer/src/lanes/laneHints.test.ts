import { expect, test } from "vitest";
import type { AnalysisDocument } from "../analysisDocument";
import { analysis, cadence, phraseEnding, segment } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { cadenceLane } from "./cadenceLane";
import { phraseLane } from "./phraseLane";

type Standing = [string, { isOpen: boolean; isFoundLater: boolean }, string];

/** The ways a cadence or an ending may stand, with what the hover text adds for each. */
const STANDINGS: Standing[] = [
  ["settled", { isOpen: false, isFoundLater: false }, ""],
  ["open", { isOpen: true, isFoundLater: false }, " Other readings of it are offered."],
  [
    "found later",
    { isOpen: false, isFoundLater: true },
    " It was not heard as a {what} at the time, only later.",
  ],
  [
    "open and found later",
    { isOpen: true, isFoundLater: true },
    " Other readings of it are offered. It was not heard as a {what} at the time, only later.",
  ],
];

function documentWith({ isOpen, isFoundLater }: Standing[1]): AnalysisDocument {
  const status = isOpen ? "Interpretive" : "Determined";
  const later = isFoundLater ? [{ slice: 0, time: 4, measure: "1", kind: "IAC", key: "G" }] : [];
  const ending = phraseEnding(4, {
    status,
    trace: [{ rule: "phrase.fermata", found: "" }],
  });
  return analysis([segment(0, 8, "I")], {
    cadences: {
      top: [cadence(4, 2, { kind: "IAC", status })],
      only_held_at_moment: [],
      only_in_top: later,
    },
    phrases: { top: [ending], only_held_at_moment: [], only_in_top: later },
  });
}

const cadenceHint = (standing: Standing[1]) =>
  cadenceLane(documentWith(standing), undefined).rows[0]![0]!.hint;
const phraseHint = (standing: Standing[1]) =>
  phraseLane(documentWith(standing), undefined).rows[0]![0]!.hint;

test.each(STANDINGS)("the hover text of a %s cadence says how it stands", (_, standing, more) => {
  expect(cadenceHint(standing)).toBe(
    `Imperfect authentic cadence in G, arriving at m. 1.${more.replaceAll("{what}", "cadence")}`,
  );
});

test.each(STANDINGS)("the hover text of a %s cadence is well formed", (_, standing) => {
  expect(sentenceFaults(cadenceHint(standing))).toEqual([]);
});

test.each(STANDINGS)(
  "the hover text of a %s phrase ending says how it stands",
  (_, standing, more) => {
    expect(phraseHint(standing)).toBe(
      `Phrase ending at m. 1. An ending here is favoured by a fermata.${more.replaceAll("{what}", "phrase ending")}`,
    );
  },
);

test.each(STANDINGS)("the hover text of a %s phrase ending is well formed", (_, standing) => {
  expect(sentenceFaults(phraseHint(standing))).toEqual([]);
});
