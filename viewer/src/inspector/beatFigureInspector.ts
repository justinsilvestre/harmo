import type { ChordOffer } from "../analysisDocument";
import { el } from "../dom/element";
import { spanOffers } from "../listening/listening";
import { beatFigureSentence, figureMeaning } from "../wording/beatFigureWords";
import { readingInKey } from "../wording/readingWords";
import type { InspectorContext } from "./inspectorContext";
import { offeredSection } from "./offeredSection";
import { chordLine, section } from "./parts";

/**
 * Builds the inspector's sections for a figure heard at the beat: what it is, the reading whose harmony it
 * belongs to and the readings offered beside it.
 */
export function beatFigureSections(
  figure: ChordOffer,
  place: string,
  offered: HTMLElement,
): Node[] {
  const heard = figure.heard_as ?? figure.held_by;
  return [
    el("h2", "", readingInKey(heard)),
    el("p", "insp-place", place),
    chordLine(heard),
    el("p", "insp-status", beatFigureSentence(figure)),
    section(figureMeaning(figure)[0], [el("p", "", figureMeaning(figure)[1])]),
    offered,
  ].filter((node): node is HTMLElement => node !== null);
}

/** Builds the inspector for the figure heard at the beat among the chords offered for a span of the reading ranked first at the end. */
export function beatInspector(context: InspectorContext, span: number, index: number): Node[] {
  const segment = context.document.segments[span];
  const shown = segment && spanOffers(context.document, segment);
  const figure = shown?.offered.chords?.[index];
  if (!segment || !shown || !figure) return [];
  const offered = offeredSection({
    ...shown,
    top: segment.reading,
    topTag: "in the main line",
    selected: { beat: index },
    choose: (choice) =>
      context.select(
        "beat" in choice
          ? { kind: "beat", span, chord: choice.beat }
          : { kind: "reading", span, offer: choice.offer },
      ),
  });
  const place = context.place({ time: segment.start, measure: segment.measure });
  return beatFigureSections(figure, place, offered);
}
