import type { ArrivalAhead, ChordInKey, KeptBy, Standing, WholeCost } from "../analysisDocument";
import { againstWords, decimal } from "./againstWords";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { capitalized, listWords } from "./grammar";
import { figureWords, noteWords, onsetsWords, readingName } from "./explanationNotes";
import { keyWords } from "./keyWords";

/** The comparison of the notes each reading hears as chord tones (`order.chord_tones`). */
const CHORD_TONES = "order.chord_tones";

/** The comparison of how well each reading's key fits the music heard (`order.key_fit`). */
const KEY_FIT = "order.key_fit";

/** The comparison of the members of each reading's chord that do not sound (`order.complete`). */
const COMPLETE = "order.complete";

/** The comparison of all that speaks against each reading, added up (`order.least_cost`). */
const LEAST_COST = "order.least_cost";

/**
 * Says why the readings offered come in the order they do: the notes sounding on the beat, and for each reading,
 * in order, which of them it hears outside its chord; readings that hear the same notes outside it share a sentence,
 * at the place of the first of them. Then that whatever speaks against a reading is added up, which keys fit the music heard best,
 * and what else speaks against the first few readings and what it all comes to. Then gives the rank of each reading, readings that the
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
      .concat(standing?.pedal ? [`pedal ${standing.pedal}`] : [])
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
  const isSixth = (group: { offers: number[] }) =>
    !!standings[group.offers[0]!]?.stands_for?.some((standIn) => standIn.is_sixth);
  const standIn = input.principle?.(CHORD_TONES, "stands_for");
  const firstStandIn = groups.findIndex(
    (group, index) =>
      !!standings[group.offers[0]!]?.stands_for?.length &&
      !isSixth(group) &&
      ![firstApparent, firstDecorating, firstApart, firstIncomplete, firstUnresolved].includes(
        index,
      ),
  );
  const sixth = input.principle?.(CHORD_TONES, "substituted_sixth");
  const firstSixth = groups.findIndex(isSixth);
  const pedal = input.principle?.(CHORD_TONES, "pedal");
  const firstPedal = groups.findIndex((group) => !!standings[group.offers[0]!]?.pedal);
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
              : index === firstPedal && pedal
                ? pedal
                : index === firstSixth && sixth
                  ? sixth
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
  const ranks = ranksOf(input);
  const ranked = rankSentence(input, ranks, cited(every));
  const isTied = ranks.some((rank, offer) => offer > 0 && rank === ranks[offer - 1]);
  const ties: Sentence[] = isTied
    ? [
        {
          text: "Readings that share a rank have as much against them, of the same kinds, so by these preferences they are equally likely; within a rank they are listed in the order in which they were found, which says nothing about which is likelier.",
          sources: cited(every),
          notes: [],
        },
      ]
    : [];
  const sentencesInOrder = [
    opening,
    ...sentences,
    ...inPlaceOfFifthSentences(input),
    ...costSentences(input),
    ranked,
    ...ties,
  ];
  // The notes counted are those of the half bar or bar around the beat, or of a part of a beat whose notes one chord could take in,
  // so what is said of the beat's notes would not be true.
  const isNotOfTheBeat = !!first?.is_broken || !!first?.is_struck;
  const told = isNotOfTheBeat
    ? sentencesInOrder.filter((sentence) => ![opening, ...sentences].includes(sentence))
    : sentencesInOrder;
  const stretch = first?.is_broken
    ? "the half bar or bar around this beat"
    : "this part of the beat";
  const isBeat = !first?.is_broken && !first?.is_part;
  return {
    title: "Why the readings come in this order",
    sentences: isBeat ? told : told.map((sentence) => startingAt(sentence, stretch)),
  };
}

/**
 * Says of the readings whose chord lacks its fifth, but has a sixth above the bass come in where the fifth would be, that the fifth
 * does not count as missing: "Heard as V⁷ in B♭, the chord lacks its fifth, C, but D, a sixth above the bass, comes in after the start of
 * the beat in its place. So the missing C does not count against the chord." Readings with the same two notes share a sentence.
 */
function inPlaceOfFifthSentences(input: ExplanationInput): Sentence[] {
  const groups = new Map<string, { note: string; member: string; offers: number[] }>();
  input.offers.forEach((offer, index) => {
    const sixth = found(offer, COMPLETE)?.in_place_of_fifth;
    if (sixth === undefined) return;
    const key = `${sixth.note} ${sixth.member}`;
    const group = groups.get(key) ?? { ...sixth, offers: [] };
    group.offers.push(index);
    groups.set(key, group);
  });
  const principle = input.principle?.(COMPLETE, "in_place_of_fifth");
  return [...groups.values()].map(({ note, member, offers }, index) => {
    const names = namesWords(offers.map((offer) => readingName(input.offers[offer]!.reading)));
    const [sixth, fifth] = [noteWords(note), noteWords(member)];
    // The sixth is told by its sound; written on the same letter as the fifth, it is the fifth raised, as C♯ over F.
    const isRaised = note[0] === member[0];
    return {
      text: `Heard as ${names}, the chord lacks its fifth, ${fifth}, but ${sixth}, ${isRaised ? "that fifth raised" : "a sixth above the bass"}, comes in after the start of the beat in its place. So the missing ${fifth} does not count against the chord.`,
      sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: COMPLETE })),
      notes: [],
      why: index === 0 && principle ? { ...principle, rule: COMPLETE } : undefined,
    };
  });
}

/** What a change of key counts against a reading in the key model: ln(.998 ÷ (.002 ÷ 23)) (`order::cost::margin`). */
const CHANGE_OF_KEY = Math.log(0.998 / (0.002 / 23));

/**
 * Says that what speaks against a reading's chord and against its key is added up; how the keys of the readings fit the music
 * heard; and for the first few readings, what speaks against each, its chord and its key apart, and which of the two puts it
 * after the reading ranked first.
 */
function costSentences(input: ExplanationInput): Sentence[] {
  if (!input.offers.some((offer) => found(offer, LEAST_COST)?.cost !== undefined)) return [];
  const every = input.offers.map((_, offer) => offer);
  const cited = (offers: number[], comparison: string) =>
    offers.map((offer) => ({ kind: "order" as const, offer, comparison }));
  const because = (about: string): Sentence["why"] => {
    const principle = input.principle?.(LEAST_COST, about);
    return principle ? { ...principle, rule: LEAST_COST } : undefined;
  };
  const opening: Sentence[] = [
    {
      text: "Two things can speak against a reading: its chord and its key. Both are given here as amounts, and the reading with the least against it in all comes first.",
      sources: cited(every, LEAST_COST),
      notes: [],
      why: because("two_questions"),
    },
    {
      text: `What speaks against a chord is added up: a note that nothing explains counts ${decimal(Math.log(12))}, and so does a note of the chord that doesn't sound. One note can count more than once: here, around the moment, and each time it is struck there. The amounts are rounded, so their sums can differ a little from the totals.`,
      sources: cited(every, LEAST_COST),
      notes: [],
      why: because("least_cost"),
    },
    {
      text: "The notes around the moment count on average over this part of the beat, the beat, and the half bar, or the bar where it has two or three beats, since its chord may last as long as any of these.",
      sources: cited(every, LEAST_COST),
      notes: [],
    },
  ];
  const first = found(input.offers[0]!, LEAST_COST)?.cost;
  let isKeyExplained = false;
  const told = every.slice(0, TOLD).flatMap((offer): Sentence[] => {
    const { order } = input.offers[offer]!;
    const cost = found(input.offers[offer]!, LEAST_COST)?.cost;
    if (order === undefined || cost === undefined) return [];
    const amounts: Sentence = {
      text: amountWords(input.offers[offer]!, cost),
      sources: order.map((s) => cited([offer], s.comparison)[0]!),
      notes: [],
    };
    const decision = first && offer > 0 ? decisionWords(input, offer, cost, first) : undefined;
    if (decision === undefined) return [amounts];
    // The key's part between two chords is explained once; between two keys for one chord there is nothing to explain.
    const isBetweenChords =
      cost.behind !== undefined ||
      (cost.decided_by === "key" && Math.abs(cost.chord - first!.chord) > EVEN);
    const why = isBetweenChords && !isKeyExplained ? because("key_decides") : undefined;
    isKeyExplained ||= isBetweenChords;
    return [amounts, { text: decision, sources: cited([0, offer], LEAST_COST), notes: [], why }];
  });
  return [...opening, ...keySentences(input), ...told];
}

/** Amounts closer than this are the same. */
const EVEN = 1e-6;

/** What speaks against a reading's chord and against its key: "Against the chord of I in B♭: G♯ …. That comes to 7.5. Against
 * its key: nothing." */
function amountWords(offer: Offer, cost: WholeCost): string {
  const name = readingName(offer.reading);
  if (cost.total <= EVEN) return `Nothing speaks against ${name}.`;
  const chord = againstWords(offer.order ?? []);
  const ofChord =
    cost.chord <= EVEN
      ? `Nothing speaks against the chord of ${name}.`
      : `Against the chord of ${name}: ${chord.join("; ")}. That comes to ${decimal(cost.chord)}.`;
  const ofKey =
    cost.key <= EVEN
      ? "Nothing speaks against its key."
      : cost.key < 0.05
        ? "Almost nothing speaks against its key."
        : cost.key > CHANGE_OF_KEY - EVEN
          ? `Against its key: another fits the music heard so much better that hearing this one takes a change of key, which comes to ${decimal(cost.key)}.`
          : `Against its key: another fits the music heard better, which comes to ${decimal(cost.key)}.`;
  return `${ofChord} ${ofKey}`;
}

/** Which of the two, the chord or the key, puts a reading after the one ranked first, or after one whose chord the notes state in
 * full. */
function decisionWords(
  input: ExplanationInput,
  offer: number,
  cost: WholeCost,
  first: WholeCost,
): string | undefined {
  const name = readingName(input.offers[offer]!.reading);
  const stated = cost.behind && input.offers[cost.behind.place];
  if (stated)
    return `The key does not decide here: the notes state the chord of ${readingName(stated.reading)} in full, since it takes in all of them and none of its own is missing. So ${name} comes after it, though its key fits better.`;
  const leading = readingName(input.offers[0]!.reading);
  const isHidden = (one: number, other: number) => decimal(one) === decimal(other);
  const hidden = ", by less than the rounded amounts show";
  switch (cost.decided_by) {
    case "chord":
      return cost.key < first.key - EVEN
        ? `The chord decides: ${leading} comes before ${name} by its chord, though its key fits less well.`
        : `The chord decides: ${leading} comes before ${name} by its chord${isHidden(cost.chord, first.chord) ? hidden : ""}.`;
    case "key":
      return cost.chord < first.chord - EVEN
        ? `The key decides: ${leading} comes before ${name} by its key, though its chord has more against it.`
        : `The key decides: ${leading} comes before ${name} by its key${isHidden(cost.key, first.key) ? hidden : ""}.`;
    case "both":
      return `The chord and the key both speak for ${leading} rather than ${name}.`;
    default:
      return undefined;
  }
}

/** How many of the readings are told what speaks against them. */
const TOLD = 3;

type Offer = ExplanationInput["offers"][number];

/** What a comparison found in a reading. */
function found(offer: Offer, comparison: string): Standing | undefined {
  return offer.order?.find((standing) => standing.comparison === comparison);
}

/** The sentence with the beat's start named as the start of the stretch whose notes count. */
function startingAt(sentence: Sentence, stretch: string): Sentence {
  return {
    ...sentence,
    text: sentence.text.replaceAll("the start of the beat", `the start of ${stretch}`),
  };
}

/** The rank of each reading offered, from 1, as the document gives it, or else its place in the list. */
function ranksOf(input: ExplanationInput): number[] {
  return input.offers.map((offer, index) => offer.rank ?? index + 1);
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
 * Where the readings are in different keys, names the keys from the best fit to the music heard down: "Taking the notes of
 * each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its
 * beats, and letting the key change only where these give strong reason, G major fits best, then E minor." Then says
 * what the chords around the moment are in those keys (`chordsSentence`). The key of a cadence to which the moment leads, and one in
 * which the music last closed or into which it is resolving, is left to `displacingSentences`, since it does not count as its fit would have it.
 */
function keySentences(input: ExplanationInput): Sentence[] {
  if (new Set(input.offers.map((offer) => offer.reading.key)).size < 2) return [];
  const byKey = new Map<string, number>();
  input.offers.forEach((offer) => {
    const fit = keyStanding(offer)?.fit;
    if (fit !== undefined && !byKey.has(offer.reading.key) && !isDisplacing(offer))
      byKey.set(offer.reading.key, fit);
  });
  if (byKey.size === 0) return displacingSentences(input);
  const keys = [...byKey].sort((a, b) => b[1] - a[1]).map(([key]) => keyWords(key));
  const best = `of the keys of these readings ${keys[0]} fits best`;
  const order =
    keys.length < 3
      ? [best, ...keys.slice(1)].join(", then ")
      : `${best}, then ${listWords(keys.slice(1))}, in that order`;
  const principle = input.principle?.(KEY_FIT, "key_fit");
  const fitting: Sentence = {
    text: `The less well a key fits the music heard so far, the more this counts against its readings. Taking the notes of each half bar heard so far (each bar where the bar has two or three beats) and the chords that come in on its beats, and letting the key change only where these give strong reason, ${order}.`,
    sources: input.offers.map((_, offer) => ({
      kind: "order" as const,
      offer,
      comparison: KEY_FIT,
    })),
    notes: [],
    why: principle ? { ...principle, rule: KEY_FIT } : undefined,
  };
  const chords = chordsSentence(input);
  return [fitting, ...(chords ? [chords] : []), ...displacingSentences(input)];
}

/**
 * Says what the chords that come in around the moment are in each key of the readings offered, by their pull to its tonic:
 * "The chord counted for the key is G–B–D, which comes in at m. 5, beat 1. In C major it is V, whose third, B, is unsettled and pulls to C; in G major it is I,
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
  const named = heard.map((chord) => {
    const time = chord.slice === undefined ? undefined : input.timeOf?.(chord.slice);
    const at = time === undefined ? "" : onsetsWords(input, [time], true);
    return `${chord.notes.map(noteWords).join("–")}${at ? ` at ${at}` : ""}`;
  });
  const places = [...byKey].map(([key, chords]) => {
    // Each phrase holds a comma, so one also comes before "and".
    const words = groupedByPlace(chords)
      .map((alike) => placeWords(alike, key))
      .join(", and ");
    return `in ${keyWords(key)} ${isOne ? "it is" : "they are"} ${words}`;
  });
  const principle = input.principle?.(KEY_FIT, "chords");
  return {
    text: `The ${isOne ? "chord counted for the key is" : "chords counted for the key are"} ${listWords(named)}. ${capitalized(places.join("; "))}.`,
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
    case "raised_tonic":
      return `${figures}, the tonic with its third raised, where the pull comes to rest`;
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

/** Whether an offer's key comes before another for a reason of its own rather than where its fit would put it. */
function isDisplacing(offer: ExplanationInput["offers"][number]): boolean {
  return displacing(offer) !== undefined;
}

/** Why the key of a reading comes before others that fit the music better: the `about` of the principle, and the words. */
interface Displacing {
  about: string;
  words: (input: ExplanationInput) => string;
}

/** The `about` of the principle by which each kind of arrival lets its key be heard before it. */
const arrivalPrinciples: Record<ArrivalAhead["by"], string> = {
  cadence: "cadence",
  half_cadence: "dominant",
  resolution: "dominant",
  mode: "mode",
  dominant: "leading",
};

function displacing(offer: ExplanationInput["offers"][number]): Displacing | undefined {
  const standing = keyStanding(offer);
  const { kept_by, leads_to, resolves_before, displaces, third_before } = standing ?? {};
  const key = keyWords(offer.reading.key);
  if (kept_by !== undefined)
    return { about: "kept", words: (input) => keptWords(input, key, kept_by) };
  if (leads_to !== undefined)
    return {
      about: arrivalPrinciples[leads_to.by],
      words: (input) => leadingWords(input, key, leads_to),
    };
  if (resolves_before !== undefined)
    return { about: "resolving", words: () => resolvingWords(key, keyWords(resolves_before)) };
  if (displaces !== undefined && third_before !== undefined)
    return {
      about: "bare_close",
      words: () => bareCloseWords(key, keyWords(displaces), noteWords(third_before)),
    };
  if (displaces !== undefined)
    return { about: "closed", words: () => closedWords(key, keyWords(displaces)) };
  return undefined;
}

/**
 * Where the key of a reading offered comes before a key that fits the music as a whole better, says
 * why: "The music is resolving into C major: of C major and G major, C major is the one whose dominant is next heard to go
 * to its tonic, and the last note that belongs to only one of them belongs to it. So C major counts as fitting no less well
 * than G major, though G major fits the music heard so far better."
 */
function displacingSentences(input: ExplanationInput): Sentence[] {
  const said = new Map<string, { reason: Displacing; offers: number[] }>();
  input.offers.forEach((offer, index) => {
    const reason = displacing(offer);
    if (reason === undefined) return;
    const found = said.get(offer.reading.key) ?? { reason, offers: [] };
    found.offers.push(index);
    said.set(offer.reading.key, found);
  });
  return [...said.values()].map(({ reason, offers }) => {
    const principle = input.principle?.(KEY_FIT, reason.about);
    return {
      text: reason.words(input),
      sources: offers.map((offer) => ({ kind: "order" as const, offer, comparison: KEY_FIT })),
      notes: [],
      why: principle ? { ...principle, rule: KEY_FIT } : undefined,
    };
  });
}

/**
 * Says that the music comes to a cadence in the key, from where on that lets the chords before it be heard in the key, and that the
 * other keys that name the chord remain open: "The music comes to a cadence in B♭ major at m. 5, beat 1, its dominant moving to its
 * tonic, both in root position. That lets the chords before it be heard in B♭ major from m. 4, beat 1 on, where F–A–C–E♭ is
 * the first that belongs to B♭ major and not to E♭ major. So nothing counts against B♭ major there. E♭ major can name the chord
 * here too: whether the music moves to B♭ major or only touches on it stays a matter of hearing."
 */
function leadingWords(input: ExplanationInput, key: string, ahead: ArrivalAhead): string {
  const place = (slice: number) => {
    const time = input.timeOf?.(slice);
    return time === undefined ? "" : onsetsWords(input, [time], true);
  };
  const arrival = place(ahead.arrival);
  return `${arrivalWords(key, ahead, arrival && ` at ${arrival}`)} ${beginsWords(key, ahead, place(ahead.from))} So nothing counts against ${key} there.${openWords(input, key, ahead)}`;
}

/**
 * Says that the moment keeps the key in which it was first heard, and why: "This moment was first heard in C major, and later music doesn't
 * change that, because the dominant of C major goes to its tonic at m. 3, beat 1, both in root position."
 */
function keptWords(input: ExplanationInput, key: string, kept: KeptBy): string {
  const at = (slice: number) => {
    const time = input.timeOf?.(slice);
    return time === undefined ? "" : ` at ${onsetsWords(input, [time], true)}`;
  };
  const first = `This moment was first heard in ${key}, and later music doesn't change that`;
  const nothing = `So nothing counts against ${key} here.`;
  if (kept.why === "opening")
    return `The music opens on this chord in root position, and it doesn't go down a fifth from there as a dominant would. The dominant of ${key} goes to its tonic${at(kept.tonic)}. So the chord is heard as the tonic of ${key}, and nothing counts against ${key} here.`;
  if (kept.why === "cadence")
    return `${first}, because the dominant of ${key} goes to its tonic${at(kept.tonic)}, both in root position. ${nothing}`;
  const later = keyWords(kept.later);
  return `${first}. The music after it fits ${later} better, but no dominant of ${later} is heard around this moment, and the dominant of ${key} is heard${at(kept.dominant)}. ${nothing}`;
}

/** What makes the key clear, and where (`at`). */
function arrivalWords(key: string, ahead: ArrivalAhead, at: string): string {
  switch (ahead.by) {
    case "half_cadence":
      return `The music comes to rest on the dominant of ${key}${at}, a half cadence.`;
    case "resolution":
      return `The dominant of ${key} moves to its tonic${at}, and the music goes on in ${key}.`;
    case "mode":
      return `The dominant moves to the tonic of ${key}${at}, and so shows to which mode it belongs.`;
    case "dominant":
      return `The dominant of ${key} moves to its tonic${at}, and ${key} is the key heard first for both.`;
    default:
      return `The music comes to a cadence in ${key}${at}, its dominant moving to its tonic, both in root position.`;
  }
}

/** From where on the chords before an arrival can be heard in its key. */
function beginsWords(key: string, ahead: ArrivalAhead, from: string): string {
  if (ahead.by === "mode") return `That lets the dominant before it be heard in ${key} too.`;
  const lets = `That lets the chords before it be heard in ${key}`;
  switch (ahead.begins) {
    case "chord": {
      const chord = (ahead.chord ?? []).map(noteWords).join("–");
      if (ahead.turns_at !== undefined)
        return `${lets} from the one before ${chord} on${from && `, at ${from}`}: ${chord} is the first chord that belongs to ${key} and not to ${keyWords(ahead.before ?? "")}.`;
      const where = from ? `from ${from} on, where ${chord}` : `from ${chord} on, which`;
      return `${lets} ${where} is the first that belongs to ${key} and not to ${keyWords(ahead.before ?? "")}.`;
    }
    case "phrase":
      return `${lets} from the start of the ${ahead.from === 0 ? "piece" : "phrase"} on.`;
    case "leading":
      return `The chord here leads to that dominant, and ${key} has it too.`;
    case "cadence":
      return `That lets its tonic be heard in ${key}.`;
  }
}

/** Says that another key offered can name the chord too, the key before where it is one of them; nothing where none is. */
function openWords(input: ExplanationInput, key: string, ahead: ArrivalAhead): string {
  const others = new Set(input.offers.map((offer) => keyWords(offer.reading.key)));
  others.delete(key);
  if (others.size === 0) return "";
  const before = ahead.before && keyWords(ahead.before);
  if (before && others.has(before))
    return ` ${before} can name the chord here too: whether the music moves to ${key} or only touches on it stays a matter of hearing.`;
  return ` Other keys can name the chord here too, and which of them to hear stays a matter of hearing.`;
}

function closedWords(key: string, other: string): string {
  return `The music last closed in ${key}, its dominant moving to its tonic, both in root position, and has kept to the notes of ${key} since, so ${key} counts as fitting no less well than ${other}, though ${other} fits the music heard so far better.`;
}

/** The same where the tonic came without its third, `third` being the one heard last before it. */
function bareCloseWords(key: string, other: string, third: string): string {
  return `The music last closed in ${key}, its dominant moving to its tonic, both in root position. The tonic came without its third, so the last third heard before it, ${third}, tells that the key is ${key}. The music has kept to the notes of ${key} since, so ${key} counts as fitting no less well than ${other}, though ${other} fits the music heard so far better.`;
}

function resolvingWords(key: string, other: string): string {
  return `The music is resolving into ${key}: of ${key} and ${other}, ${key} is the one whose dominant is next heard to go to its tonic, and the last note that belongs to only one of them belongs to it. So ${key} counts as fitting no less well than ${other}, though ${other} fits the music heard so far better.`;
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
  const counting = (notes: string) => `which counts against it like ${notes} outside it`;
  const unresolved = standing?.unresolved?.length
    ? `${listWords(standing.unresolved.map(noteWords))}, the seventh of the chord, does not move down by step, as a seventh almost always does, ${counting("one more note")}`
    : "";
  const only = apparent.length
    ? `${listWords(apparent.map(noteWords))}, the root of the seventh chord, comes after the start of the beat and moves by step on both sides, so the chord is only an apparent seventh chord and its root is heard as a passing or neighbour note`
    : decorating.length && standing?.is_apart
      ? `${listWords(decorating.map(noteWords))}, the seventh of the chord, never sounds together with its root: a line steps from one to the other, so one of them only decorates a simpler chord`
      : decorating.length
        ? `${listWords(decorating.map(noteWords))}, the seventh of the chord, only passes by or moves on up by step, so it is heard as a note that decorates the triad`
        : standing?.is_incomplete
          ? `not every note of the seventh chord sounds, ${counting("two more notes")}`
          : "";
  const delaying = standIns.length ? standInWords(standIns, completeness) : "";
  const pedal = standing?.pedal
    ? `${noteWords(standing.pedal)} stays in the bass as a pedal point, so it need not move on by step, and it is not the chord's bass`
    : "";
  const root = [pedal, delaying, only, unresolved].filter((words) => words !== "").join("; ");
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
  standIns: { note: string; member: string; is_sixth?: boolean }[],
  completeness: Standing | undefined,
): string {
  const sixth = standIns.find((standIn) => standIn.is_sixth);
  if (sixth)
    return `${noteWords(sixth.note)}, a sixth above the root, stands for the fifth, ${noteWords(sixth.member)}, so it is not counted outside the chord`;
  const notes = listWords(standIns.map(({ note }) => noteWords(note)));
  const members = listWords([...new Set(standIns.map(({ member }) => noteWords(member)))]);
  if (standIns.length > 1)
    return `${notes} stand for ${members}, to which they move by step over the same bass, so they are not counted outside the chord`;
  const sounding = completeness?.stands_for?.length ? `, and ${members} counts as sounding` : "";
  return `${notes} stands for ${members}, to which it moves by step over the same bass, so it is not counted outside the chord${sounding}`;
}

/** The most readings named in one sentence; the rest are counted. */
const NAMED = 5;

/** Names readings as alternatives, the first few by name and the rest by count: "V⁶ in G or iii⁴₃ in G". */
function namesWords(names: string[]): string {
  if (names.length <= NAMED) return listWords(names, "or");
  const rest = names.length - NAMED;
  return `${names.slice(0, NAMED).join(", ")} or ${rest} other ${rest === 1 ? "reading" : "readings"}`;
}
