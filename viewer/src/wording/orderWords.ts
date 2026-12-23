import type { ChordInKey, Standing } from "../analysisDocument";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { capitalized, listWords } from "./grammar";
import { figureWords, noteWords, readingName } from "./explanationNotes";
import { keyWords } from "./keyWords";

/** The comparison of the notes each reading hears as chord tones (`order.chord_tones`). */
const CHORD_TONES = "order.chord_tones";

/** The comparison of how well each reading's key fits the music heard (`order.key_fit`). */
const KEY_FIT = "order.key_fit";

/** The comparison of the notes outside each reading's chord that are unconvincing as nonchord tones. */
const NONCHORD_TONES = "order.nonchord_tones";

/** The comparison of the members of each reading's chord that do not sound (`order.complete`). */
const COMPLETE = "order.complete";

/** The comparison of whether each reading's chord is a six-four, a triad over its fifth, and no pedal one
 * (`order.six_four`). */
const SIX_FOUR = "order.six_four";

/** The comparison of whether each reading's chord takes in the notes of the beat left without its passing and neighbour notes,
 * where they make up a triad (`order.essential_notes`). */
const ESSENTIAL_NOTES = "order.essential_notes";

/** The comparison of whether each reading's bass is the note sounding lowest at the beat's onset (`order.bass`). */
const BASS = "order.bass";

/** The comparison of whether each reading's chord is in root position (`order.position`). */
const POSITION = "order.position";

/** The comparison of how far each reading's chord lies from the tonic of its key (`order.near_tonic`). */
const NEAR_TONIC = "order.near_tonic";

/**
 * Says why the readings offered come in the order they do: the notes sounding on the beat, and for each reading,
 * in order, which of them it hears outside its chord; readings that hear the same notes outside it share a sentence,
 * at the place of the first of them. Where readings that take in as many notes are in different keys, says which keys fit the music
 * heard best, in order. Where readings that take in as many notes in the same key differ in how many of their chord's
 * notes sound, says which notes of their chord each lacks. Then gives the rank of each reading, readings that the
 * comparisons do not tell apart sharing one, and says that those are equally likely by the comparisons.
 */
export function orderSection(input: ExplanationInput): ExplanationSection | null {
  const standings = input.offers.map((offer) =>
    offer.order?.find((s) => s.comparison === CHORD_TONES),
  );
  const complete = input.offers.map((offer) => offer.order?.find((s) => s.comparison === COMPLETE));
  const first = standings.find((standing) => standing !== undefined);
  const beat = first?.notes ?? [];
  if (input.offers.length < 2 || beat.length === 0) return null;
  const notes = listWords(beat.map(noteWords));
  const cited = (offers: number[]) =>
    offers.map((offer) => ({ kind: "order" as const, offer, comparison: CHORD_TONES }));
  const every = input.offers.map((_, offer) => offer);
  const partial = input.principle?.(CHORD_TONES, "part_of_beat");
  const opening: Sentence = first?.is_part
    ? {
        text: `No one chord accounts for the notes of this beat, so only the part of it in which this moment falls counts here. In that part ${notes} sound.`,
        sources: cited(every),
        notes: [],
        why: partial ? { ...partial, rule: CHORD_TONES } : undefined,
      }
    : {
        text: `On this beat ${beat.length === 1 ? `only ${notes} sounds` : `${notes} sound`}.`,
        sources: cited(every),
        notes: [],
      };
  const groups: { outside: string; offers: number[] }[] = [];
  standings.forEach((standing, offer) => {
    const outside = [standing?.outside, standing?.apparent, standing?.decorating]
      .map((notes) => (notes ?? []).join(" "))
      .concat(standing?.is_apart ? ["apart"] : [])
      .concat(standing?.is_incomplete ? ["incomplete"] : [])
      .concat(standing?.unresolved?.length ? [`unresolved ${standing.unresolved.join(" ")}`] : [])
      .concat((standing?.stands_for ?? []).map(({ note, member }) => `${note} for ${member}`))
      .join("|");
    const same = groups.find((group) => group.outside === outside);
    if (same) same.offers.push(offer);
    else groups.push({ outside, offers: [offer] });
  });
  const principle = input.principle?.(CHORD_TONES, "chord_tones");
  const apparent = input.principle?.(CHORD_TONES, "apparent");
  const decorating = input.principle?.(CHORD_TONES, "decorating");
  const firstApparent = groups.findIndex(
    (group) => (standings[group.offers[0]!]?.apparent ?? []).length > 0,
  );
  const apart = input.principle?.(CHORD_TONES, "apart");
  const isApart = (group: { offers: number[] }) => !!standings[group.offers[0]!]?.is_apart;
  const firstApart = groups.findIndex(isApart);
  const firstDecorating = groups.findIndex(
    (group) => !isApart(group) && (standings[group.offers[0]!]?.decorating ?? []).length > 0,
  );
  const incomplete = input.principle?.(CHORD_TONES, "incomplete");
  const firstIncomplete = groups.findIndex((group) => !!standings[group.offers[0]!]?.is_incomplete);
  const unresolved = input.principle?.(CHORD_TONES, "unresolved");
  const firstUnresolved = groups.findIndex((group) => {
    const standing = standings[group.offers[0]!];
    return !!standing?.unresolved?.length && !standing.apparent?.length;
  });
  const standIn = input.principle?.(CHORD_TONES, "stands_for");
  const firstStandIn = groups.findIndex(
    (group, index) =>
      !!standings[group.offers[0]!]?.stands_for?.length &&
      ![firstApparent, firstDecorating, firstApart, firstIncomplete, firstUnresolved].includes(
        index,
      ),
  );
  const special = (index: number) =>
    index === firstApparent && apparent
      ? apparent
      : index === firstDecorating && decorating
        ? decorating
        : index === firstApart && apart
          ? apart
          : index === firstIncomplete && incomplete
            ? incomplete
            : index === firstUnresolved && unresolved
              ? unresolved
              : index === firstStandIn && standIn
                ? standIn
                : undefined;
  const firstPlain = groups.findIndex((_, index) => !special(index));
  const sentences = groups.map((group, index): Sentence => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    const standing = standings[group.offers[0]!];
    const completeness = complete[group.offers[0]!];
    // Where a note stands for a member, `order.complete` says whether the member counts as sounding.
    const sources = [
      ...cited(group.offers),
      ...(completeness?.stands_for?.length
        ? group.offers.map((offer) => ({ kind: "order" as const, offer, comparison: COMPLETE }))
        : []),
    ];
    return {
      text: `${heardWords(names, standing, completeness)}.`,
      sources,
      notes: [],
      // The preference for chord tones is cited at the first group that needs no other principle; an apparent seventh
      // chord, a seventh that only decorates or goes on another way than down by step, a seventh chord that lacks a note, and a
      // note that stands for a member, at the first group that has one.
      why: special(index)
        ? { ...special(index)!, rule: CHORD_TONES }
        : index === firstPlain && principle
          ? { ...principle, rule: CHORD_TONES }
          : undefined,
    };
  });
  // A note that stands for a member of the chord does not count as outside it. A seventh chord that lacks a note, or whose
  // seventh is unresolved, counts one more note outside it. Of readings that hear as many notes outside their
  // chord, one that lacks a note, or whose seventh only decorates, comes later.
  const count = (offer: number) => {
    const standing = standings[offer];
    const incomplete = standing?.is_incomplete ? 1 : 0;
    const outside =
      (standing?.outside?.length ?? 0) -
      (standing?.stands_for?.length ?? 0) +
      notCounted(standing).length +
      incomplete +
      (standing?.unresolved?.length ?? 0);
    return `${outside}|${(standing?.decorating?.length ?? 0) + incomplete}`;
  };
  // Where each reading's key comes among all keys.
  const keys = input.offers.map((offer) => {
    const standing = keyStanding(offer);
    const place = standing?.key_rank ?? standing?.fit;
    return place === undefined ? undefined : `${place}${isDisplacing(offer) ? " displacing" : ""}`;
  });
  const keyed = keySentences(input, count, keys);
  // A member that a note stands for does not count as missing, where the comparison says so.
  const missing = complete.map((standing) => [
    ...(standing?.missing ?? []).filter(
      (note) => !standing?.stands_for?.some(({ member }) => member === note),
    ),
    ...notCounted(standing),
  ]);
  const unconvincing = input.offers.map(
    (offer) => offer.order?.find((s) => s.comparison === NONCHORD_TONES)?.outside ?? [],
  );
  const convinced = nonchordSentence(input, count, keys, unconvincing);
  // Readings that the key and the nonchord tones do not tell apart.
  const alikeSoFar = keys.map((key, offer) => `${key}|${unconvincing[offer]!.length}`);
  const completed = completeSentence(input, count, alikeSoFar, missing, complete.map(notCounted));
  const sixFours = input.offers.map((offer) => offer.order?.find((s) => s.comparison === SIX_FOUR));
  const isPedal = sixFours.map((standing) => !!standing?.is_pedal);
  // A pedal six-four does not come later, so it counts with the chords that are no six-four.
  const isSixFour = sixFours.map((standing) => !!standing?.is_six_four && !standing.is_pedal);
  const isSixThree = sixFours.map((standing) => !!standing?.is_apparent_six_three);
  const isUnstable = isSixFour.map((is, offer) => is || isSixThree[offer]!);
  const decided = decidedByStability(input, count, alikeSoFar, missing, isUnstable);
  const inverted = sixFourSentence(input, decided, isSixFour, isPedal);
  const sixThrees = sixThreeSentence(input, decided, isSixThree);
  // Readings that neither these nor the position of their chord tells apart.
  const alikeInPosition = alikeSoFar.map((alike, offer) => `${alike}|${isUnstable[offer]}`);
  const essential = input.offers.map((offer) =>
    offer.order?.find((s) => s.comparison === ESSENTIAL_NOTES),
  );
  const leavesOut = essential.map(leavesEssentialNotes);
  const essentials = essentialSentence(
    input,
    count,
    alikeInPosition,
    missing,
    essential,
    leavesOut,
  );
  // Readings that the essential notes of the beat do not tell apart either.
  const alikeInNotes = alikeInPosition.map((alike, offer) => `${alike}|${leavesOut[offer]}`);
  const roots = input.offers.map((offer) => offer.order?.find((s) => s.comparison === NEAR_TONIC));
  const near = nearTonicSentence(input, count, alikeInNotes, missing, roots);
  const basses = input.offers.map((offer) => offer.order?.find((s) => s.comparison === BASS));
  const onBass = basses.map(isOnTheBass);
  const bassed = bassSentence(input, count, alikeInNotes, missing, roots, basses, onBass);
  const isInverted = input.offers.map(
    (offer) => !!offer.order?.find((s) => s.comparison === POSITION)?.is_inverted,
  );
  // Readings that no comparison but the last tells apart.
  const alikeButLast = input.offers.map((_, offer) =>
    [
      count(offer),
      alikeInNotes[offer],
      missing[offer]!.length,
      roots[offer]?.fifths,
      onBass[offer],
    ].join("|"),
  );
  const rooted = positionSentence(input, alikeButLast, isInverted);
  const ranks = ranksOf(input, alikeButLast, isInverted);
  const ranked = rankSentence(input, ranks, cited(every));
  const tied = ranks.some((rank, offer) => offer > 0 && rank === ranks[offer - 1]);
  const alike = [
    "as many of these notes",
    ...(keyed.length > 0 ? ["in keys that fit equally well"] : []),
    ...(convinced
      ? ["with as many strong notes outside the chord that do not move on by step"]
      : []),
    ...(completed ? ["with as many of their chord's notes sounding"] : []),
    ...(inverted ? ["alike in whether their chord is a six-four that comes later"] : []),
    ...(essentials
      ? ["alike in whether they come later for a note of that triad left outside their chord"]
      : []),
    ...(near ? ["with chords as many fifths from the tonic"] : []),
    ...(bassed ? ["alike in whether their bass is the lowest note at the start of the beat"] : []),
    ...(rooted ? ["alike in whether their chord is in root position"] : []),
  ].join(", ");
  const ties: Sentence[] = tied
    ? [
        {
          text: `Readings that share a rank take in ${alike}, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.`,
          sources: cited(every),
          notes: [],
        },
      ]
    : [];
  const sentencesInOrder = [
    opening,
    ...sentences,
    ...keyed,
    ...(convinced ? [convinced] : []),
    ...(completed ? [completed] : []),
    ...(inverted ? [inverted] : []),
    ...(sixThrees ? [sixThrees] : []),
    ...(essentials ? [essentials] : []),
    ...(near ? [near] : []),
    ...(bassed ? [bassed] : []),
    ...(rooted ? [rooted] : []),
    ranked,
    ...ties,
  ];
  // The notes counted are those of the half bar or bar around the beat, or of a part of a beat whose notes one chord could take in,
  // so what is said of the beat's notes would not be true.
  const isNotOfTheBeat = !!first?.is_broken || !!first?.is_struck;
  const told = isNotOfTheBeat
    ? sentencesInOrder.filter(
        (sentence) => ![opening, ...sentences].includes(sentence) && !isAboutTheBeat(sentence),
      )
    : sentencesInOrder;
  return {
    title: "Why the readings come in this order",
    sentences: first?.is_part ? told.map(ofThePart) : told,
  };
}

/** Whether the sentence speaks of the notes of the beat. */
function isAboutTheBeat(sentence: Sentence): boolean {
  return /\b(this|the) beat\b/.test(sentence.text);
}

/** The sentence with the beat's start named as the start of the part of the beat that counts. */
function ofThePart(sentence: Sentence): Sentence {
  return {
    ...sentence,
    text: sentence.text.replaceAll("the start of the beat", "the start of this part of the beat"),
  };
}

/**
 * The rank of each reading offered, from 1, as the document gives it, or else as the comparisons give it: a reading
 * shares the rank of the one before where the comparisons before the last do not tell the two apart (`alikeButLast`)
 * and the chords of both are in root position or both in inversion.
 */
function ranksOf(input: ExplanationInput, alikeButLast: string[], isInverted: boolean[]): number[] {
  let rank = 1;
  return input.offers.map((offer, index) => {
    if (offer.rank !== undefined) return offer.rank;
    const isTied =
      index > 0 &&
      alikeButLast[index] === alikeButLast[index - 1] &&
      isInverted[index] === isInverted[index - 1];
    if (index > 0 && !isTied) rank += 1;
    return rank;
  });
}

/** The members of the reading's chord that sound without counting as chord tones. */
function notCounted(standing: Standing | undefined): string[] {
  return [...(standing?.apparent ?? []), ...(standing?.decorating ?? [])];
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
 * Where readings that take in as many notes are in different keys, says that those in the key that fits the music
 * heard best come first, and names the keys of the readings offered from the best fit down: "Among readings that
 * take in as many notes, those in the key that best fits the music heard so far come first. Taking the notes of
 * each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its
 * beats, and letting the key change only where these give strong reason, G major fits best, then E minor." Then says
 * what the chords around the moment are in those keys (`chordsSentence`). A key in which the music last closed, or into which
 * it is resolving, is left to `displacingSentences`, since it does not come where its fit would put it.
 */
function keySentences(
  input: ExplanationInput,
  count: (offer: number) => string,
  places: (string | undefined)[],
): Sentence[] {
  const decides = input.offers.some((_, offer) =>
    input.offers.some(
      (_, other) =>
        other > offer &&
        count(other) === count(offer) &&
        places[offer] !== undefined &&
        places[other] !== undefined &&
        places[offer] !== places[other],
    ),
  );
  if (!decides) return [];
  const byKey = new Map<string, number>();
  input.offers.forEach((offer) => {
    const fit = offer.order?.find((s) => s.comparison === KEY_FIT)?.fit;
    if (fit !== undefined && !byKey.has(offer.reading.key) && !isDisplacing(offer))
      byKey.set(offer.reading.key, fit);
  });
  if (byKey.size === 0) return displacingSentences(input);
  const keys = [...byKey].sort((a, b) => b[1] - a[1]).map(([key]) => keyWords(key));
  const order =
    keys.length < 3
      ? [`${keys[0]} fits best`, ...keys.slice(1)].join(", then ")
      : `${keys[0]} fits best, then ${listWords(keys.slice(1))}, in that order`;
  const offers = input.offers.map((_, offer) => offer);
  const principle = input.principle?.(KEY_FIT, "key_fit");
  const fitting: Sentence = {
    text: `Among readings that take in as many notes, those in the key that best fits the music heard so far come first. Taking the notes of each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its beats, and letting the key change only where these give strong reason, ${order}.`,
    sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: KEY_FIT })),
    notes: [],
    why: principle ? { ...principle, rule: KEY_FIT } : undefined,
  };
  const chords = chordsSentence(input);
  return [fitting, ...(chords ? [chords] : []), ...displacingSentences(input)];
}

/**
 * Says what the chords that come in around the moment are in each key of the readings offered, by their pull to its tonic:
 * "The chord heard here is G–B–D. In C major it is V, whose third, B, is unsettled and pulls to C; in G major it is I,
 * where the pull comes to rest."
 */
function chordsSentence(input: ExplanationInput): Sentence | null {
  const byKey = new Map<string, ChordInKey[]>();
  input.offers.forEach((offer) => {
    const chords = keyStanding(offer)?.chords ?? [];
    if (chords.length > 0 && !byKey.has(offer.reading.key)) byKey.set(offer.reading.key, chords);
  });
  const [heard] = byKey.values();
  if (heard === undefined) return null;
  const isOne = heard.length === 1;
  const names = heard.map((chord) => chord.notes.map(noteWords).join("–"));
  const places = [...byKey].map(([key, chords]) => {
    // Each phrase holds a comma, so one also comes before "and".
    const words = groupedByPlace(chords)
      .map((alike) => placeWords(alike, key))
      .join(", and ");
    return `in ${keyWords(key)} ${isOne ? "it is" : "they are"} ${words}`;
  });
  const principle = input.principle?.(KEY_FIT, "chords");
  return {
    text: `The ${isOne ? "chord heard here is" : "chords heard here are"} ${listWords(names)}. ${capitalized(places.join("; "))}.`,
    sources: input.offers.map((_, offer) => ({
      kind: "order" as const,
      offer,
      comparison: KEY_FIT,
    })),
    notes: [],
    why: principle ? { ...principle, rule: KEY_FIT } : undefined,
  };
}

/** The chords that say the same of a key together, in the order heard; one that holds the leading tone or is the tonic is by
 * itself. */
function groupedByPlace(chords: ChordInKey[]): ChordInKey[][] {
  const groups: ChordInKey[][] = [];
  for (const chord of chords) {
    const isShared = ["neutral", "applied", "foreign"].includes(chord.place);
    const alike = isShared ? groups.find(([first]) => first!.place === chord.place) : undefined;
    if (alike) alike.push(chord);
    else groups.push([chord]);
  }
  return groups;
}

/** What chords alike are in a key, and what that says for the key: "V, whose third, B, is unsettled and pulls to C", or
 * "ii and IV, which lack the leading tone". */
function placeWords(chords: ChordInKey[], key: string): string {
  const [first] = chords;
  const isOne = chords.length === 1;
  const figures = listWords(chords.map((chord) => figureWords(chord.figure ?? "")));
  const tonic = keyWords(key).split(" ")[0];
  const leadingTone = `${first!.member}, ${noteWords(first!.leading_tone ?? "")}`;
  switch (first!.place) {
    case "tonic":
      return `${figures}, where the pull comes to rest`;
    case "pulling":
      return `${figures}, whose ${leadingTone}, is unsettled and pulls to ${tonic}`;
    case "neutral":
      return `${figures}, which ${isOne ? "lacks" : "lack"} the leading tone`;
    case "settled":
      return `${figures}, whose ${leadingTone}, is settled and hardly pulls to ${tonic}`;
    case "applied":
      return `${figures}, which ${isOne ? "pulls to another chord" : "pull to other chords"} than the tonic`;
    case "foreign":
      return isOne ? "a foreign chord" : `${chords.length} foreign chords`;
  }
}

function keyStanding(offer: ExplanationInput["offers"][number]): Standing | undefined {
  return offer.order?.find((s) => s.comparison === KEY_FIT);
}

/** Whether an offer's key comes just before a closely related key rather than where its fit would put it. */
function isDisplacing(offer: ExplanationInput["offers"][number]): boolean {
  const standing = keyStanding(offer);
  return standing?.displaces !== undefined || standing?.resolves_before !== undefined;
}

/**
 * Where the key of a reading offered comes just before a closely related key that fits the music as a whole better, says
 * why: "The music is resolving into C major: of C major and G major, C major is the one whose dominant is next heard to go
 * to its tonic, and the last note that belongs to only one of them belongs to it. So C major comes just before G major,
 * though G major fits the music heard so far better."
 */
function displacingSentences(input: ExplanationInput): Sentence[] {
  const said = new Map<string, { text: string; about: string; offers: number[] }>();
  input.offers.forEach((offer, index) => {
    const standing = keyStanding(offer);
    const other = standing?.resolves_before ?? standing?.displaces;
    if (other === undefined) return;
    const isResolving = standing?.resolves_before !== undefined;
    const reason = isResolving ? resolvingWords : closedWords;
    const found = said.get(offer.reading.key) ?? {
      text: reason(keyWords(offer.reading.key), keyWords(other)),
      about: isResolving ? "resolving" : "closed",
      offers: [],
    };
    found.offers.push(index);
    said.set(offer.reading.key, found);
  });
  return [...said.values()].map(({ text, about, offers }) => {
    const principle = input.principle?.(KEY_FIT, about);
    return {
      text,
      sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: KEY_FIT })),
      notes: [],
      why: principle ? { ...principle, rule: KEY_FIT } : undefined,
    };
  });
}

function closedWords(key: string, other: string): string {
  return `The music last closed in ${key}, its dominant moving to its tonic, both in root position, and has kept to the notes of ${key} since, so ${key} comes just before ${other}, though ${other} fits the music heard so far better.`;
}

function resolvingWords(key: string, other: string): string {
  return `The music is resolving into ${key}: of ${key} and ${other}, ${key} is the one whose dominant is next heard to go to its tonic, and the last note that belongs to only one of them belongs to it. So ${key} comes just before ${other}, though ${other} fits the music heard so far better.`;
}

/**
 * Where readings that take in as many notes, in keys that fit alike, differ in how many notes outside their chord sound
 * at the start of the beat and do not move on by step, says that those with fewer come first, and which such notes the
 * others leave: "Among readings that take in as many notes in the same key, those that leave fewer strong notes outside
 * the chord without a step onward come first: heard as vi⁴₃ in B♭, C sounds at the start of the beat outside the chord
 * and does not move on by step."
 */
function nonchordSentence(
  input: ExplanationInput,
  count: (offer: number) => string,
  keys: (string | undefined)[],
  unconvincing: string[][],
): Sentence | null {
  const decided = input.offers
    .map((_, offer) => offer)
    .filter((offer) =>
      input.offers.some(
        (_, other) =>
          other !== offer &&
          count(other) === count(offer) &&
          keys[other] === keys[offer] &&
          unconvincing[other]!.length !== unconvincing[offer]!.length,
      ),
    );
  const leaving = decided.filter((offer) => unconvincing[offer]!.length > 0);
  if (leaving.length === 0) return null;
  const groups: { notes: string[]; offers: number[] }[] = [];
  for (const offer of leaving) {
    const key = unconvincing[offer]!.join(" ");
    const same = groups.find((group) => group.notes.join(" ") === key);
    if (same) same.offers.push(offer);
    else groups.push({ notes: unconvincing[offer]!, offers: [offer] });
  }
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = groups.slice(0, GROUPS).map((group) => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    const notes = listWords(group.notes.map(noteWords));
    // A note that stands for a member does move on to it by step, but not each time it sounds, or not at once.
    const standing = group.offers.flatMap(
      (offer) =>
        input.offers[offer]!.order?.find((s) => s.comparison === CHORD_TONES)?.stands_for ?? [],
    );
    const isStandIn = standing.some(({ note }) => note === group.notes[0]);
    return group.notes.length === 1
      ? `heard as ${names}, ${notes} sounds at the start of the beat outside the chord and does not ${isStandIn ? "each time move straight on by step" : "move on by step"}`
      : `heard as ${names}, ${notes} sound at the start of the beat outside the chord and do not all move on by step`;
  });
  const rest =
    others === 0
      ? []
      : [`${others} other ${others === 1 ? "reading leaves" : "readings leave"} such notes`];
  const principle = input.principle?.(NONCHORD_TONES, "nonchord_tones");
  return {
    text: `Among readings that take in as many notes in the same key, those that leave fewer strong notes outside the chord without a step onward come first: ${[...clauses, ...rest].join("; ")}.`,
    sources: decided.map((offer) => ({
      kind: "order" as const,
      offer,
      comparison: NONCHORD_TONES,
    })),
    notes: [],
    why: principle ? { ...principle, rule: NONCHORD_TONES } : undefined,
  };
}

/**
 * Where readings that take in as many notes, in keys that fit alike, differ in how many notes of their chord sound,
 * says that those whose chord sounds complete come first, and which notes of their chord the others lack: "Among
 * readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first:
 * heard as vi⁷ in G, the chord's E does not sound."
 * A member that sounds without counting as a chord tone is said to decorate the chord.
 */
function completeSentence(
  input: ExplanationInput,
  count: (offer: number) => string,
  alikeSoFar: string[],
  missing: string[][],
  decorating: string[][],
): Sentence | null {
  const rivals = (offer: number, other: number) =>
    count(other) === count(offer) && alikeSoFar[other] === alikeSoFar[offer];
  const decided = input.offers
    .map((_, offer) => offer)
    .filter((offer) =>
      input.offers.some(
        (_, other) =>
          other !== offer &&
          rivals(offer, other) &&
          missing[other]!.length !== missing[offer]!.length,
      ),
    );
  const lacking = decided.filter((offer) => missing[offer]!.length > 0);
  if (lacking.length === 0) return null;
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
    const apart = decorating[group.offers[0]!]!;
    const silent = group.missing.filter((note) => !apart.includes(note));
    const parts = [
      ...(silent.length
        ? [`${listWords(silent.map(noteWords))} ${silent.length === 1 ? "does" : "do"} not sound`]
        : []),
      ...(apart.length ? [`${listWords(apart.map(noteWords))} only decorates it`] : []),
    ];
    return `heard as ${names}, the chord's ${parts.join(" and its ")}`;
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
    text: `Among readings that take in as many notes in the same key, those whose chord has more of its notes sounding come first: ${listed}.`,
    sources: decided.map((offer) => ({ kind: "order" as const, offer, comparison: COMPLETE })),
    notes: [],
    why: principle ? { ...principle, rule: COMPLETE } : undefined,
  };
}

/** The readings that take in as many notes in the same key as another, with as many of their chord's notes sounding, and
 * differ from it in whether their chord is one that comes later for its position (`order.six_four`). */
function decidedByStability(
  input: ExplanationInput,
  count: (offer: number) => string,
  alikeSoFar: string[],
  missing: string[][],
  isUnstable: boolean[],
): number[] {
  const isDecided = (offer: number) =>
    input.offers.some(
      (_, other) =>
        isUnstable[other] !== isUnstable[offer] &&
        count(other) === count(offer) &&
        alikeSoFar[other] === alikeSoFar[offer] &&
        missing[other]!.length === missing[offer]!.length,
    );
  return input.offers.map((_, offer) => offer).filter(isDecided);
}

/**
 * Where a six-four comes later among `offers` (`decidedByStability`), says so: "Among readings that take in as many notes in
 * the same key, with as many of their chord's notes sounding, a six-four, a triad over its fifth, comes later: I⁶₄ in G."
 * Of a pedal six-four among them it says why it does not: "IV⁶₄ in G does not, since it is a pedal six-four: its bass
 * stays from a triad in root position on the same note."
 */
function sixFourSentence(
  input: ExplanationInput,
  offers: number[],
  isSixFour: boolean[],
  isPedal: boolean[],
): Sentence | null {
  const later = offers.filter((offer) => isSixFour[offer]);
  if (later.length === 0) return null;
  const namesOf = (listed: number[]) =>
    listed.map((offer) => readingName(input.offers[offer]!.reading));
  const names = namesOf(later);
  const pedals = namesOf(offers.filter((offer) => isPedal[offer]));
  const kept =
    pedals.length === 0
      ? ""
      : ` ${listWords(pedals)} ${pedals.length === 1 ? "does not, since it is a pedal six-four: its" : "do not, since they are pedal six-fours: their"} bass stays from a triad in root position on the same note.`;
  const principle = input.principle?.(SIX_FOUR, "six_four");
  return {
    text: `Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, a six-four, a triad over its fifth, comes later: ${listWords(names.length > NAMED ? namedAndCounted(names) : names)}.${kept}`,
    sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: SIX_FOUR })),
    notes: [],
    why: principle ? { ...principle, rule: SIX_FOUR } : undefined,
  };
}

/** Where a six-three over the fifth degree or the tonic comes later among `offers` (`decidedByStability`), says that it comes
 * as late as a six-four: "Among readings that take in as many notes in the same key, with as
 * many of their chord's notes sounding, iii⁶ in G comes as late as a six-four." */
function sixThreeSentence(
  input: ExplanationInput,
  offers: number[],
  isSixThree: boolean[],
): Sentence | null {
  const later = offers.filter((offer) => isSixThree[offer]);
  if (later.length === 0) return null;
  const names = later.map((offer) => readingName(input.offers[offer]!.reading));
  const principle = input.principle?.(SIX_FOUR, "apparent_six_three");
  return {
    text: `Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, ${listWords(names.length > NAMED ? namedAndCounted(names) : names)} ${later.length === 1 ? "comes" : "come"} as late as a six-four.`,
    sources: later.map((offer) => ({ kind: "order" as const, offer, comparison: SIX_FOUR })),
    notes: [],
    why: principle ? { ...principle, rule: SIX_FOUR } : undefined,
  };
}

/** Whether the reading leaves outside its chord a note of the triad that the beat's essential notes make up, other than one
 * that stands for a member of the chord. */
function leavesEssentialNotes(standing: Standing | undefined): boolean {
  return (standing?.outside?.length ?? 0) > (standing?.stands_for?.length ?? 0);
}

/**
 * Where the notes of the beat left without its passing and neighbour notes make up a triad, and readings that the
 * comparisons before do not tell apart differ in whether their chord leaves one of these notes outside, says that those
 * that do come later: "C sounds only as a passing or neighbour note, and the notes left, D, F and A, make up a triad. Among
 * readings that take in as many notes in the same key, with as many of their chord's notes sounding, those that leave one of
 * these three notes outside their chord come later: heard as IV in C, D is outside the chord." Of a reading among them whose
 * note outside is an appoggiatura or a suspension it says why it does not come later: "Heard as I in C, A is outside the chord
 * too, but it stands for G, to which it moves by step, so this does not count against the reading."
 */
function essentialSentence(
  input: ExplanationInput,
  count: (offer: number) => string,
  alikeSoFar: string[],
  missing: string[][],
  essential: (Standing | undefined)[],
  leavesOut: boolean[],
): Sentence | null {
  const decided = input.offers
    .map((_, offer) => offer)
    .filter((offer) =>
      input.offers.some(
        (_, other) =>
          leavesOut[other] !== leavesOut[offer] &&
          count(other) === count(offer) &&
          alikeSoFar[other] === alikeSoFar[offer] &&
          missing[other]!.length === missing[offer]!.length,
      ),
    );
  const later = decided.filter((offer) => leavesOut[offer]);
  if (later.length === 0) return null;
  const { notes = [], ornaments = [] } = essential[later[0]!]!;
  const outsideOf = (offer: number) => essential[offer]?.outside ?? [];
  const byOutside = (offers: number[]) => {
    const groups: { outside: string[]; offers: number[] }[] = [];
    for (const offer of offers) {
      const key = outsideOf(offer).join(" ");
      const same = groups.find((group) => group.outside.join(" ") === key);
      if (same) same.offers.push(offer);
      else groups.push({ outside: outsideOf(offer), offers: [offer] });
    }
    return groups;
  };
  const namesOf = (offers: number[]) =>
    namesWords(offers.map((offer) => readingName(input.offers[offer]!.reading)));
  const groups = byOutside(later);
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = groups
    .slice(0, GROUPS)
    .map(
      ({ outside, offers }) =>
        `heard as ${namesOf(offers)}, ${listWords(outside.map(noteWords))} ${outside.length === 1 ? "is" : "are"} outside the chord`,
    );
  const rest =
    others === 0
      ? []
      : [
          `${others} other ${others === 1 ? "reading leaves" : "readings leave"} such a note outside`,
        ];
  const leaning = decided.filter((offer) => !leavesOut[offer] && outsideOf(offer).length > 0);
  const byMembers = new Map<string, number[]>();
  for (const offer of leaning) {
    const key = (essential[offer]!.stands_for ?? [])
      .map(({ note, member }) => `${note} for ${member}`)
      .join("|");
    byMembers.set(key, [...(byMembers.get(key) ?? []), offer]);
  }
  const kept = [...byMembers.values()].slice(0, GROUPS).map((offers) => {
    const standIns = essential[offers[0]!]!.stands_for ?? [];
    const stray = listWords(standIns.map(({ note }) => noteWords(note)));
    const members = listWords([...new Set(standIns.map(({ member }) => noteWords(member)))]);
    const clause =
      standIns.length === 1
        ? `${stray} is outside the chord too, but it stands for ${members}, to which it moves by step`
        : `${stray} are outside the chord too, but they stand for ${members}, to which they move by step`;
    return ` Heard as ${namesOf(offers)}, ${clause}, so this does not count against ${offers.length === 1 ? "the reading" : "these readings"}.`;
  });
  const aside =
    ornaments.length === 1
      ? `${noteWords(ornaments[0]!)} sounds only as a passing or neighbour note`
      : `${listWords(ornaments.map(noteWords))} sound only as passing or neighbour notes`;
  const principle = input.principle?.(ESSENTIAL_NOTES, "essential_notes");
  return {
    text: `${aside}, and the notes left, ${listWords(notes.map(noteWords))}, make up a triad. Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, those that leave one of these three notes outside their chord come later: ${[...clauses, ...rest].join("; ")}.${kept.join("")}`,
    sources: decided.map((offer) => ({
      kind: "order" as const,
      offer,
      comparison: ESSENTIAL_NOTES,
    })),
    notes: [],
    why: principle ? { ...principle, rule: ESSENTIAL_NOTES } : undefined,
  };
}

/**
 * Where readings that the comparisons before do not tell apart differ in how far their chord lies from the tonic of
 * their key, counted in fifths from its root, or from its farthest note where it holds a note outside the key, says that
 * those that lie closer come first, and how far each lies: "Among readings that take in as many notes in the same key,
 * with as many of their chord's notes sounding, those whose chord lies fewer fifths from the tonic come first, counted
 * from the root, or from the farthest note of a chord that holds a note outside the key: heard as I⁶ in A, the root is A,
 * the tonic itself; heard as V/vi in A, the farthest note is E♯, eight fifths away."
 */
function nearTonicSentence(
  input: ExplanationInput,
  count: (offer: number) => string,
  alikeSoFar: string[],
  missing: string[][],
  roots: (Standing | undefined)[],
): Sentence | null {
  const rivals = (offer: number, other: number) =>
    count(other) === count(offer) &&
    alikeSoFar[other] === alikeSoFar[offer] &&
    missing[other]!.length === missing[offer]!.length;
  const decided = input.offers
    .map((_, offer) => offer)
    .filter(
      (offer) =>
        roots[offer] !== undefined &&
        input.offers.some(
          (_, other) =>
            other !== offer &&
            roots[other] !== undefined &&
            rivals(offer, other) &&
            roots[other]!.fifths !== roots[offer]!.fifths,
        ),
    );
  if (decided.length === 0) return null;
  const groups: { note: string; isFarthest: boolean; fifths: number; offers: number[] }[] = [];
  for (const offer of decided) {
    const { placed_by: note = "", is_chromatic: isFarthest = false, fifths = 0 } = roots[offer]!;
    const same = groups.find(
      (group) => group.note === note && group.isFarthest === isFarthest && group.fifths === fifths,
    );
    if (same) same.offers.push(offer);
    else groups.push({ note, isFarthest, fifths, offers: [offer] });
  }
  groups.sort((a, b) => a.fifths - b.fifths);
  const others = groups.slice(GROUPS).reduce((sum, group) => sum + group.offers.length, 0);
  const clauses = groups.slice(0, GROUPS).map((group) => {
    const names = namesWords(
      group.offers.map((offer) => readingName(input.offers[offer]!.reading)),
    );
    const where = group.fifths === 0 ? "the tonic itself" : `${fifthsWords(group.fifths)} away`;
    return `heard as ${names}, the ${group.isFarthest ? "farthest note" : "root"} is ${noteWords(group.note)}, ${where}`;
  });
  const rest =
    others === 0
      ? []
      : [
          `the ${others === 1 ? "chord of 1 other reading lies" : `chords of ${others} other readings lie`} as far or further away`,
        ];
  const listed = [...clauses, ...rest].join("; ");
  const counted = groups.some((group) => group.isFarthest)
    ? ", counted from the root, or from the farthest note of a chord that holds a note outside the key"
    : "";
  const principle = input.principle?.(NEAR_TONIC, "near_tonic");
  return {
    text: `Among readings that take in as many notes in the same key, with as many of their chord's notes sounding, those whose chord lies fewer fifths from the tonic come first${counted}: ${listed}.`,
    sources: decided.map((offer) => ({ kind: "order" as const, offer, comparison: NEAR_TONIC })),
    notes: [],
    why: principle ? { ...principle, rule: NEAR_TONIC } : undefined,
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
 * Where readings that the comparisons before do not tell apart differ in whether their bass is the note sounding
 * lowest at the start of the beat, says that those whose bass is that note come first, and which bass the others
 * have: "Among readings that take in as many notes in the same key, with as many of their chord's notes sounding and
 * chords as many fifths from the tonic, those whose bass is G, the lowest note at the start of the beat, come
 * first: heard as I⁶ in G, the bass is B."
 */
function bassSentence(
  input: ExplanationInput,
  count: (offer: number) => string,
  alikeSoFar: string[],
  missing: string[][],
  roots: (Standing | undefined)[],
  basses: (Standing | undefined)[],
  onBass: boolean[],
): Sentence | null {
  const rivals = (offer: number, other: number) =>
    count(other) === count(offer) &&
    alikeSoFar[other] === alikeSoFar[offer] &&
    missing[other]!.length === missing[offer]!.length &&
    roots[other]?.fifths === roots[offer]?.fifths;
  const decided = input.offers
    .map((_, offer) => offer)
    .filter((offer) =>
      input.offers.some(
        (_, other) => other !== offer && rivals(offer, other) && onBass[other] !== onBass[offer],
      ),
    );
  const lowest = decided.map((offer) => basses[offer]?.lowest).find((note) => note !== undefined);
  const off = decided.filter((offer) => !onBass[offer]);
  if (lowest === undefined || off.length === 0) return null;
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
    text: `Among readings that take in as many notes in the same key, with as many of their chord's notes sounding and chords as many fifths from the tonic, those whose bass is ${noteWords(lowest)}, the lowest note at the start of the beat, come first: ${listed}.`,
    sources: decided.map((offer) => ({ kind: "order" as const, offer, comparison: BASS })),
    notes: [],
    why: principle ? { ...principle, rule: BASS } : undefined,
  };
}

/**
 * Where readings that no comparison before tells apart differ in whether their chord is in root position, says that
 * those in root position come first: "Among readings that nothing so far tells apart, a chord in root position, its root
 * in the bass, comes before one in inversion: I in G before I⁶ in G."
 */
function positionSentence(
  input: ExplanationInput,
  alikeButLast: string[],
  isInverted: boolean[],
): Sentence | null {
  const groups = new Map<string, number[]>();
  alikeButLast.forEach((alike, offer) => {
    groups.set(alike, [...(groups.get(alike) ?? []), offer]);
  });
  const decided = [...groups.values()].filter(
    (offers) => new Set(offers.map((offer) => isInverted[offer])).size > 1,
  );
  if (decided.length === 0) return null;
  const named = (offers: number[]) => {
    const names = offers.map((offer) => readingName(input.offers[offer]!.reading));
    return listWords(names.length > NAMED ? namedAndCounted(names) : names);
  };
  const clauses = decided.slice(0, GROUPS).map((offers) => {
    const first = offers.filter((offer) => !isInverted[offer]);
    const later = offers.filter((offer) => isInverted[offer]);
    return `${named(first)} before ${named(later)}`;
  });
  const others = decided.length > GROUPS ? ["and so with the other readings"] : [];
  const principle = input.principle?.(POSITION, "position");
  return {
    text: `Among readings that nothing so far tells apart, a chord in root position, its root in the bass, comes before one in inversion: ${[...clauses, ...others].join("; ")}.`,
    sources: decided
      .flat()
      .map((offer) => ({ kind: "order" as const, offer, comparison: POSITION })),
    notes: [],
    why: principle ? { ...principle, rule: POSITION } : undefined,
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
 * notes outside the chord", or "Heard as V⁶ in G, all of them are chord tones"; and where the root or the seventh
 * of their seventh chord only decorates it, that the chord is only an apparent seventh chord, and that note one outside
 * it; and where a note of their seventh chord does not sound, or its seventh goes on another way than down by step, that
 * this counts as one more note outside it. Of a note that stands for a member of their chord it says so, and whether that
 * member counts as sounding (`completeness`, what `order.complete` found): "Heard as I in C, A stands for G, to which it
 * moves by step over the same bass, so it is not counted outside the chord, and G counts as sounding".
 */
function heardWords(
  names: string,
  standing: Standing | undefined,
  completeness: Standing | undefined,
): string {
  const standIns = standing?.stands_for ?? [];
  const outside = (standing?.outside ?? []).filter(
    (note) => !standIns.some((standIn) => standIn.note === note),
  );
  const apparent = standing?.apparent ?? [];
  const heard = `Heard as ${names}`;
  const decorating = standing?.decorating ?? [];
  const againstIt = "which counts against it like one more note outside it";
  const unresolved = standing?.unresolved?.length
    ? `${listWords(standing.unresolved.map(noteWords))}, the seventh of the chord, does not move down by step, as a seventh almost always does, ${againstIt}`
    : "";
  const only = apparent.length
    ? `${listWords(apparent.map(noteWords))}, the root of the seventh chord, comes after the start of the beat and moves by step on both sides, so the chord is only an apparent seventh chord and its root is heard as a passing or neighbour note`
    : decorating.length && standing?.is_apart
      ? `${listWords(decorating.map(noteWords))}, the seventh of the chord, never sounds together with its root: a line steps from one to the other, so one of them only decorates a simpler chord`
      : decorating.length
        ? `${listWords(decorating.map(noteWords))}, the seventh of the chord, only passes by or moves on up by step, so it is heard as a note that decorates the triad`
        : standing?.is_incomplete
          ? `not every note of the seventh chord sounds, ${againstIt}`
          : "";
  const delaying = standIns.length ? standInWords(standIns, completeness) : "";
  const root = [delaying, only, unresolved].filter((words) => words !== "").join("; ");
  if (
    outside.length === 0 &&
    root !== "" &&
    standIns.length === 0 &&
    notCounted(standing).length === 0
  )
    return `${heard}, all of them are chord tones, but ${root}`;
  if (outside.length === 0)
    return root ? `${heard}, ${root}` : `${heard}, all of them are chord tones`;
  const notes = listWords(outside.map(noteWords));
  const counted =
    outside.length === 1
      ? `${heard}, ${notes} is a note outside the chord`
      : `${heard}, ${notes} are notes outside the chord`;
  return root ? `${counted}; ${root}` : counted;
}

/** Says which notes stand for which members of the chord, and that a member so delayed counts as sounding, if it does. */
function standInWords(
  standIns: { note: string; member: string }[],
  completeness: Standing | undefined,
): string {
  const notes = listWords(standIns.map(({ note }) => noteWords(note)));
  const members = listWords([...new Set(standIns.map(({ member }) => noteWords(member)))]);
  if (standIns.length > 1)
    return `${notes} stand for ${members}, to which they move by step over the same bass, so they are not counted outside the chord`;
  const sounding = completeness?.stands_for?.length ? `, and ${members} counts as sounding` : "";
  return `${notes} stands for ${members}, to which it moves by step over the same bass, so it is not counted outside the chord${sounding}`;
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
