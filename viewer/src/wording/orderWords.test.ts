import { expect, test } from "vitest";
import type { ChordInKey, JointOffer, Standing } from "../analysisDocument";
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
  expect(textsOf(offers)).toEqual([
    "On this beat F♯, A and D sound.",
    "Heard as V⁶ in G or iii⁴₃ in G, all of them are chord tones.",
    "Heard as iii⁶₄ in G, A is a note outside the chord.",
    "Heard as IV⁶ in G, F♯, A and D are notes outside the chord.",
    "Ranked first, V⁶ in G and iii⁴₃ in G, equally likely; second, iii⁶₄ in G; third, IV⁶ in G.",
    "Readings that share a rank take in as many of these notes, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

test("says that only a part of the beat counts where the beat holds more than one chord", () => {
  const offers = [standing("V6", []), standing("iii64", ["A"])].map((offered) => ({
    ...offered,
    order: offered.order?.map((found) => ({ ...found, is_part: true })),
  }));
  expect(textsOf(offers)[0]).toBe(
    "No one chord accounts for the notes of this beat, so only the part of it in which this moment falls counts here. In that part F♯, A and D sound.",
  );
});

test.each([
  ["the half bar or bar around it", { is_broken: true }],
  ["a part of it struck as a chord of its own", { is_part: true, is_struck: true }],
])("says nothing of the beat where the notes are those of %s", (_, extent) => {
  const offers = [standing("V6", []), standing("iii64", ["A"])].map((offered) => ({
    ...offered,
    order: offered.order?.map((found) => ({ ...found, ...extent })),
  }));
  expect(textsOf(offers)).toEqual(["Ranked first, V⁶ in G; second, iii⁶₄ in G."]);
});

test("tells apart readings that hear different notes outside the chord, ranks them by how many, and counts a long list", () => {
  const many = ["I", "ii", "iii", "IV", "V", "vi"].map((figure) => standing(figure, ["A"]));
  const texts = textsOf([standing("V6", ["D"]), ...many]);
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
function keyed(key: string, figure: string, fit: number, displaces?: string): JointOffer {
  return offer(key, figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside: ["A"] },
      { comparison: "order.key_fit", kind: "key_fit", fit, displaces, segments: [3, 4] },
    ],
  });
}

test("says which keys fit the bars heard best where readings take in as many notes", () => {
  const offers = [
    keyed("G", "V", -10),
    keyed("e", "VII", -14),
    keyed("D", "I", -20),
    keyed("D", "I7", -20),
  ];
  expect(textsOf(offers)).toEqual([
    "On this beat F♯, A and D sound.",
    "Heard as V in G, VII in e, I in D or I⁷ in D, A is a note outside the chord.",
    "Among readings that take in as many notes, those in the key that best fits the music heard so far come first. Taking the notes of each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its beats, and letting the key change only where these give strong reason, G major fits best, then E minor and D major, in that order.",
    "Ranked first, V in G; second, VII in e; third, I in D and I⁷ in D, equally likely.",
    "Readings that share a rank take in as many of these notes, in keys that fit equally well, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

/** An offer of V in `key` that hears `chords` come in around the moment. */
function withChords(key: string, fit: number, chords: ChordInKey[]): JointOffer {
  return offer(key, "V", {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit, segments: [1, 1], chords },
    ],
  });
}

test("says what the chord heard is in each key by its pull to the tonic", () => {
  const notes = ["G", "B", "D"];
  const leadingTone = { leading_tone: "B", member: "third" } as const;
  const offers = [
    withChords("C", -10, [{ notes, figure: "V", place: "pulling", ...leadingTone }]),
    withChords("G", -14, [{ notes, figure: "I", place: "tonic" }]),
    withChords("D", -20, [{ notes, figure: "IV", place: "neutral" }]),
  ];
  expect(textsOf(offers)).toContain(
    "The chord heard here is G–B–D. In C major it is V, whose third, B, is unsettled and pulls to C; in G major it is I, where the pull comes to rest; in D major it is IV, which lacks the leading tone.",
  );
});

test("says what several chords heard are in each key", () => {
  const [em, d7] = [
    ["E", "G", "B"],
    ["D", "F#", "A", "C"],
  ];
  const settled = { leading_tone: "B", member: "fifth" } as const;
  const offers = [
    withChords("C", -10, [
      { notes: em!, figure: "iii", place: "settled", ...settled },
      { notes: d7!, figure: "V7/V", place: "applied" },
    ]),
    withChords("F", -14, [
      { notes: em!, place: "foreign" },
      { notes: d7!, figure: "V7/ii", place: "applied" },
    ]),
    withChords("D", -20, [
      { notes: em!, figure: "ii", place: "neutral" },
      { notes: d7!, figure: "IV", place: "neutral" },
    ]),
  ];
  expect(textsOf(offers)).toContain(
    "The chords heard here are E–G–B and D–F♯–A–C. In C major they are iii, whose fifth, B, is settled and hardly pulls to C, and V⁷/V, which pulls to another chord than the tonic; in F major they are a foreign chord, and V⁷/ii, which pulls to another chord than the tonic; in D major they are ii and IV, which lack the leading tone.",
  );
});

test("says where the music is resolving into a key that comes before one that fits it better", () => {
  const resolving = keyed("C", "V", -14);
  resolving.order![1]!.resolves_before = "G";
  const texts = textsOf([resolving, keyed("G", "I", -10)]);
  expect(texts[2]).toContain("G major fits best.");
  expect(texts[3]).toBe(
    "The music is resolving into C major: of C major and G major, C major is the one whose dominant is next heard to go to its tonic, and the last note that belongs to only one of them belongs to it. So C major comes just before G major, though G major fits the music heard so far better.",
  );
});

test("says where the music last closed in a key that comes before one that fits it better", () => {
  const offers = [keyed("e", "VII", -10, "G"), keyed("G", "V", -10), keyed("D", "I", -20)];
  const texts = textsOf(offers);
  expect(texts[2]).toContain("G major fits best, then D major.");
  expect(texts[3]).toBe(
    "The music last closed in E minor, its dominant moving to its tonic, both in root position, and has kept to the notes of E minor since, so E minor comes just before G major, though G major fits the music heard so far better.",
  );
  expect(texts).toContain("Ranked first, VII in e; second, V in G; third, I in D.");
});

test("says nothing of keys where the notes alone decide", () => {
  const texts = textsOf([standing("V6", []), keyed("e", "VII", -14)]);
  expect(texts.some((text) => text.includes("fits best"))).toBe(false);
});

/** An offer of `figure` in G that takes in G, B and D alike, its chord lacking `missing`. */
function lacking(figure: string, missing: string[]): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["G", "B", "D"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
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
  expect(textsOf(offers)).toEqual([
    "On this beat G, B and D sound.",
    "Heard as I in G, V⁷/IV in G, vi⁷ in G or iii⁶₅ in G, all of them are chord tones.",
    "Among readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first: heard as V⁷/IV in G, the chord's F does not sound; heard as vi⁷ in G, the chord's E does not sound; heard as iii⁶₅ in G, the chord's F♯ does not sound.",
    "Ranked first, I in G; second, V⁷/IV in G, vi⁷ in G and iii⁶₅ in G, equally likely.",
    "Readings that share a rank take in as many of these notes, with as many of their chord's notes sounding, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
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
    "Among readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first: heard as iii in G or I⁷ in G, the chord's F♯ does not sound; heard as vi⁷ in G, the chord's E does not sound; heard as V⁷/IV in G, the chord's F does not sound; 2 other readings lack some of their chord's notes.",
  );
});

/** An offer of `figure` in A alike on the notes, the key and how many of its chord's notes sound. */
function fromTonic(
  figure: string,
  placed_by: string,
  fifths: number,
  is_chromatic?: boolean,
): JointOffer {
  return offer("A", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["C#", "E"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: ["A"] },
      { comparison: "order.near_tonic", kind: "near_tonic", placed_by, is_chromatic, fifths },
    ],
  });
}

test("says how far each chord lies from the tonic, in fifths, where that decides", () => {
  const offers = [
    fromTonic("I6", "A", 0),
    fromTonic("I", "A", 0),
    fromTonic("vi64", "F#", 3),
    fromTonic("iii", "C#", 4),
  ];
  expect(textsOf(offers)).toEqual([
    "On this beat C♯ and E sound.",
    "Heard as I⁶ in A, I in A, vi⁶₄ in A or iii in A, all of them are chord tones.",
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, those whose chord lies fewer fifths from the tonic come first: heard as I⁶ in A or I in A, the root is A, the tonic itself; heard as vi⁶₄ in A, the root is F♯, three fifths away; heard as iii in A, the root is C♯, four fifths away.",
    "Ranked first, I⁶ in A and I in A, equally likely; second, vi⁶₄ in A; third, iii in A.",
    "Readings that share a rank take in as many of these notes, with chords as many fifths from the tonic, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
  const more = [...offers, fromTonic("viio6", "G#", 5), fromTonic("V/ii", "A#", 7, true)];
  expect(textsOf(more)[2]).toContain(
    "the root is C♯, four fifths away; the chords of 2 other readings lie as far or further away.",
  );
});

test("says which note a chord with a note outside the key is counted from", () => {
  const texts = textsOf([fromTonic("I6", "A", 0), fromTonic("V/vi", "E#", 8, true)]);
  expect(texts[2]).toBe(
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, those whose chord lies fewer fifths from the tonic come first, counted from the root, or from the farthest note of a chord that holds a note outside the key: heard as I⁶ in A, the root is A, the tonic itself; heard as V/vi in A, the farthest note is E♯, eight fifths away.",
  );
});

test("says nothing of how far the chords lie where the comparisons before decide", () => {
  const texts = textsOf([lacking("I", []), lacking("vi7", ["E"])]);
  expect(texts.some((text) => text.includes("fifths"))).toBe(false);
});

/** An offer of `figure` in G alike on the notes, the key and how many of its chord's notes sound. */
function positioned(figure: string, is_six_four?: boolean, is_pedal?: boolean): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["D", "G"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: ["B"] },
      { comparison: "order.six_four", kind: "six_four", is_six_four, is_pedal },
    ],
  });
}

test("says that a six-four comes later where that decides", () => {
  const offers = [positioned("V"), positioned("I"), positioned("I64", true)];
  const texts = textsOf(offers);
  expect(texts[2]).toBe(
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, a six-four, a triad over its fifth, comes later: I⁶₄ in G.",
  );
  expect(texts[3]).toBe("Ranked first, V in G and I in G, equally likely; second, I⁶₄ in G.");
});

test("says that a pedal six-four does not come later where another six-four does", () => {
  const texts = textsOf([positioned("IV64", true, true), positioned("I64", true)]);
  expect(texts[2]).toBe(
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, a six-four, a triad over its fifth, comes later: I⁶₄ in G. IV⁶₄ in G does not, since it is a pedal six-four: its bass stays from a triad in root position on the same note.",
  );
  expect(texts[3]).toBe("Ranked first, IV⁶₄ in G; second, I⁶₄ in G.");
  const alike = textsOf([positioned("IV64", true, true), positioned("IV6")]);
  expect(alike.some((text) => text.includes("six-four"))).toBe(false);
});

test("says that a six-three over the fifth degree comes as late as a six-four", () => {
  const iii6 = positioned("iii6");
  iii6.order!.at(-1)!.is_apparent_six_three = true;
  const texts = textsOf([positioned("V"), positioned("I64", true), iii6]);
  expect(texts.slice(2, 4)).toEqual([
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, a six-four, a triad over its fifth, comes later: I⁶₄ in G.",
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, iii⁶ in G comes as late as a six-four.",
  ]);
  const alike = textsOf([positioned("I64", true), iii6]);
  expect(alike.some((text) => text.includes("six-four"))).toBe(false);
});

/** An offer of `figure` in C alike on all but which of D, F and A, the notes left without the passing C, it leaves outside. */
function leaving(figure: string, found: Partial<Standing>): JointOffer {
  return offer("C", figure, {
    order: [
      {
        comparison: "order.chord_tones",
        kind: "chord_tones",
        notes: ["D", "F", "A", "C"],
        outside: ["D"],
      },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: [] },
      { comparison: "order.six_four", kind: "six_four" },
      {
        comparison: "order.essential_notes",
        kind: "essential_notes",
        notes: ["D", "F", "A"],
        ornaments: ["C"],
        ...found,
      },
      { comparison: "order.near_tonic", kind: "near_tonic", placed_by: "D", fifths: 2 },
    ],
  });
}

test("says that a chord that leaves out a note of the triad heard without the passing notes comes later", () => {
  const texts = textsOf([leaving("ii", {}), leaving("IV", { outside: ["D"] })]);
  expect(texts.slice(2)).toEqual([
    "C sounds only as a passing or neighbour note, and the notes left, D, F and A, make up a triad. Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, those that leave one of these three notes outside their chord come later: heard as IV in C, D is outside the chord.",
    "Ranked first, ii in C; second, IV in C.",
  ]);
  const alike = textsOf([leaving("ii", {}), leaving("ii6", {})]);
  expect(alike.some((text) => text.includes("make up a triad"))).toBe(false);
});

test("says why a chord to whose member such a note leans does not come later", () => {
  const stands_for = [{ note: "A", member: "G" }];
  const offers = [
    leaving("V7", { outside: ["A"], stands_for }),
    leaving("IV", { outside: ["D"] }),
    leaving("I", { outside: ["D", "F"] }),
  ];
  const texts = textsOf(offers);
  expect(texts[2]).toContain(
    "come later: heard as IV in C, D is outside the chord; heard as I in C, D and F are outside the chord. Heard as V⁷ in C, A is outside the chord too, but it stands for G, to which it moves by step, so this does not count against the reading.",
  );
  expect(texts[3]).toBe("Ranked first, V⁷ in C; second, IV in C and I in C, equally likely.");
});

/**
 * An offer of `figure` in G alike on the notes, the key, the notes of its chord and its root, with `bass` in the
 * bass, where G sounds lowest at the start of the beat.
 */
function over(figure: string, bass: string): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["G", "B", "D"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
      { comparison: "order.complete", kind: "complete", missing: [] },
      { comparison: "order.near_tonic", kind: "near_tonic", placed_by: "G", fifths: 0 },
      { comparison: "order.bass", kind: "bass", lowest: "G", bass },
    ],
  });
}

test("says which bass the readings have where the lowest note at the start of the beat decides", () => {
  const offers = [over("I", "G"), over("I6", "B"), over("I64", "D")];
  expect(textsOf(offers)).toEqual([
    "On this beat G, B and D sound.",
    "Heard as I in G, I⁶ in G or I⁶₄ in G, all of them are chord tones.",
    "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding and chords as many fifths from the tonic, those whose bass is G, the lowest note at the start of the beat, come first: heard as I⁶ in G, the bass is B; heard as I⁶₄ in G, the bass is D.",
    "Ranked first, I in G; second, I⁶ in G and I⁶₄ in G, equally likely.",
    "Readings that share a rank take in as many of these notes, alike in whether their bass is the lowest note at the start of the beat, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
});

/** An offer of `figure` in G that only the position of its chord tells from others; no bass begins the beat. */
function rooted(figure: string, is_inverted?: boolean): JointOffer {
  return offer("G", figure, {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes: ["B"], outside: [] },
      { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
      { comparison: "order.bass", kind: "bass", bass: is_inverted ? "B" : "G" },
      { comparison: "order.position", kind: "position", is_inverted },
    ],
  });
}

test("says that a chord in root position comes first where only that decides", () => {
  const texts = textsOf([rooted("I"), rooted("I6", true), rooted("iii64", true)]);
  expect(texts.slice(2)).toEqual([
    "Among readings that nothing so far tells apart, a chord in root position, its root in the bass, comes before one in inversion: I in G before I⁶ in G and iii⁶₄ in G.",
    "Ranked first, I in G; second, I⁶ in G and iii⁶₄ in G, equally likely.",
    "Readings that share a rank take in as many of these notes, alike in whether their chord is in root position, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
  ]);
  expect(textsOf([rooted("I"), rooted("vi")]).some((t) => t.includes("root position"))).toBe(false);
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

test("says which strong notes outside the chord do not move on by step", () => {
  const notes = ["C", "G", "Bb", "F", "E", "D"];
  const reading = (figure: string, outside: string[], unconvincing: string[]) =>
    offer("Bb", figure, {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, outside },
        { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
        { comparison: "order.nonchord_tones", kind: "nonchord_tones", outside: unconvincing },
      ],
    });
  const texts = textsOf([reading("V7/V", ["F", "D"], []), reading("vi43", ["C", "E"], ["C"])]);
  expect(texts.slice(-2)).toEqual([
    "Among readings that take in as many notes in the same key, those that leave fewer strong notes outside the chord without a step onward come first: heard as vi⁴₃ in B♭, C sounds at the start of the beat outside the chord and does not move on by step.",
    "Ranked first, V⁷/V in B♭; second, vi⁴₃ in B♭.",
  ]);
});

test("says where the seventh of a chord only decorates the triad", () => {
  const notes = ["A", "C#", "E", "G#"];
  const fit = {
    comparison: "order.key_fit",
    kind: "key_fit",
    fit: -10,
    segments: [1, 1] as [number, number],
  };
  const offers = [
    offer("A", "I", {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, outside: ["G#"] },
        fit,
        { comparison: "order.complete", kind: "complete" },
      ],
    }),
    offer("A", "I7", {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, decorating: ["G#"] },
        fit,
        { comparison: "order.complete", kind: "complete", decorating: ["G#"] },
      ],
    }),
  ];
  expect(textsOf(offers).slice(1)).toEqual([
    "Heard as I in A, G♯ is a note outside the chord.",
    "Heard as I⁷ in A, G♯, the seventh of the chord, only passes by or moves on up by step, so it is heard as a note that decorates the triad.",
    "Ranked first, I in A; second, I⁷ in A.",
  ]);
});

test("says when a chord's seventh and root sound only one after the other", () => {
  const notes = ["C", "E", "A", "G"];
  const heard = (figure: string, found: Partial<Standing>) =>
    offer("C", figure, {
      order: [{ comparison: "order.chord_tones", kind: "chord_tones", notes, ...found }],
    });
  const offers = [
    heard("I", { outside: ["A"] }),
    heard("vi65", { decorating: ["G"], is_apart: true }),
  ];
  expect(textsOf(offers)[2]).toBe(
    "Heard as vi⁶₅ in C, G, the seventh of the chord, never sounds together with its root: a line steps from one to the other, so one of them only decorates a simpler chord.",
  );
});

test("says when a note of a seventh chord does not sound, and counts it like a note outside the chord", () => {
  const notes = ["Bb", "C", "A", "F", "Eb"];
  const heard = (figure: string, found: Partial<Standing>) =>
    offer("Bb", figure, {
      order: [{ comparison: "order.chord_tones", kind: "chord_tones", notes, ...found }],
    });
  const offers = [
    heard("I", { outside: ["C", "A", "Eb"] }),
    heard("I7", { outside: ["C", "Eb"], is_incomplete: true }),
  ];
  expect(textsOf(offers).slice(1)).toEqual([
    "Heard as I in B♭, C, A and E♭ are notes outside the chord.",
    "Heard as I⁷ in B♭, C and E♭ are notes outside the chord; not every note of the seventh chord sounds, which counts against it like one more note outside it.",
    "Ranked first, I in B♭; second, I⁷ in B♭.",
  ]);
  expect(textsOf([heard("V", {}), heard("vi42", { is_incomplete: true })])[2]).toBe(
    "Heard as vi⁴₂ in B♭, all of them are chord tones, but not every note of the seventh chord sounds, which counts against it like one more note outside it.",
  );
});

test("says when the seventh of a chord goes on another way than down by step", () => {
  const notes = ["C", "E", "G", "A"];
  const heard = (figure: string, found: Partial<Standing>) =>
    offer("G", figure, {
      order: [{ comparison: "order.chord_tones", kind: "chord_tones", notes, ...found }],
    });
  const offers = [heard("ii65", { unresolved: ["G"] }), heard("IV", { outside: ["A"] })];
  expect(textsOf(offers).slice(1, 4)).toEqual([
    "Heard as ii⁶₅ in G, all of them are chord tones, but G, the seventh of the chord, does not move down by step, as a seventh almost always does, which counts against it like one more note outside it.",
    "Heard as IV in G, A is a note outside the chord.",
    "Ranked first, ii⁶₅ in G and IV in G, equally likely.",
  ]);
});

test("says which note stands for a member of the chord, and counts neither against the reading", () => {
  const notes = ["C", "E", "A"];
  const heard = (figure: string, found: Partial<Standing>, lacking: Partial<Standing>) =>
    offer("C", figure, {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, ...found },
        { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
        { comparison: "order.complete", kind: "complete", ...lacking },
      ],
    });
  const stands_for = [{ note: "A", member: "G" }];
  const one = heard("I", { outside: ["A"], stands_for }, { missing: ["G"], stands_for });
  const offers = [one, heard("vi6", {}, {})];
  expect(textsOf(offers).slice(1, 4)).toEqual([
    "Heard as I in C, A stands for G, to which it moves by step over the same bass, so it is not counted outside the chord, and G counts as sounding.",
    "Heard as vi⁶ in C, all of them are chord tones.",
    "Ranked first, I in C and vi⁶ in C, equally likely.",
  ]);
  const seven = heard(
    "V7/IV",
    { outside: ["A"], stands_for },
    { missing: ["G", "Bb"], stands_for },
  );
  expect(textsOf([one, seven])[2]).toBe(
    "Among readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first: heard as V⁷/IV in C, the chord's B♭ does not sound.",
  );
});

test("says that the notes of a cadential six-four stand for members that still count as missing", () => {
  const notes = ["G", "C", "E"];
  const heard = (figure: string, found: Partial<Standing>, missing: string[]) =>
    offer("C", figure, {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, ...found },
        { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
        { comparison: "order.complete", kind: "complete", missing },
      ],
    });
  const stands_for = [
    { note: "C", member: "B" },
    { note: "E", member: "D" },
  ];
  const five = heard("V", { outside: ["C", "E"], stands_for }, ["B", "D"]);
  expect(textsOf([heard("I64", {}, []), five]).slice(2)).toEqual([
    "Heard as V in C, C and E stand for B and D, to which they move by step over the same bass, so they are not counted outside the chord.",
    "Among readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first: heard as V in C, the chord's B and D do not sound.",
    "Ranked first, I⁶₄ in C; second, V in C.",
  ]);
});

test("does not say that a strong note never moves on by step where it stands for a member", () => {
  const notes = ["C", "E", "A"];
  const heard = (figure: string, found: Partial<Standing>, unconvincing: string[]) =>
    offer("C", figure, {
      order: [
        { comparison: "order.chord_tones", kind: "chord_tones", notes, ...found },
        { comparison: "order.key_fit", kind: "key_fit", fit: -10, segments: [1, 1] },
        { comparison: "order.nonchord_tones", kind: "nonchord_tones", outside: unconvincing },
      ],
    });
  const stands_for = [{ note: "A", member: "G" }];
  const offers = [heard("vi6", {}, []), heard("I", { outside: ["A"], stands_for }, ["A"])];
  expect(textsOf(offers)[3]).toContain(
    "heard as I in C, A sounds at the start of the beat outside the chord and does not each time move straight on by step.",
  );
});
