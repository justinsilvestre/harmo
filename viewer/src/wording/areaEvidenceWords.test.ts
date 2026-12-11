import { expect, test } from "vitest";
import type { Condition, JointOffer, RuleFinding } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { explanation } from "./explanation";
import type { ExplanationInput } from "./explanationTypes";
import { areaEvidenceWords } from "./areaEvidenceWords";

/** Gives the measure of a slice, four slices to a measure. */
const measureOf = (slice: number) => String(Math.floor(slice / 4) + 1);

const FOR = "for" as const;
const AGAINST = "against" as const;

/** A finding of `key.area_evidence` at the fifth slice, m. 2. */
function found(
  kind: string,
  values: Record<string, unknown>,
  conditions: Condition[],
): RuleFinding {
  const raw = kind === "evidence_heard" ? 0.125 : -0.375;
  return {
    rule: "key.area_evidence",
    kind,
    slice: 4,
    values,
    conditions,
    raw,
    weighted: raw * 1.5,
  };
}

const entered = found("area_entered", { from: "C", to: "G", root: "G", quality: "M", time: 0 }, [
  { name: "tonic", bears: FOR },
  { name: "no_cadence", bears: AGAINST },
  { name: "no_own_chord", bears: AGAINST },
]);
const ownChord = found(
  "evidence_heard",
  { key: "G", from: "C", root: "D", quality: "M", outside_key: ["F#"] },
  [{ name: "new_own_chord", bears: FOR }],
);
const tonic = found(
  "evidence_heard",
  { key: "G", from: "C", root: "G", quality: "M", outside_key: [] },
  [{ name: "new_tonic", bears: FOR }],
);
const cadence = found(
  "evidence_heard",
  { key: "G", from: "C", root: "C", quality: "M", outside_key: [] },
  [{ name: "new_cadence", bears: FOR }],
);
const left = found("area_left", { left: "G", time: 3 }, [
  { name: "tonic", bears: FOR },
  { name: "no_cadence", bears: AGAINST },
  { name: "own_chord", bears: FOR },
]);

const textOf = (favouring: RuleFinding[], against: RuleFinding[]) =>
  areaEvidenceWords(measureOf, favouring, against)?.text;

const SENTENCES: [string, string | undefined, string][] = [
  [
    "a turn to a key at a chord of the key left",
    textOf([], [entered]),
    "Hearing G major here means turning to it from C major at the G major triad, with no cadence in G major or chord that C major lacks heard yet.",
  ],
  [
    "a chord that the key before lacks",
    textOf([ownChord], []),
    "The D major triad in m. 2 helps establish G major: its F♯ does not belong to C major.",
  ],
  [
    "the tonic chord of the key",
    textOf([tonic], []),
    "The tonic chord of G major in m. 2 helps establish the key.",
  ],
  [
    "a cadence in the key",
    textOf([cadence], []),
    "By m. 2, a cadence in G major has confirmed the key.",
  ],
  [
    "an area left before a cadence confirmed it",
    textOf([], [left]),
    "The music leaves G major with no cadence in G major heard in it.",
  ],
];

test.each(SENTENCES)("%s reads as written", (_, sentence, expected) => {
  expect(sentence).toBe(expected);
});

test.each(SENTENCES)("%s is well formed", (_, sentence) => {
  expect(sentenceFaults(sentence ?? "")).toEqual([]);
});

test("evidence heard rests on the principle of what establishes a key", () => {
  expect(areaEvidenceWords(measureOf, [ownChord], [])?.about).toBe("evidence_heard");
});

test("nothing is said where neither reading has a finding of the rule", () => {
  expect(areaEvidenceWords(measureOf, [], [])).toBeUndefined();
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

test("the key section says what the key turned to still lacks, and what would settle it", () => {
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
      findings: [entered],
    }),
  ];
  const section = explanation(inputOf(offers)).find((s) => s.title === "C major or G major?");
  const texts = section?.sentences.map((s) => s.text);
  expect(texts).toContain(
    "Hearing G major here means turning to it from C major at the G major triad, with no cadence in G major or chord that C major lacks heard yet.",
  );
  expect(texts?.at(-1)).toMatch(/^A cadence in G major would settle the key as G major\./);
});
