import { expect, test } from "vitest";
import type { Condition, JointOffer, RuleFinding } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { developerExplanation } from "./explanation";
import type { ExplanationInput } from "./explanationTypes";
import { heldDepartureWords } from "./heldDepartureWords";

/** Gives the measure of a slice, four slices to a measure. */
const measureOf = (slice: number) => String(Math.floor(slice / 4) + 1);

/** A finding of `key.held_departure` at the fifth slice, m. 2. */
function found(
  kind: string,
  values: Record<string, unknown>,
  conditions: Condition[] = [],
): RuleFinding {
  const raw = kind === "borne_out" ? 1 : -1;
  return {
    rule: "key.held_departure",
    kind,
    slice: 4,
    values,
    conditions,
    raw,
    weighted: raw * 0.25,
  };
}

const charged = found("held_departure", { from: "C", to: "G", root: "G", quality: "M" }, [
  { name: "chord_of_key_left", bears: "against" },
]);
const ownChord = found(
  "borne_out",
  { from: "C", to: "G", root: "D", quality: "M", outside_key: ["F#"] },
  [{ name: "chord_of_its_own", bears: "for" }],
);
const cadence = found(
  "borne_out",
  { from: "C", to: "G", root: "G", quality: "M", outside_key: [] },
  [{ name: "cadence", bears: "for" }],
);
const sixFour = found(
  "borne_out",
  { from: "C", to: "G", root: "D", quality: "M", outside_key: ["F#"] },
  [{ name: "six_four", bears: "for" }],
);
const left = found("left_unborne", { from: "C", left: "G" });

const textOf = (favouring: RuleFinding[], against: RuleFinding[]) =>
  heldDepartureWords(measureOf, favouring, against)?.text;

const SENTENCES: [string, string | undefined, string][] = [
  [
    "a change made at a chord of the key left",
    textOf([], [charged]),
    "Hearing G major here means leaving C major at the G major triad, which still belongs to C major; nothing in G major has borne the change out yet.",
  ],
  [
    "a change made at a chord of the melodic minor scale of the key left",
    textOf([], [{ ...charged, values: { from: "b", to: "D", root: "E", quality: "Mm7" } }]),
    "Hearing D major here means leaving B minor at the E dominant seventh chord, whose notes all lie in the scales of B minor; nothing in D major has borne the change out yet.",
  ],
  [
    "a change borne out by a chord the old key lacks",
    textOf([ownChord], []),
    "The D major triad in m. 2 bears out the change to G major: its F♯ does not belong to C major.",
  ],
  [
    "a change borne out by a cadence",
    textOf([cadence], []),
    "The authentic cadence on the G major triad in m. 2 bears out the change to G major.",
  ],
  [
    "a change borne out by a cadential six-four",
    textOf([sixFour], []),
    "The dominant resolving the cadential six-four in m. 2 bears out the change to G major.",
  ],
  [
    "an area left before anything bore it out",
    textOf([], [left]),
    "The music leaves G major before anything in it has borne out the change from C major.",
  ],
];

test.each(SENTENCES)("%s reads as written", (_, sentence, expected) => {
  expect(sentence).toBe(expected);
});

test.each(SENTENCES)("%s is well formed", (_, sentence) => {
  expect(sentenceFaults(sentence ?? "")).toEqual([]);
});

test("a change borne out rests on the principle of what bears a modulation out", () => {
  expect(heldDepartureWords(measureOf, [ownChord], [])?.about).toBe("borne_out");
});

test("nothing is said where neither reading has a finding of the rule", () => {
  expect(heldDepartureWords(measureOf, [], [])).toBeUndefined();
});

function inputOf(offers: JointOffer[]): ExplanationInput {
  return {
    offers,
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf,
    timeOf: (slice) => slice,
  };
}

test("the key section says that a change at a chord of the key left favours staying", () => {
  const signature = { rule: "key.signature", kind: "signature", slice: 4, raw: 0, weighted: 0 };
  const offers = [
    offer("C", "V", 0, {
      reading: reading("C", "V", { root: "G" }),
      span: [4, 6],
      findings: [signature],
    }),
    offer("G", "I", 0.1, {
      reading: reading("G", "I", { root: "G" }),
      span: [4, 6],
      findings: [charged],
    }),
  ];
  const section = developerExplanation(inputOf(offers)).find(
    (s) => s.title === "C major or G major?",
  );
  expect(section?.sentences.map((s) => s.text)).toContain(
    "Hearing G major here means leaving C major at the G major triad, which still belongs to C major; nothing in G major has borne the change out yet.",
  );
});
