import type { Preference } from "../analysisDocument";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { readingName } from "./explanationNotes";
import { listWords } from "./grammar";

/** Says what telling the preferred readings from the possible ones means, for a reader who has not met it. */
export const PREFERRED_MEANING =
  "A preferred reading has a good reason of its own. They are in order: the first fits the music best. The others are possible too, which doesn’t mean wrong.";

/** The rule that prefers the reading ranked first, beside which the possible readings stand. */
const RANKED_FIRST = "preferred.ranked_first";

/** The most possible readings named; the rest are counted. */
const NAMED = 6;

function namesWords(names: string[]): string {
  if (names.length <= NAMED + 1) return listWords(names);
  return listWords([...names.slice(0, NAMED), `${names.length - NAMED} more`]);
}

/** Gives the sentence that says why a reading is preferred, with the figure of the reading it names set as a theory text sets it. */
export function preferenceWords({ says, beside }: Preference): string {
  return beside ? says.replace(`${beside.figure} in ${beside.key}`, readingName(beside)) : says;
}

/**
 * Says which of the readings offered are preferred, each with the reason, in their order, and names those that are only
 * possible. Returns nothing where the document does not say, or where one reading is offered.
 */
export function preferredSection(input: ExplanationInput): ExplanationSection | null {
  const { offers } = input;
  if (offers.length < 2 || offers.every((offer) => !offer.preferred)) return null;
  const cited = (offer: number, rule: string) => ({
    kind: "order" as const,
    offer,
    comparison: rule,
  });
  const reasons = offers.flatMap((offer, index): Sentence[] => {
    if (!offer.preferred) return [];
    const text = `Preferred: ${readingName(offer.reading)}. ${preferenceWords(offer.preferred)}`;
    return [{ text, sources: [cited(index, offer.preferred.rule)], notes: [] }];
  });
  const possible = offers.flatMap((offer, index) => (offer.preferred ? [] : [index]));
  const names = possible.map((offer) => readingName(offers[offer]!.reading));
  const others: Sentence = {
    text: `Also possible: ${namesWords(names)}. ${possible.length === 1 ? "It" : "Each"} can be heard here, but nothing more speaks for it beside the readings above.`,
    sources: possible.map((offer) => cited(offer, RANKED_FIRST)),
    notes: [],
  };
  return {
    title: "Which readings are preferred",
    sentences: possible.length > 0 ? [...reasons, others] : reasons,
  };
}
