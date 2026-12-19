import type { KeyStatus, Segment } from "../analysisDocument";
import { el } from "../dom/element";
import { detailSentence } from "../wording/detailWords";
import { capitalized, countWords } from "../wording/grammar";
import { isSameReading, readingInKey } from "../wording/readingWords";
import { explanationView, withEarlierSections } from "./explanationView";
import { keyOpenSentences, keyOpenTitle } from "../wording/rivalryWords";
import { otherReadingSentence, readingStatusSentence } from "../wording/statusSentence";
import type { InspectorContext } from "./inspectorContext";
import { chordLine, section } from "./parts";
import { keyChangeSection } from "./pivotInspector";
import { offeredSection } from "./offeredSection";
import { tonicizationSection } from "./tonicizationInspector";
import { readingAtTheTime } from "../lanes/numeralLane";
import { offerLagsOf, spanOffers } from "../listening/listening";

/** Builds the inspector for a Roman-numeral reading of a span: the first-ranked reading's, or another one offered for the span. */
export function numeralInspector(
  context: InspectorContext,
  span: number,
  offerIndex: number | null,
): Node[] {
  const segment = context.document.segments[span]!;
  const shown = spanOffers(context.document, segment);
  const offer = offerIndex === null ? undefined : shown.offered.joint[offerIndex];
  const reading = offer?.reading ?? segment.reading;
  const inspected =
    offerIndex ?? shown.offered.joint.findIndex((joint) => isSameReading(joint.reading, reading));
  const explained = explanationView(context, shown.offered.joint, inspected, {
    document: context.document,
    segment,
  });
  const earlier = [
    el(
      "p",
      "insp-status",
      offer ? otherReadingSentence(segment) : readingStatusSentence(context.document, segment),
    ),
    offer?.detail ? el("p", "insp-status", detailSentence(offer.detail)) : null,
    offer ? null : keyChangeSection(context, span),
    offer ? null : tonicizationSection(context, span),
    offer ? null : atTheTimeSection(context, segment),
    offeredSection({
      ...shown,
      atTheTime: segment.settled && {
        offered: segment.offered,
        lag: offerLagsOf(context.document).atTheTime,
      },
      top: segment.reading,
      topTag: "ranked first",
      selected: { offer: offerIndex },
      choose: (choice) =>
        context.select(
          "beat" in choice
            ? { kind: "beat", span, chord: choice.beat }
            : { kind: "reading", span, offer: choice.offer },
        ),
    }),
    segment.key_status?.open ? keySection(segment.key_status) : null,
  ].filter((node): node is HTMLElement => node !== null);
  return [
    el("h2", "", readingInKey(reading)),
    el("p", "insp-place", context.place({ time: segment.start, measure: segment.measure })),
    chordLine(reading),
    ...withEarlierSections(explained, earlier),
  ].filter((node): node is HTMLElement => node !== null);
}

/** Builds the note on a span that the listener heard otherwise at the time: what was heard then, and that later music changed it. */
function atTheTimeSection(context: InspectorContext, segment: Segment): HTMLElement | null {
  const before = readingAtTheTime(segment);
  if (!before) return null;
  const lag = countWords(context.document.offer_settings.lag, "quarter note");
  return section("Heard differently at the time", [
    el(
      "p",
      "",
      `${capitalized(lag)} after this chord began, the listener heard it as ${readingInKey(before)}. Later music changed the hearing: once the whole piece is heard, the reading ranked first is ${readingInKey(segment.reading)}.`,
    ),
  ]);
}

/** Builds the section on a key that is open between two readings. */
export function keySection(status: KeyStatus): HTMLElement | null {
  const rival = status.rival;
  if (!rival) return null;
  return section(keyOpenTitle(rival.rivalry), [el("p", "", keyOpenSentences(status, rival))]);
}
