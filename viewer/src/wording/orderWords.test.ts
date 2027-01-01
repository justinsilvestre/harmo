import { expect, test } from "vitest";
import type {
  Against,
  AgainstReason,
  ChordInKey,
  JointOffer,
  Standing,
  WholeCost,
} from "../analysisDocument";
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

function textsOf(offers: JointOffer[], places: Partial<ExplanationInput> = {}): string[] {
  const input: ExplanationInput = {
    offers,
    inspected: 0,
    beatOf: () => undefined,
    measureOf: () => undefined,
    ...places,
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
    "Ranked first, V⁶ in G; second, iii⁴₃ in G; third, iii⁶₄ in G; fourth, IV⁶ in G.",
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

test("tells apart readings that hear different notes outside the chord, and counts a long list", () => {
  const many = ["I", "ii", "iii", "IV", "V", "vi"].map((figure) => standing(figure, ["A"]));
  const texts = textsOf([standing("V6", ["D"]), ...many]);
  expect(texts[1]).toBe("Heard as V⁶ in G, D is a note outside the chord.");
  expect(texts[2]).toBe(
    "Heard as I in G, ii in G, iii in G, IV in G, V in G or 1 other reading, A is a note outside the chord.",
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
    "Heard as I⁷ in B♭, C and E♭ are notes outside the chord; not every note of the seventh chord sounds, which counts against it like two more notes outside it.",
    "Ranked first, I in B♭; second, I⁷ in B♭.",
  ]);
  expect(textsOf([heard("V", {}), heard("vi42", { is_incomplete: true })])[2]).toBe(
    "Heard as vi⁴₂ in B♭, all of them are chord tones, but not every note of the seventh chord sounds, which counts against it like two more notes outside it.",
  );
});

/** A reading with what the comparisons found in it, and what it costs to believe. */
function costing(
  [key, figure]: [string, string],
  cost: Partial<WholeCost> & { against?: Against[] },
  found: Standing[],
  rank?: number,
): JointOffer {
  const { against = [], ...given } = cost;
  const { chord = against.reduce((sum, one) => sum + one.amount, 0), key: ofKey = 0 } = given;
  const whole = { chord, key: ofKey, total: chord + ofKey, ...given };
  return offer(key, figure, {
    rank,
    order: [
      { comparison: "order.least_cost", kind: "least_cost", cost: whole, against },
      { comparison: "order.chord_tones", kind: "chord_tones", notes: NOTES, outside: [] },
      ...found,
    ],
  });
}

const NOTE = Math.log(12);

/** One thing against a chord, which counts as often as it has notes, or `times` times. */
function against(about: AgainstReason, notes: string[], times = notes.length || 1): Against {
  return { about, notes, times, amount: times * (about === "steps_on" ? Math.log(4) : NOTE) };
}

/** A chord one step from the tonic of G major. */
const PULLING: Against = {
  about: "steps",
  times: 1,
  amount: Math.log(3),
  in_key: ["G", "pulling"],
};

/** What is said of each reading after the opening and the notes on the beat, before the ranks. */
const toldOf = (offers: JointOffer[]) => {
  const texts = textsOf(offers);
  const from = texts.findIndex((text) => text.startsWith("The notes around the moment count"));
  return texts.slice(from + 1, -1);
};

test("says what speaks against the chord of the first readings and against their keys, and which decides", () => {
  const offers = [
    costing(["G", "V"], { against: [against("around_outside", [], 0.5), PULLING] }, []),
    costing(
      ["G", "viio"],
      {
        against: [
          against("unconvincing", ["D"]),
          against("missing", ["C"]),
          against("bass", []),
          against("around_missing", [], 1),
          PULLING,
        ],
        decided_by: "chord",
      },
      [{ comparison: "order.bass", kind: "bass", lowest: "D", bass: "F#" }],
    ),
  ];
  expect(textsOf(offers).slice(2)).toEqual([
    "Two things can speak against a reading: its chord and its key. Both are given here as amounts, and the reading with the least against it in all comes first.",
    "What speaks against a chord is added up: a note that nothing explains counts 2.5, and so does a note of the chord that doesn't sound. One note can count more than once: here, around the moment, and each time it is struck there. The amounts are rounded, so their sums can differ a little from the totals.",
    "The notes around the moment count on average over this part of the beat, the beat, and the half bar, or the bar where it has two or three beats, since its chord may last as long as any of these.",
    "Against the chord of V in G: around the moment, notes outside it are heard 0.5 times on average (1.2); in G major, the likeliest key, it holds the leading tone, which pulls to the tonic, one step from the tonic chord (1.1). That comes to 2.3. Nothing speaks against its key.",
    "Against the chord of vii° in G: D sounds at the start of the beat outside the chord and does not each time move straight on by step, so it counts once more (2.5); C belongs to the chord but does not sound here (2.5); its bass is F♯, though D is the lowest note at the start of the beat (2.5); around the moment, 1 of its own notes is missing on average (2.5); in G major, the likeliest key, it holds the leading tone, which pulls to the tonic, one step from the tonic chord (1.1). That comes to 11. Nothing speaks against its key.",
    "The chord decides: V in G comes before vii° in G by its chord.",
    "Ranked first, V in G; second, vii° in G.",
  ]);
});

test("says that another chord is heard before and after, and that a low note goes on as the bass", () => {
  const texts = textsOf([
    costing(["G", "V6"], { against: [against("returning", ["G", "B", "D"], 2)] }, []),
    costing(["G", "I6"], { against: [against("bass", [])] }, [
      { comparison: "order.bass", kind: "bass", lowest: "B", bass: "B", beneath: "G" },
    ]),
  ]).join(" ");
  expect(texts).toContain(
    "G, B and D are heard as one chord just before and again just after, so another chord here means a change of chord and a change back (5)",
  );
  expect(texts).toContain(
    "its bass is B, though the chord began on G, a low note that still counts as its bass, since the higher notes after it only fill in the chord (2.5)",
  );
});

test("says that a chord is heard over the bass that sounds before another that the music around it shows", () => {
  const texts = textsOf([
    costing(["G", "V65"], {}, [
      { comparison: "order.bass", kind: "bass", bass: "F#", sounding: "F#" },
    ]),
    costing(["G", "V7"], { against: [against("bass", [])] }, [
      { comparison: "order.bass", kind: "bass", bass: "D", sounding: "F#" },
    ]),
  ]).join(" ");
  expect(texts).toContain(
    "its bass is D, which only the music around the moment shows to be the bass, while F♯ is in the bass now, and the chord can be heard over that note too (2.5)",
  );
});

test("says that the dominant or the tonic goes on over its root in the bass", () => {
  const texts = textsOf([
    costing(["G", "iii6"], { against: [against("over_dominant", ["D", "F#", "A"], 2)] }, []),
    costing(["G", "vi42"], { against: [against("cadence_dominant", ["D", "F#", "A"], 2)] }, []),
    costing(["G", "vi6"], { against: [against("cadence_tonic", ["G"], 2)] }, []),
  ]).join(" ");
  expect(texts).toContain(
    "the dominant, D, F♯ and A, is heard elsewhere over this bass note, its root, so another chord here means a change of chord and a change back (5)",
  );
  expect(texts).toContain(
    "the bass goes on from here to the tonic, as at a cadence, where the dominant, D, F♯ and A, stands over its root, so another chord here means a change of chord and a change back (5)",
  );
  expect(texts).toContain(
    "the dominant has just gone to G in the bass, as at a cadence, where the tonic chord follows, so another chord here means a change of chord and a change back (5)",
  );
});

test("says that a chord is unstable or leaves out an essential note", () => {
  const listed = [against("six_four", []), against("essential_notes", [])];
  const essential = { comparison: "order.essential_notes", kind: "essential_notes" };
  const texts = textsOf([
    costing(["G", "I64"], { against: listed }, [{ ...essential, notes: ["D", "F#", "A"] }]),
    costing(["G", "V"], {}, []),
  ]);
  expect(texts).toContain(
    "Against the chord of I⁶₄ in G: the chord is no more stable than a six-four (2.5); it leaves out a note of D, F♯ and A, the triad left without the passing and neighbour notes, which counts once more (2.5). That comes to 5. Nothing speaks against its key.",
  );
});

test("says that a note that steps on to a note of the chord counts for less", () => {
  const passing = costing(["G", "V"], { against: [against("steps_on", ["G"])] }, []);
  expect(textsOf([passing, costing(["G", "I"], {}, [])])).toContain(
    "Against the chord of V in G: G is outside it but moves on by step to one of its notes, so it counts for less than another note would (1.4). That comes to 1.4. Nothing speaks against its key.",
  );
});

test("tells the ways in which a seventh that only decorates counts as one", () => {
  const reasons = ["decorating", "decorated_triad", "decorating_missing"] as const;
  const seventh = reasons.map((about) => against(about, about === "decorated_triad" ? [] : ["B"]));
  const one = costing(["C", "I7"], { against: seventh }, []);
  one.order![1]!.decorating = ["B"];
  expect(textsOf([one, costing(["C", "I"], {}, [])])).toContain(
    "Against the chord of I⁷ in C: B belongs to the seventh chord but only decorates a simpler one, so it counts as a note outside the chord and as a missing one, and once more since it is the seventh (7.5). That comes to 7.5. Nothing speaks against its key.",
  );
});

test("says that a difference is hidden by the rounding", () => {
  const offers = [
    costing(["C", "I"], { key: 6.31 }, []),
    costing(["c", "i"], { key: 6.33, decided_by: "key" }, []),
  ];
  expect(textsOf(offers)).toContain(
    "The key decides: I in C comes before i in c by its key, by less than the rounded amounts show.",
  );
});

test("does not count a six-four in a recognised use against a reading", () => {
  for (const use of ["is_pedal", "is_cadential"]) {
    const sixFour = costing(["C", "I64"], {}, [
      { comparison: "order.six_four", kind: "six_four", is_six_four: true, [use]: true },
    ]);
    const texts = textsOf([sixFour, costing(["C", "V"], {}, [])]);
    expect(texts).toContain("Nothing speaks against I⁶₄ in C.");
  }
});

test("does not count a member that a note stands for against a reading", () => {
  const stands_for = [{ note: "A", member: "G" }];
  const one = costing(["C", "I"], {}, [
    { comparison: "order.complete", kind: "complete", missing: ["G"], stands_for },
  ]);
  expect(textsOf([one, costing(["C", "V"], {}, [])])).toContain("Nothing speaks against I in C.");
});

test("says what a pedal point and a sixth in place of the fifth count for under a dominant", () => {
  const having = (offered: JointOffer, found: Partial<Standing>) => ({
    ...offered,
    order: offered.order?.map((standing) => ({ ...standing, ...found })),
  });
  const stands_for = [{ note: "C", member: "Bb", is_sixth: true }];
  const texts = textsOf([
    having(standing("V7", ["G"]), { pedal: "G" }),
    having(standing("V65", ["C"]), { stands_for }),
  ]);
  expect(texts).toContain(
    "Heard as V⁷ in G, G is a note outside the chord; G stays in the bass as a pedal point, so it need not move on by step, and it is not the chord's bass.",
  );
  expect(texts).toContain(
    "Heard as V⁶₅ in G, C, a sixth above the root, stands for the fifth, B♭, so it is not counted outside the chord.",
  );
});

test("says what a key counts for, and when the key decides", () => {
  const there = Math.log(0.998 / (0.002 / 23));
  const offers = [
    costing(["C", "IV6"], { chord: 3 }, []),
    costing(["G", "V7"], { against: [against("outside", ["C"])], key: 4, decided_by: "key" }, []),
    costing(
      ["D", "V7"],
      { against: [against("outside", ["C", "G"])], key: there, decided_by: "both" },
      [],
    ),
  ];
  expect(toldOf(offers).slice(-4)).toEqual([
    "Against the chord of V⁷ in G: C is outside it (2.5). That comes to 2.5. Against its key: another fits the music heard better, which comes to 4.",
    "The key decides: IV⁶ in C comes before V⁷ in G by its key, though its chord has more against it.",
    "Against the chord of V⁷ in D: C and G are outside it (5). That comes to 5. Against its key: another fits the music heard so much better that hearing this one takes a change of key, which comes to 9.3.",
    "The chord and the key both speak for IV⁶ in C rather than V⁷ in D.",
  ]);
});

test("says where the key doesn't decide, since the notes state a chord in full", () => {
  const stated = costing(["D", "Ger65"], { chord: 5.5, key: 5.6 }, []);
  const behind = { place: 0, total: 11.1 };
  const one = costing(["Bb", "I"], { chord: 7.5, behind, decided_by: "stated_chord" }, []);
  expect(toldOf([stated, one]).at(-1)).toBe(
    "The key does not decide here: the notes state the chord of Ger⁶₅ in D in full, since it takes in all of them and none of its own is missing. So I in B♭ comes after it, though its key fits better.",
  );
});

test("says that readings with a shared rank are equally likely", () => {
  const texts = textsOf([1, 1, 2].map((rank) => costing(["G", "V"], {}, [], rank)));
  expect(texts).toContain("Ranked first, V in G and V in G, equally likely; second, V in G.");
  expect(texts.at(-1)).toMatch(/^Readings that share a rank have as much against them/);
});

/** A reading in `key`, whose fit to the music heard and the chords heard in it are given. */
function keyed(key: string, fit: number, found: Partial<Standing> = {}): JointOffer {
  return costing([key, "V"], {}, [
    { comparison: "order.key_fit", kind: "key_fit", fit, segments: [3, 4], ...found },
  ]);
}

test("says which keys fit the music heard best", () => {
  expect(textsOf([keyed("G", -10), keyed("e", -14), keyed("D", -20)])).toContain(
    "The less well a key fits the music heard so far, the more this counts against its readings. Taking the notes of each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its beats, and letting the key change only where these give strong reason, of the keys of these readings G major fits best, then E minor and D major, in that order.",
  );
});

test("says nothing of how the keys fit where the readings are in one key", () => {
  const texts = textsOf([keyed("G", -10), keyed("G", -10)]);
  expect(texts.some((text) => text.includes("fits best"))).toBe(false);
});

test("says what the chords heard are in each key by their pull to the tonic", () => {
  const [em, d7] = [
    ["E", "G", "B"],
    ["D", "F#", "A", "C"],
  ];
  const settled = { leading_tone: "B", member: "fifth" } as const;
  const inC: ChordInKey[] = [
    { notes: em!, figure: "iii", place: "settled", ...settled },
    { notes: d7!, figure: "V7/V", place: "applied" },
  ];
  const inD: ChordInKey[] = [
    { notes: em!, figure: "ii", place: "neutral" },
    { notes: d7!, figure: "IV", place: "neutral" },
  ];
  expect(textsOf([keyed("C", -10, { chords: inC }), keyed("D", -20, { chords: inD })])).toContain(
    "The chords counted for the key are E–G–B and D–F♯–A–C. In C major they are iii, whose fifth, B, is settled and hardly pulls to C, and V⁷/V, which pulls to another chord than the tonic; in D major they are ii and IV, which lack the leading tone.",
  );
});

test("says that a minor key's major tonic triad is its tonic with the third raised", () => {
  const notes = ["A", "C#", "E"];
  const major: ChordInKey[] = [{ notes, figure: "I", place: "tonic" }];
  const minor: ChordInKey[] = [{ notes, figure: "I", place: "raised_tonic" }];
  expect(
    textsOf([keyed("a", -10, { chords: minor }), keyed("A", -11, { chords: major })]),
  ).toContain(
    "The chord counted for the key is A–C♯–E. In A minor it is I, the tonic with its third raised, where the pull comes to rest; in A major it is I, where the pull comes to rest.",
  );
});

test.each([
  [
    "is resolving into",
    { resolves_before: "G" },
    "The music is resolving into C major: of C major and G major, C major is the one whose dominant is next heard to go to its tonic, and the last note that belongs to only one of them belongs to it. So C major counts as fitting no less well than G major, though G major fits the music heard so far better.",
  ],
  [
    "last closed in",
    { displaces: "G" },
    "The music last closed in C major, its dominant moving to its tonic, both in root position, and has kept to the notes of C major since, so C major counts as fitting no less well than G major, though G major fits the music heard so far better.",
  ],
  [
    "last closed in with a tonic without its third",
    { displaces: "G", third_before: "E" },
    "The music last closed in C major, its dominant moving to its tonic, both in root position. The tonic came without its third, so the last third heard before it, E, tells that the key is C major. The music has kept to the notes of C major since, so C major counts as fitting no less well than G major, though G major fits the music heard so far better.",
  ],
])(
  "says that a key the music %s counts as fitting no less well than a likelier one",
  (_, found, text) => {
    expect(textsOf([keyed("C", -14, found), keyed("G", -10)])).toContain(text);
  },
);

const CADENCE =
  "The music comes to a cadence in C major at m. 1, beat 3, its dominant moving to its tonic, both in root position.";
const COUNTS = "So nothing counts against C major there.";
const OTHERS =
  "Other keys can name the chord here too, and which of them to hear stays a matter of hearing.";

test.each([
  [
    "a chord of its own",
    {
      by: "cadence" as const,
      arrival: 2,
      from: 1,
      begins: "chord" as const,
      chord: ["F", "A", "C"],
      before: "G",
    },
    `${CADENCE} That lets the chords before it be heard in C major from m. 1, beat 2 on, where F–A–C is the first that belongs to C major and not to G major. ${COUNTS} G major can name the chord here too: whether the music moves to C major or only touches on it stays a matter of hearing.`,
  ],
  [
    "the piece",
    { by: "cadence" as const, arrival: 2, from: 0, begins: "phrase" } as const,
    `${CADENCE} That lets the chords before it be heard in C major from the start of the piece on. ${COUNTS} ${OTHERS}`,
  ],
  [
    "the cadence",
    { by: "cadence" as const, arrival: 2, from: 2, begins: "cadence" } as const,
    `${CADENCE} That lets its tonic be heard in C major. ${COUNTS} ${OTHERS}`,
  ],
  [
    "the chord before one of its own, at a half cadence",
    {
      by: "half_cadence" as const,
      arrival: 2,
      from: 0,
      begins: "chord" as const,
      chord: ["F", "A", "C"],
      turns_at: 1,
      before: "D",
    },
    `The music comes to rest on the dominant of C major at m. 1, beat 3, a half cadence. That lets the chords before it be heard in C major from the one before F–A–C on, at m. 1, beat 1: F–A–C is the first chord that belongs to C major and not to D major. ${COUNTS} ${OTHERS}`,
  ],
  [
    "a chord of its own, where its dominant resolves",
    {
      by: "resolution" as const,
      arrival: 2,
      from: 1,
      begins: "chord" as const,
      chord: ["G", "B", "D", "F"],
      before: "D",
    },
    `The dominant of C major moves to its tonic at m. 1, beat 3, and the music goes on in C major. That lets the chords before it be heard in C major from m. 1, beat 2 on, where G–B–D–F is the first that belongs to C major and not to D major. ${COUNTS} ${OTHERS}`,
  ],
  [
    "the dominant before it, where the tonic tells the mode",
    {
      by: "mode" as const,
      arrival: 2,
      from: 1,
      begins: "chord" as const,
      chord: ["C", "E", "G"],
      turns_at: 2,
      before: "c",
    },
    `The dominant moves to the tonic of C major at m. 1, beat 3, and so shows to which mode it belongs. That lets the dominant before it be heard in C major too. ${COUNTS} ${OTHERS}`,
  ],
  [
    "the chord that leads to its dominant, where that and its tonic are heard first in it",
    {
      by: "dominant" as const,
      arrival: 2,
      from: 0,
      begins: "leading" as const,
      turns_at: 1,
      before: "D",
    },
    `The dominant of C major moves to its tonic at m. 1, beat 3, and C major is the key heard first for both. The chord here leads to that dominant, and C major has it too. ${COUNTS} ${OTHERS}`,
  ],
])("says that the key of a cadence begins with %s", (_, leads_to, text) => {
  const places = {
    timeOf: (slice: number) => slice,
    beatOf: (time: number) => ({ measure: "1", beat: time + 1 }),
  };
  expect(textsOf([keyed("C", -14, { leads_to }), keyed("G", -10)], places)).toContain(text);
});

test("says which dominant and tonic showed the key that a moment keeps", () => {
  const places = {
    timeOf: (slice: number) => slice,
    beatOf: (time: number) => ({ measure: "1", beat: time + 1 }),
  };
  const kept_by = { why: "cadence", tonic: 2 } as const;
  expect(textsOf([keyed("C", -14, { kept_by }), keyed("G", -10)], places)).toContain(
    "This moment was first heard in C major, and later music doesn't change that, because the dominant of C major goes to its tonic at m. 1, beat 3, both in root position. So nothing counts against C major here.",
  );
});

test("says which dominant keeps a moment in the key first heard, where the later key has none", () => {
  const places = {
    timeOf: (slice: number) => slice,
    beatOf: (time: number) => ({ measure: "1", beat: time + 1 }),
  };
  const kept_by = { why: "dominant", dominant: 1, later: "G" } as const;
  expect(textsOf([keyed("C", -14, { kept_by }), keyed("G", -10)], places)).toContain(
    "This moment was first heard in C major, and later music doesn't change that. The music after it fits G major better, but no dominant of G major is heard around this moment, and the dominant of C major is heard at m. 1, beat 2. So nothing counts against C major here.",
  );
});

test("says that the music opens on the tonic of the key, and where its dominant shows it", () => {
  const places = {
    timeOf: (slice: number) => slice,
    beatOf: (time: number) => ({ measure: "1", beat: time + 1 }),
  };
  const kept_by = { why: "opening", tonic: 2 } as const;
  expect(textsOf([keyed("C", -14, { kept_by }), keyed("G", -10)], places)).toContain(
    "The music opens on this chord in root position, and it doesn't go down a fifth from there as a dominant would. The dominant of C major goes to its tonic at m. 1, beat 3. So the chord is heard as the tonic of C major, and nothing counts against C major here.",
  );
});

test("says nothing of other keys where the key of a cadence is the only one offered", () => {
  const leads_to = { by: "cadence" as const, arrival: 2, from: 0, begins: "phrase" } as const;
  const texts = textsOf([keyed("C", -14, { leads_to }), keyed("C", -14, { leads_to })]);
  expect(texts.join(" ")).not.toContain("matter of hearing");
});

/** V⁷ and iii⁶ in B♭ over F, A, E♭ and D, where D comes in place of the C of V⁷, or doesn't (Bach's chorale 59, m. 8). */
function overF(in_place_of_fifth: Standing["in_place_of_fifth"], extent: Partial<Standing> = {}) {
  const notes = ["F", "A", "Eb", "D"];
  const five = offer("Bb", "V7", {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes, outside: ["D"], ...extent },
      { comparison: "order.complete", kind: "complete", missing: ["C"], in_place_of_fifth },
    ],
  });
  const three = offer("Bb", "iii6", {
    order: [
      { comparison: "order.chord_tones", kind: "chord_tones", notes, outside: ["Eb"], ...extent },
      { comparison: "order.complete", kind: "complete", missing: [] },
    ],
  });
  return textsOf([five, three]);
}

const SIXTH = { note: "D", member: "C" };

test("says that a sixth comes in place of the fifth, whose absence does not count", () => {
  expect(overF(SIXTH).slice(1, 4)).toEqual([
    "Heard as V⁷ in B♭, D is a note outside the chord.",
    "Heard as iii⁶ in B♭, E♭ is a note outside the chord.",
    "Heard as V⁷ in B♭, the chord lacks its fifth, C, but D, a sixth above the bass, comes in after the start of the beat in its place. So the missing C does not count against the chord.",
  ]);
  expect(overF(undefined).join(" ")).not.toContain("in its place");
});

test("says so too where the notes counted are those of the half bar", () => {
  expect(overF(SIXTH, { is_broken: true })[0]).toContain(
    "comes in after the start of the half bar or bar around this beat in its place",
  );
});

test("calls the note the fifth raised where it is written so", () => {
  expect(overF({ note: "C#", member: "C" }).join(" ")).toContain(
    "the chord lacks its fifth, C, but C♯, that fifth raised, comes in after the start of the beat in its place.",
  );
});
