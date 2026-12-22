import type { Standing } from "../analysisDocument";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { listWords } from "./grammar";
import { noteWords, readingName } from "./explanationNotes";
import { keyWords } from "./keyWords";

/** The comparison of the notes each reading hears as chord tones (`order.chord_tones`). */
const CHORD_TONES = "order.chord_tones";

/** The comparison of how well each reading's key fits the bars heard (`order.key_fit`). */
const KEY_FIT = "order.key_fit";

/** The comparison of the members of each reading's chord that do not sound (`order.complete`). */
const COMPLETE = "order.complete";

/** The comparison of whether each reading's bass is the note sounding lowest at the beat's onset (`order.bass`). */
const BASS = "order.bass";

/** The comparison of how far each reading's root lies from the root of the chord heard before (`order.progression`). */
const PROGRESSION = "order.progression";

/** A source's rule for one situation: at an authentic cadence, the tonic in the bass under V's notes (`order.cadence_bass`). */
const CADENCE_BASS = "order.cadence_bass";

/** What a reading that stands better on each comparison does, said of one reading. */
const BETTER: Record<string, string> = {
  [CHORD_TONES]: "takes in more of the notes as chord tones",
  [KEY_FIT]: "is in a key that fits the bars heard better",
  [COMPLETE]: "has more of its chord's notes sounding",
  [PROGRESSION]: "has its root fewer fifths from the chord before",
  [BASS]: "has as its bass the lowest note at the start of the beat",
};

/** The same, said of several readings. */
const BETTER_PLURAL: Record<string, string> = {
  [CHORD_TONES]: "take in more of the notes as chord tones",
  [KEY_FIT]: "are in a key that fits the bars heard better",
  [COMPLETE]: "have more of their chord's notes sounding",
  [PROGRESSION]: "have their root fewer fifths from the chord before",
  [BASS]: "have as their bass the lowest note at the start of the beat",
};

/**
 * Says why the readings offered come in the order they do. First what each comparison found: the notes sounding on the
 * beat, and for each reading which of them it hears outside its chord, readings alike together; where the readings'
 * keys fit the bars heard differently, which keys fit best, in order; where their chords lack different numbers of
 * notes, which notes each lacks; where their roots lie at different distances from the chord before, how far; where
 * their basses differ in being the lowest note at the beat's onset, which bass the others have; and where a source's
 * rule for the situation decides, that rule. Then the rank of each reading, and why, from the document's account of
 * each reading against the others: a reading comes after another only where it stands at least as well on every
 * comparison and better on one, and readings on which the comparisons disagree share a rank.
 */
export function orderSection(input: ExplanationInput): ExplanationSection | null {
  const standings = input.offers.map((offer) =>
    offer.order?.find((s) => s.comparison === CHORD_TONES),
  );
  const first = standings.find((standing) => standing !== undefined);
  const beat = first?.notes ?? [];
  if (input.offers.length < 2 || beat.length === 0) return null;
  const notes = listWords(beat.map(noteWords));
  const cited = (offers: number[]) =>
    offers.map((offer) => ({ kind: "order" as const, offer, comparison: CHORD_TONES }));
  const every = input.offers.map((_, offer) => offer);
  const opening: Sentence = {
    text: `On this beat ${beat.length === 1 ? `only ${notes} sounds` : `${notes} sound`}.`,
    sources: cited(every),
    notes: [],
  };
  const groups: { outside: string; offers: number[] }[] = [];
  standings.forEach((standing, offer) => {
    const outside = `${(standing?.outside ?? []).join(" ")}|${(standing?.apparent ?? []).join(" ")}`;
    const same = groups.find((group) => group.outside === outside);
    if (same) same.offers.push(offer);
    else groups.push({ outside, offers: [offer] });
  });
  const principle = input.principle?.(CHORD_TONES, "chord_tones");
  const apparent = input.principle?.(CHORD_TONES, "apparent");
  const firstApparent = groups.findIndex(
    (group) => (standings[group.offers[0]!]?.apparent ?? []).length > 0,
  );
  const sentences = groups.map((group, index): Sentence => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    const standing = standings[group.offers[0]!];
    const sources = cited(group.offers);
    return {
      text: `${heardWords(names, standing)}.`,
      sources,
      notes: [],
      // The preference for chord tones is cited at the first group, and the apparent seventh chord at the first group
      // whose seventh chord it finds apparent; where that is the first group, the preference moves to the second.
      why:
        index === firstApparent && apparent
          ? { ...apparent, rule: CHORD_TONES }
          : index === (firstApparent === 0 && apparent ? 1 : 0) && principle
            ? { ...principle, rule: CHORD_TONES }
            : undefined,
    };
  });
  const fits = input.offers.map((offer) => offer.order?.find((s) => s.comparison === KEY_FIT)?.fit);
  const keyed = keySentence(input, fits);
  const missing = input.offers.map(
    (offer) => offer.order?.find((s) => s.comparison === COMPLETE)?.missing ?? [],
  );
  const completed = completeSentence(input, missing);
  const progressions = input.offers.map((offer) =>
    offer.order?.find((s) => s.comparison === PROGRESSION),
  );
  const moved = progressionSentence(input, progressions);
  const basses = input.offers.map((offer) => offer.order?.find((s) => s.comparison === BASS));
  const bassed = bassSentence(input, basses, basses.map(isOnTheBass));
  const cadence = cadenceSentence(input);
  const ranks = input.offers.map((offer, index) => offer.rank ?? index + 1);
  const ranked = rankSentence(input, ranks, cited(every));
  return {
    title: "Why the readings come in this order",
    sentences: [
      opening,
      ...sentences,
      ...(keyed ? [keyed] : []),
      ...(completed ? [completed] : []),
      ...(moved ? [moved] : []),
      ...(bassed ? [bassed] : []),
      ...(cadence ? [cadence] : []),
      ranked,
      ...reasonSentences(input, ranks, cited),
    ],
  };
}

/** The most ranks after the first, and the most shared ranks, whose reasons are given. */
const REASONS = 3;

/**
 * Says why the readings rank as they do: the rule, then for each rank after the first, the reading of the rank before
 * that goes ahead of its first reading and on what, and for each rank that several readings share, on what two of them
 * disagree, or that they stand alike; within a rank the order is the search's. "A reading comes after another only
 * where it stands at least as well on every one of these and better on at least one. After V⁶ in G comes iii⁶₄ in G:
 * V⁶ in G takes in more of the notes as chord tones. Neither IV⁶ in G nor I in D comes first: IV⁶ in G is in a key
 * that fits the bars heard better, but I in D takes in more of the notes as chord tones."
 */
function reasonSentences(
  input: ExplanationInput,
  ranks: number[],
  cited: (offers: number[]) => Sentence["sources"],
): Sentence[] {
  const every = input.offers.map((_, offer) => offer);
  const name = (offer: number) => readingName(input.offers[offer]!.reading);
  const sources = (offers: number[], ids: string[]) =>
    offers.flatMap((offer) =>
      ids.map((comparison) => ({ kind: "order" as const, offer, comparison })),
    );
  const byRank = new Map<number, number[]>();
  ranks.forEach((rank, offer) => byRank.set(rank, [...(byRank.get(rank) ?? []), offer]));
  if (byRank.size < 2 && (byRank.get(ranks[0]!)?.length ?? 0) < 2) return [];
  const rule: Sentence = {
    text: "A reading comes after another only where it stands at least as well on every one of these and better on at least one; where they point different ways, the two share a rank.",
    sources: cited(every),
    notes: [],
  };
  const after: Sentence[] = [];
  for (const [rank, offers] of byRank) {
    if (rank === ranks[0] || after.length === REASONS) continue;
    const offer = offers[0]!;
    const ahead = input.offers[offer]!.behind?.[0];
    if (!ahead) continue;
    const by = ahead.worse;
    const text = ahead.rule
      ? `After ${name(ahead.offer)} comes ${name(offer)}, by the rule for the cadence above.`
      : `After ${name(ahead.offer)} comes ${name(offer)}: ${name(ahead.offer)} ${said(by, BETTER)}.`;
    after.push({ text, sources: sources([offer, ahead.offer], by), notes: [] });
  }
  const shared: Sentence[] = [];
  for (const offers of byRank.values()) {
    if (offers.length < 2 || shared.length === REASONS) continue;
    const level = offers.flatMap((offer) =>
      (input.offers[offer]!.level ?? [])
        .filter((other) => other.offer > offer)
        .map((other) => ({ offer, other })),
    );
    const split = level.find(({ other }) => other.better.length > 0 && other.worse.length > 0);
    if (split) {
      const { offer, other } = split;
      shared.push({
        text: `Neither ${name(offer)} nor ${name(other.offer)} comes first: ${name(offer)} ${said(other.better, BETTER)}, but ${name(other.offer)} ${said(other.worse, BETTER)}.`,
        sources: sources([offer, other.offer], [...other.better, ...other.worse]),
        notes: [],
      });
    } else {
      shared.push({
        text: `Nothing tells ${namesWords(offers.map(name)).replace(/ or ([^,]*)$/, " and $1")} apart: they stand alike on every one of these.`,
        sources: cited(offers),
        notes: [],
      });
    }
  }
  const order: Sentence[] =
    shared.length > 0
      ? [
          {
            text: "Within a rank, readings are listed in the order in which they were found, which says nothing about which is likelier.",
            sources: cited(every),
            notes: [],
          },
        ]
      : [];
  return [rule, ...after, ...shared, ...order];
}

/**
 * Where a source's rule for the situation puts one reading ahead of another, says so: "C, the lowest note at the start
 * of the beat, is the tonic of C major, reached at a cadence while notes of the dominant chord sound above it; those
 * notes are heard as suspensions, so I in C goes ahead of V⁷ in C, though V⁷ in C takes in more of the notes as chord
 * tones."
 */
function cadenceSentence(input: ExplanationInput): Sentence | null {
  const ruled = input.offers.flatMap((offer, index) =>
    (offer.ruled ?? [])
      .filter((against) => against.rule === CADENCE_BASS)
      .map((against) => ({ behind: index, against })),
  );
  if (ruled.length === 0) return null;
  const ahead = ruled[0]!.against.offer;
  const behind = ruled.filter(({ against }) => against.offer === ahead);
  const standing = input.offers[ahead]!.order?.find((s) => s.comparison === CADENCE_BASS);
  const names = behind.map(({ behind }) => readingName(input.offers[behind]!.reading));
  const overruled = [...new Set(behind.flatMap(({ against }) => against.overruled ?? []))];
  const plural = names.length > 1;
  const though = overruled.length
    ? `, though ${listWords(names, "and")} ${said(overruled, plural ? BETTER_PLURAL : BETTER)}`
    : "";
  const lowest = standing?.lowest ? noteWords(standing.lowest) : "the lowest note";
  const key = standing?.key ? keyWords(standing.key) : "its key";
  const principle = input.principle?.(CADENCE_BASS, "cadence_bass");
  return {
    text: `${lowest}, the lowest note at the start of the beat, is the tonic of ${key}, reached at a cadence while notes of the dominant chord sound above it; those notes are heard as suspensions, so ${readingName(input.offers[ahead]!.reading)} goes ahead of ${listWords(names)}${though}.`,
    sources: [ahead, ...behind.map(({ behind }) => behind)].map((offer) => ({
      kind: "order" as const,
      offer,
      comparison: CADENCE_BASS,
    })),
    notes: [],
    why: principle ? { ...principle, rule: CADENCE_BASS } : undefined,
  };
}

/** The phrases of `words` for the comparisons `ids`, joined. */
function said(ids: string[], words: Record<string, string>): string {
  return listWords(ids.map((id) => words[id] ?? id));
}

const ORDINALS = [
  "first",
  "second",
  "third",
  "fourth",
  "fifth",
  "sixth",
  "seventh",
  "eighth",
  "ninth",
  "tenth",
  "eleventh",
  "twelfth",
];

/**
 * Gives the rank of each reading: "Ranked first, V⁴₂ in A; second, V in A and vii°⁶₄ in A, equally likely; third,
 * ii⁶ in A."
 */
function rankSentence(
  input: ExplanationInput,
  ranks: number[],
  sources: Sentence["sources"],
): Sentence {
  const byRank = new Map<number, string[]>();
  ranks.forEach((rank, offer) => {
    const names = byRank.get(rank) ?? [];
    names.push(readingName(input.offers[offer]!.reading));
    byRank.set(rank, names);
  });
  const parts = [...byRank].map(([rank, names], index) => {
    const ordinal = ORDINALS[rank - 1] ?? `number ${rank}`;
    const which = index === 0 ? `Ranked ${ordinal}` : ordinal;
    const shared = names.length > 1 ? ", equally likely" : "";
    return `${which}, ${listWords(names.length > NAMED ? namedAndCounted(names) : names)}${shared}`;
  });
  return { text: `${parts.join("; ")}.`, sources, notes: [] };
}

/** The first few names, then the rest counted: ["I in C", …, "3 other readings"]. */
function namedAndCounted(names: string[]): string[] {
  const rest = names.length - NAMED;
  return [...names.slice(0, NAMED), `${rest} other ${rest === 1 ? "reading" : "readings"}`];
}

/**
 * Where the readings' keys fit the bars heard differently, names the keys of the readings offered from the best fit
 * down: "Taking the notes of each bar heard so far, and letting the key change only where the notes give strong
 * reason, G major fits best, then E minor."
 */
function keySentence(input: ExplanationInput, fits: (number | undefined)[]): Sentence | null {
  const known = fits.filter((fit): fit is number => fit !== undefined);
  if (new Set(known).size < 2) return null;
  const byKey = new Map<string, number>();
  input.offers.forEach((offer, index) => {
    const fit = fits[index];
    if (fit !== undefined && !byKey.has(offer.reading.key)) byKey.set(offer.reading.key, fit);
  });
  const keys = [...byKey].sort((a, b) => b[1] - a[1]).map(([key]) => keyWords(key));
  const order =
    keys.length === 2
      ? `${keys[0]} fits best, then ${keys[1]}`
      : `${keys[0]} fits best, then ${listWords(keys.slice(1))}, in that order`;
  const offers = input.offers.map((_, offer) => offer);
  const principle = input.principle?.(KEY_FIT, "key_fit");
  return {
    text: `Taking the notes of each bar heard so far, and letting the key change only where the notes give strong reason, ${order}.`,
    sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: KEY_FIT })),
    notes: [],
    why: principle ? { ...principle, rule: KEY_FIT } : undefined,
  };
}

/**
 * Where the readings' chords lack different numbers of notes, says which notes of their chord each lacks: "Not every
 * chord sounds complete: heard as vi⁷ in G, the chord's E does not sound."
 */
function completeSentence(input: ExplanationInput, missing: string[][]): Sentence | null {
  if (new Set(missing.map((notes) => notes.length)).size < 2) return null;
  const lacking = missing.flatMap((notes, offer) => (notes.length > 0 ? [offer] : []));
  const groups: { missing: string[]; offers: number[] }[] = [];
  for (const offer of lacking) {
    const key = missing[offer]!.join(" ");
    const same = groups.find((group) => group.missing.join(" ") === key);
    if (same) same.offers.push(offer);
    else groups.push({ missing: missing[offer]!, offers: [offer] });
  }
  const named = groups.slice(0, GROUPS);
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = named.map((group) => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    const notes = listWords(group.missing.map(noteWords));
    return group.missing.length === 1
      ? `heard as ${names}, the chord's ${notes} does not sound`
      : `heard as ${names}, the chord's ${notes} do not sound`;
  });
  const rest =
    others === 0
      ? []
      : [
          `${others} other ${others === 1 ? "reading lacks" : "readings lack"} some of their chord's notes`,
        ];
  const listed = [...clauses, ...rest].join("; ");
  const principle = input.principle?.(COMPLETE, "complete");
  return {
    text: `Not every chord sounds complete: ${listed}.`,
    sources: input.offers.map((_, offer) => ({
      kind: "order" as const,
      offer,
      comparison: COMPLETE,
    })),
    notes: [],
    why: principle ? { ...principle, rule: COMPLETE } : undefined,
  };
}

/**
 * Where the readings' roots lie at different distances from the root of the chord heard just before, counted in
 * fifths, says where the chord before each lies: "Counted in fifths from the root of the chord heard just before:
 * heard as I in G, the chord before has its root on D, one fifth away; heard as vi in G, on F, five fifths away."
 */
function progressionSentence(
  input: ExplanationInput,
  progressions: (Standing | undefined)[],
): Sentence | null {
  const given = progressions.flatMap((standing, offer) => (standing ? [offer] : []));
  if (new Set(given.map((offer) => progressions[offer]!.fifths)).size < 2) return null;
  const groups: { before?: string; fifths?: number; offers: number[] }[] = [];
  for (const offer of given) {
    const { before, fifths } = progressions[offer]!;
    const same = groups.find((group) => group.before === before && group.fifths === fifths);
    if (same) same.offers.push(offer);
    else groups.push({ before, fifths, offers: [offer] });
  }
  groups.sort((a, b) => (a.fifths ?? Infinity) - (b.fifths ?? Infinity));
  const named = groups.slice(0, GROUPS);
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = named.map((group, index) => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    if (group.before === undefined || group.fifths === undefined)
      return `heard as ${names}, no chord is heard before it`;
    const root = noteWords(group.before);
    const where = index === 0 ? `the chord before has its root on ${root}` : `on ${root}`;
    if (group.fifths === 0) return `heard as ${names}, ${where}, the same root`;
    return `heard as ${names}, ${where}, ${fifthsWords(group.fifths)} away`;
  });
  const rest =
    others === 0
      ? []
      : [`${others} other ${others === 1 ? "reading lies" : "readings lie"} further away`];
  const listed = [...clauses, ...rest].join("; ");
  const principle = input.principle?.(PROGRESSION, "progression");
  return {
    text: `Counted in fifths from the root of the chord heard just before: ${listed}.`,
    sources: given.map((offer) => ({ kind: "order" as const, offer, comparison: PROGRESSION })),
    notes: [],
    why: principle ? { ...principle, rule: PROGRESSION } : undefined,
  };
}

const PITCH_CLASSES: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };

/** The pitch class of a note name such as "F#" or "Bb". */
function pitchClass(name: string): number {
  let pc = PITCH_CLASSES[name[0]!] ?? 0;
  for (const sign of name.slice(1)) pc += sign === "#" ? 1 : sign === "x" ? 2 : -1;
  return ((pc % 12) + 12) % 12;
}

/**
 * Whether a reading's bass is the note sounding lowest at the beat's onset, enharmonic notes alike; true where no note
 * sounds there, or where the comparison is not given.
 */
function isOnTheBass(standing: Standing | undefined): boolean {
  if (standing?.lowest === undefined || standing.bass === undefined) return true;
  return pitchClass(standing.lowest) === pitchClass(standing.bass);
}

/**
 * Where the readings differ in whether their bass is the note sounding lowest at the start of the beat, says which
 * bass the others have: "G is the lowest note at the start of the beat; heard as I⁶ in G, the bass is B."
 */
function bassSentence(
  input: ExplanationInput,
  basses: (Standing | undefined)[],
  onBass: boolean[],
): Sentence | null {
  const lowest = basses.map((standing) => standing?.lowest).find((note) => note !== undefined);
  const off = onBass.flatMap((on, offer) => (on ? [] : [offer]));
  if (lowest === undefined || off.length === 0 || off.length === onBass.length) return null;
  const groups: { bass: string; offers: number[] }[] = [];
  for (const offer of off) {
    const bass = basses[offer]?.bass ?? "";
    const same = groups.find((group) => group.bass === bass);
    if (same) same.offers.push(offer);
    else groups.push({ bass, offers: [offer] });
  }
  const named = groups.slice(0, GROUPS);
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = named.map((group) => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    return `heard as ${names}, the bass is ${noteWords(group.bass)}`;
  });
  const rest =
    others === 0
      ? []
      : [`${others} other ${others === 1 ? "reading has" : "readings have"} another bass`];
  const listed = [...clauses, ...rest].join("; ");
  const principle = input.principle?.(BASS, "bass");
  return {
    text: `${noteWords(lowest)} is the lowest note at the start of the beat; ${listed}.`,
    sources: input.offers.map((_, offer) => ({ kind: "order" as const, offer, comparison: BASS })),
    notes: [],
    why: principle ? { ...principle, rule: BASS } : undefined,
  };
}

const NUMBERS = [
  "one",
  "two",
  "three",
  "four",
  "five",
  "six",
  "seven",
  "eight",
  "nine",
  "ten",
  "eleven",
  "twelve",
];

/** "one fifth", "five fifths", "14 fifths". */
function fifthsWords(fifths: number): string {
  const number = NUMBERS[fifths - 1] ?? `${fifths}`;
  return `${number} ${fifths === 1 ? "fifth" : "fifths"}`;
}

/**
 * Says which notes the readings of a group hear outside their chord: "Heard as IV⁶ in G or vi in G, F♯ and D are
 * notes outside the chord", or "Heard as V⁶ in G, all of them are chord tones"; and where the root of their seventh
 * chord sounds only as a passing or neighbour note, that the chord is only an apparent seventh chord, its root a note
 * outside it.
 */
function heardWords(names: string, standing: Standing | undefined): string {
  const outside = standing?.outside ?? [];
  const apparent = standing?.apparent ?? [];
  const heard = `Heard as ${names}`;
  const root = apparent.length
    ? `${listWords(apparent.map(noteWords))}, the root of the seventh chord, comes after the start of the beat and moves by step on both sides, so the chord is only an apparent seventh chord and its root is heard as a passing or neighbour note`
    : "";
  if (outside.length === 0)
    return root ? `${heard}, ${root}` : `${heard}, all of them are chord tones`;
  const notes = listWords(outside.map(noteWords));
  const counted =
    outside.length === 1
      ? `${heard}, ${notes} is a note outside the chord`
      : `${heard}, ${notes} are notes outside the chord`;
  return root ? `${counted}; ${root}` : counted;
}

/** The most groups of readings lacking the same notes named in one sentence; the readings of the rest are counted. */
const GROUPS = 3;

/** The most readings named in one sentence; the rest are counted. */
const NAMED = 5;

/** Names readings as alternatives, the first few by name and the rest by count: "V⁶ in G or iii⁴₃ in G". */
function namesWords(names: string[]): string {
  if (names.length <= NAMED) return listWords(names, "or");
  const rest = names.length - NAMED;
  return `${names.slice(0, NAMED).join(", ")} or ${rest} other ${rest === 1 ? "reading" : "readings"}`;
}
