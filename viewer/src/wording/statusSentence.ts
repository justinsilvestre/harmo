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
 * Says whether a span is settled, and if not, which readings it is open between, among the readings offered
 * once settled, or, where none of those comes close, among those offered when the chord was first heard.
 */
export function readingStatusSentence(document: AnalysisDocument, segment: Segment): string {
  if (segment.status === "Determined")
    return "Settled: no other Roman-numeral reading comes close.";
  const close = (offered: Offered) =>
    offersBeside(offered, segment.reading)
      .filter(({ offer }) => keepsOpen(offer))
      .map(({ offer }) => offer.reading);
  const names = (readings: Segment["reading"][]) =>
    listWords([segment.reading, ...readings].map(readingInKey));
  const shown = spanOffers(document, segment);
  const settled = close(shown.offered);
  if (settled.length > 0)
    return `Open to interpretation: the Roman-numeral readings ${names(settled)} are close.`;
  const first = segment.settled ? close(segment.offered) : [];
  if (first.length === 0)
    return "Open to interpretation: another Roman-numeral reading comes close.";
  const later = capitalized(countWords(shown.lag, "quarter note"));
  return `Open to interpretation when first heard, when the Roman-numeral readings ${names(first)} were close. ${later} after the chord began, no other reading comes close.`;
}

/** Says how an offered reading that is not ranked first relates to the one that is. */
export function otherReadingSentence(segment: Segment): string {
  return `This is one of the other Roman-numeral readings offered here; the main line, the reading ranked first two bars later, has ${readingInKey(segment.reading)}.`;
}

/** Says whether a cadence is settled, and if not, how else its arrival may be heard. */
export function cadenceStatusSentence(cadence: Cadence): string {
  if (cadence.status === "Determined")
    return "Settled: no other reading of this cadence comes close.";
  const other = cadence.alternatives[0]?.cadence;
  return other
    ? `Open to interpretation: this arrival could also be heard as ${cadenceInKeyWords(other)}.`
    : "Open to interpretation: this arrival could also be heard as no cadence at all.";
}

/** Says whether a phrase ending is settled, and if not, that it could be placed otherwise. */
export function phraseStatusSentence(ending: PhraseEnding): string {
  if (ending.status === "Determined")
    return "Settled: no other reading of this phrase ending comes close.";
  return "Open to interpretation: another reading of where the phrase ends is nearly as good.";
}
