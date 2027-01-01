import type {
  AnalysisDocument,
  Cadence,
  Offered,
  PhraseEnding,
  Segment,
} from "../analysisDocument";
import { keepsOpen, offersBeside } from "../lanes/numeralStack";
import { spanOffers } from "../listening/listening";
import { capitalized, countWords, listWords } from "./grammar";
import { cadenceInKeyWords, readingInKey } from "./readingWords";

/**
 * Says which other readings are offered for a span once settled, or, where there is none then, which were offered
 * when the chord was first heard. harmo cannot yet tell a clear question from an open one, so no more is said.
 */
export function readingStatusSentence(document: AnalysisDocument, segment: Segment): string {
  const others = (offered: Offered) =>
    offersBeside(offered, segment.reading)
      .filter(({ offer }) => keepsOpen(offer))
      .map(({ offer }) => offer.reading);
  const shown = spanOffers(document, segment);
  const settled = others(shown.offered);
  if (settled.length > 0) return `Here harmo also offers ${namedReadings(settled)}.`;
  const first = segment.settled ? others(segment.offered) : [];
  if (first.length === 0) return "No other Roman-numeral reading is offered.";
  const later = capitalized(countWords(shown.lag, "quarter note"));
  return `When the chord was first heard, harmo also offered ${namedReadings(first)}. ${later} after the chord began, no other Roman-numeral reading is offered.`;
}

/** Names the readings offered beside another, as "these Roman-numeral readings: V in C and I in F". */
export function namedReadings(readings: Segment["reading"][]): string {
  const noun =
    readings.length === 1 ? "this Roman-numeral reading" : "these Roman-numeral readings";
  return `${noun}: ${listWords(readings.map(readingInKey))}`;
}

/** Says how an offered reading that is not ranked first relates to the one that is. */
export function otherReadingSentence(segment: Segment): string {
  return `This is one of the other Roman-numeral readings offered here; the main line, the reading ranked first two bars later, has ${readingInKey(segment.reading)}.`;
}

/** Says whether other readings of a cadence are offered, and the first of them. */
export function cadenceStatusSentence(cadence: Cadence): string {
  if (cadence.status === "Determined") return "No other reading of this cadence is offered.";
  const other = cadence.alternatives[0]?.cadence;
  return other
    ? `At this arrival harmo also offers ${cadenceInKeyWords(other)}.`
    : "At this arrival harmo also offers hearing no cadence.";
}

/**
 * Says whether another placement of a phrase ending is offered. This is not what the readings offered there
 * hear: some of them may hear no ending.
 */
export function phraseStatusSentence(ending: PhraseEnding): string {
  if (ending.status === "Determined")
    return "No other placement of this phrase ending is weighed against it.";
  return "Another placement of this phrase ending is offered.";
}
