import type { Standing } from "../analysisDocument";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { listWords } from "./grammar";
import { noteWords, readingName } from "./explanationNotes";

/** The comparison of the notes each reading hears as chord tones (`order.chord_tones`). */
const CHORD_TONES = "order.chord_tones";

/**
 * Says why the readings offered come in the order they do: the notes sounding on the beat, and for each reading,
 * in order, which of them it hears outside its chord; consecutive readings that hear the same number outside it
 * share a sentence. Says too that readings the comparisons do not tell apart keep the order in which they were found.
 */
export function orderSection(input: ExplanationInput): ExplanationSection | null {
  const standings = input.offers.map((offer) =>
    offer.order?.find((s) => s.comparison === CHORD_TONES),
  );
  const first = standings.find((standing) => standing !== undefined);
  if (input.offers.length < 2 || !first || first.notes.length === 0) return null;
  const notes = listWords(first.notes.map(noteWords));
  const cited = (offers: number[]) =>
    offers.map((offer) => ({ kind: "order" as const, offer, comparison: CHORD_TONES }));
  const every = input.offers.map((_, offer) => offer);
  const opening: Sentence = {
    text: `On this beat ${first.notes.length === 1 ? `only ${notes} sounds` : `${notes} sound`}.`,
    sources: cited(every),
    notes: [],
  };
  const groups: { outside: string; offers: number[] }[] = [];
  standings.forEach((standing, offer) => {
    const outside = (standing?.outside ?? []).join(" ");
    const last = groups.at(-1);
    if (last && last.outside === outside) last.offers.push(offer);
    else groups.push({ outside, offers: [offer] });
  });
  const principle = input.principle?.(CHORD_TONES, "chord_tones");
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
      why: index === 0 && principle ? { ...principle, rule: CHORD_TONES } : undefined,
    };
  });
  const count = (offer: number) => standings[offer]?.outside.length ?? 0;
  const tied = standings.some((_, offer) => offer > 0 && count(offer) === count(offer - 1));
  const ties: Sentence[] = tied
    ? [
        {
          text: "Readings that take in the same number of these notes are listed in the order in which they were found, which says nothing about which is likelier.",
          sources: cited(every),
          notes: [],
        },
      ]
    : [];
  return {
    title: "Why the readings come in this order",
    sentences: [opening, ...sentences, ...ties],
  };
}

/**
 * Says which notes the readings of a group hear outside their chord: "Heard as IV⁶ in G or vi in G, F♯ and D are
 * notes outside the chord", or "Heard as V⁶ in G, all of them are chord tones".
 */
function heardWords(names: string, standing: Standing | undefined): string {
  const outside = standing?.outside ?? [];
  const heard = `Heard as ${names}`;
  if (outside.length === 0) return `${heard}, all of them are chord tones`;
  const notes = listWords(outside.map(noteWords));
  return outside.length === 1
    ? `${heard}, ${notes} is a note outside the chord`
    : `${heard}, ${notes} are notes outside the chord`;
}

/** The most readings named in one sentence; the rest are counted. */
const NAMED = 5;

/** Names readings as alternatives, the first few by name and the rest by count: "V⁶ in G or iii⁴₃ in G". */
function namesWords(names: string[]): string {
  if (names.length <= NAMED) return listWords(names, "or");
  const rest = names.length - NAMED;
  return `${names.slice(0, NAMED).join(", ")} or ${rest} other ${rest === 1 ? "reading" : "readings"}`;
}
