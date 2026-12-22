import { expect, test } from "vitest";
import type { JointOffer } from "../analysisDocument";
import { offer } from "../testing/documentBuilders";
import type { ExplanationInput } from "./explanationTypes";
import { orderSection } from "./orderWords";

const NOTES = ["F#", "A", "D"];

/** An offer of `figure` in G whose chord hears `outside` as notes outside it, of F♯, A and D on the beat. */
function standing(figure: string, outside: string[]): JointOffer {
  return offer("G", figure, {
    order: [{ comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside }],
  });
}

/** The offers given, ranked as `ranks` says, from 1. */
function rankedAs(offers: JointOffer[], ranks: number[]): JointOffer[] {
  return offers.map((offer, index) => ({ ...offer, rank: ranks[index] }));
}

function textsOf(offers: JointOffer[]): string[] {
  const input: ExplanationInput = {
    offers,
    inspected: 0,
    beatOf: () => undefined,
    measureOf: () => undefined,
  };
  return orderSection(input)?.sentences.map((sentence) => sentence.text) ?? [];
}

test("says which notes each reading hears outside its chord, readings alike together", () => {
  const offers = [
    standing("V6", []),
    standing("iii43", []),
    standing("iii64", ["A"]),
    standing("IV6", NOTES),
  ];
  expect(textsOf(rankedAs(offers, [1, 1, 2, 3]))).toEqual([
    "On this beat F♯, A and D sound.",
    "Heard as V⁶ in G or iii⁴₃ in G, all of them are chord tones.",
    "Heard as iii⁶₄ in G, A is a note outside the chord.",
    "Heard as IV⁶ in G, F♯, A and D are notes outside the chord.",
    "Ranked first, V⁶ in G and iii⁴₃ in G, equally likely; second, iii⁶₄ in G; third, IV⁶ in G.",
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "Nothing tells V⁶ in G and iii⁴₃ in G apart: they stand alike on every one of these.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("tells apart readings that hear different notes outside the chord, ranks them by how many, and counts a long list", () => {
  const many = ["I", "ii", "iii", "IV", "V", "vi"].map((figure) => standing(figure, ["A"]));
  const texts = textsOf(rankedAs([standing("V6", ["D"]), ...many], [1, 1, 1, 1, 1, 1, 1]));
  expect(texts[1]).toBe("Heard as V⁶ in G, D is a note outside the chord.");
  expect(texts[2]).toBe(
    "Heard as I in G, ii in G, iii in G, IV in G, V in G or 1 other reading, A is a note outside the chord.",
  );
  expect(texts[3]).toBe(
    "Ranked first, V⁶ in G, I in G, ii in G, iii in G, IV in G and 2 other readings, equally likely.",
  );
});

test("takes the ranks the document gives", () => {
  const offers = [
    { ...standing("V6", []), rank: 1 },
    { ...standing("iii43", []), rank: 2 },
  ];
  expect(textsOf(offers)).toContain("Ranked first, V⁶ in G; second, iii⁴₃ in G.");
});

test("says nothing of the order where one reading is offered", () => {
  expect(textsOf([standing("V6", [])])).toEqual([]);
});

/** An offer of `figure` in `key` that hears A outside its chord, its key fitting the bars heard as `fit` says. */
function keyed(key: string, figure: string, fit: number): JointOffer {
  return offer(key, figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside: ["A"] },
      { comparison: "order.key_fit", kind: "key_fit", fit, bars: [3, 4] },
    ],
  });
}

test("says which keys fit the bars heard best where readings take in the same notes", () => {
  const offers = [
    keyed("G", "V", -10),
    keyed("e", "VII", -14),
    keyed("D", "I", -20),
    keyed("D", "I7", -20),
  ];
  expect(textsOf(rankedAs(offers, [1, 2, 3, 3]))).toEqual([
    "On this beat F♯, A and D sound.",
    "Heard as V in G, VII in e, I in D or I⁷ in D, A is a note outside the chord.",
    "Taking the notes of each bar heard so far, and letting the key change only where the notes give strong reason, G major fits best, then E minor and D major, in that order.",
    "Ranked first, V in G; second, VII in e; third, I in D and I⁷ in D, equally likely.",
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "Nothing tells I in D and I⁷ in D apart: they stand alike on every one of these.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("says nothing of keys where only one reading's key is known", () => {
  const texts = textsOf([standing("V6", []), keyed("e", "VII", -14)]);
  expect(texts.some((text) => text.includes("fits best"))).toBe(false);
});

/** An offer of `figure` in G that takes in G, B and D alike, its chord lacking `missing`. */
function lacking(figure: string, missing: string[]): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["G", "B", "D"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, bars: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing },
    ],
  });
}

test("says which notes of their chord the readings lack where that decides", () => {
  const offers = [
    lacking("I", []),
    lacking("V7/IV", ["F"]),
    lacking("vi7", ["E"]),
    lacking("iii65", ["F#"]),
  ];
  expect(textsOf(rankedAs(offers, [1, 2, 2, 2]))).toEqual([
    "On this beat G, B and D sound.",
    "Heard as I in G, V⁷/IV in G, vi⁷ in G or iii⁶₅ in G, all of them are chord tones.",
    "Not every chord sounds complete: heard as V⁷/IV in G, the chord's F does not sound; heard as vi⁷ in G, the chord's E does not sound; heard as iii⁶₅ in G, the chord's F♯ does not sound.",
    "Ranked first, I in G; second, V⁷/IV in G, vi⁷ in G and iii⁶₅ in G, equally likely.",
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "Nothing tells V⁷/IV in G, vi⁷ in G and iii⁶₅ in G apart: they stand alike on every one of these.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("names three groups of readings that lack notes of their chord and counts the rest", () => {
  const offers = [
    lacking("I", []),
    lacking("iii", ["F#"]),
    lacking("vi7", ["E"]),
    lacking("V7/IV", ["F"]),
    lacking("I7", ["F#"]),
    lacking("iii7", ["F#", "A"]),
    lacking("V9", ["A", "C", "F#"]),
  ];
  expect(textsOf(offers)[2]).toBe(
    "Not every chord sounds complete: heard as iii in G or I⁷ in G, the chord's F♯ does not sound; heard as vi⁷ in G, the chord's E does not sound; heard as V⁷/IV in G, the chord's F does not sound; 2 other readings lack some of their chord's notes.",
  );
});

/** An offer of `figure` in G alike on the notes, the key and the notes of its chord, after a chord on `before`. */
function after(figure: string, before?: string, fifths?: number): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["G", "B", "D"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, bars: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: [] },
      { comparison: "order.progression", kind: "progression", before, fifths },
    ],
  });
}

test("says where the chord before lies, in fifths, where that decides", () => {
  const offers = [after("I", "D", 1), after("I6", "D", 1), after("iii64", "F#", 4), after("V/V")];
  expect(textsOf(rankedAs(offers, [1, 1, 2, 3]))).toEqual([
    "On this beat G, B and D sound.",
    "Heard as I in G, I⁶ in G, iii⁶₄ in G or V/V in G, all of them are chord tones.",
    "Counted in fifths from the root of the chord heard just before: heard as I in G or I⁶ in G, the chord before has its root on D, one fifth away; heard as iii⁶₄ in G, on F♯, four fifths away; heard as V/V in G, no chord is heard before it.",
    "Ranked first, I in G and I⁶ in G, equally likely; second, iii⁶₄ in G; third, V/V in G.",
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "Nothing tells I in G and I⁶ in G apart: they stand alike on every one of these.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("says nothing of the chord before where it is not found", () => {
  const texts = textsOf([lacking("I", []), lacking("vi7", ["E"])]);
  expect(texts.some((text) => text.includes("fifths"))).toBe(false);
});

/**
 * An offer of `figure` in G alike on the notes, the key, the notes of its chord and the chord before, with `bass` in the
 * bass, where G sounds lowest at the start of the beat.
 */
function over(figure: string, bass: string): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["G", "B", "D"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, bars: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: [] },
      { comparison: "order.progression", kind: "progression", before: "D", fifths: 1 },
      { comparison: "order.bass", kind: "bass", lowest: "G", bass },
    ],
  });
}

test("says which bass the readings have where the lowest note at the start of the beat decides", () => {
  const offers = [over("I", "G"), over("I6", "B"), over("I64", "D")];
  expect(textsOf(rankedAs(offers, [1, 2, 2]))).toEqual([
    "On this beat G, B and D sound.",
    "Heard as I in G, I⁶ in G or I⁶₄ in G, all of them are chord tones.",
    "G is the lowest note at the start of the beat; heard as I⁶ in G, the bass is B; heard as I⁶₄ in G, the bass is D.",
    "Ranked first, I in G; second, I⁶ in G and I⁶₄ in G, equally likely.",
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "Nothing tells I⁶ in G and I⁶₄ in G apart: they stand alike on every one of these.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("says where a seventh chord's root sounds only as a passing note, and counts it outside the chord", () => {
  const notes = ["G", "B", "D", "C", "E"];
  const offers = [
    offer("G", "IV43", {
      order: [
        {
          comparison: "order.chord_tones",
          kind: "chord_tones",
          notes,
          outside: ["D"],
          apparent: ["C"],
        },
      ],
    }),
    offer("G", "IV64", {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, outside: ["B", "D", "E"] },
      ],
    }),
  ];
  expect(textsOf(offers).slice(1, 4)).toEqual([
    "Heard as IV⁴₃ in G, D is a note outside the chord; C, the root of the seventh chord, comes after the start of the beat and moves by step on both sides, so the chord is only an apparent seventh chord and its root is heard as a passing or neighbour note.",
    "Heard as IV⁶₄ in G, B, D and E are notes outside the chord.",
    "Ranked first, IV⁴₃ in G; second, IV⁶₄ in G.",
  ]);
});

test("says why a reading comes after another, and why two share a rank, from the document", () => {
  const offers: JointOffer[] = [
    {
      ...keyed("G", "V", -10),
      rank: 1,
      level: [{ offer: 1, better: ["order.key_fit"], worse: ["order.chord_tones"] }],
    },
    {
      ...offer("D", "I", {
        order: [
          { comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside: [] },
        ],
      }),
      rank: 1,
      level: [{ offer: 0, better: ["order.chord_tones"], worse: ["order.key_fit"] }],
    },
    {
      ...keyed("G", "IV6", -10),
      rank: 2,
      behind: [{ offer: 0, better: [], worse: ["order.bass"] }],
    },
  ];
  expect(textsOf(offers).slice(-4)).toEqual([
    "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    "After V in G comes IV⁶ in G: V in G has as its bass the lowest note at the start of the beat.",
    "Neither V in G nor I in D comes first: V in G is in a key that fits the bars heard better, but I in D takes in more of the notes as chord tones.",
    "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("says where the source's rule for a cadence puts the tonic ahead of V", () => {
  const cadence = (figure: string, role: "tonic" | "dominant", outside: string[]): JointOffer =>
    offer("C", figure, {
      order: [
        {
          comparison: "order.chord_tones",
          kind: "chord_tones",
          notes: ["C", "G", "B", "D", "F"],
          outside,
        },
        { comparison: "order.cadence_bass", kind: "cadence_bass", role, key: "C", lowest: "C" },
      ],
    });
  const offers: JointOffer[] = [
    { ...cadence("I", "tonic", ["B", "D", "F"]), rank: 1 },
    {
      ...cadence("V7", "dominant", ["C"]),
      rank: 2,
      behind: [
        {
          offer: 0,
          better: [],
          worse: ["order.bass"],
          rule: "order.cadence_bass",
          overruled: ["order.chord_tones"],
        },
      ],
      ruled: [
        {
          offer: 0,
          better: [],
          worse: ["order.bass"],
          rule: "order.cadence_bass",
          overruled: ["order.chord_tones"],
        },
      ],
    },
  ];
  const texts = textsOf(offers);
  expect(texts).toContain(
    "C, the lowest note at the start of the beat, is the tonic of C major, reached at a cadence while notes of the dominant chord sound above it; those notes are heard as suspensions, so I in C goes ahead of V⁷ in C, though V⁷ in C takes in more of the notes as chord tones.",
  );
  expect(texts).toContain("After I in C comes V⁷ in C, by the rule for the cadence above.");
});
