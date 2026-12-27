import type {
  AnalysisDocument,
  Cadence,
  JointOffer,
  Rule,
  Segment,
  Source,
} from "../analysisDocument";
import { principleOf } from "../catalog";
import { explanation } from "../wording/explanation";
import type { Hindsight } from "../wording/explanationHindsight";
import type { ExplanationInput } from "../wording/explanationTypes";

/**
 * The readings offered at one of the fixed explanation moments (`explanationMoments.json`), as
 * `harmo analyze --json` wrote them, with the span ranked first at the end and what later music did.
 */
export interface Moment {
  inspected: number;
  offers: JointOffer[];
  measureStarts: Record<string, number>;
  sliceMeasures: Record<string, string>;
  sliceStarts: Record<string, number>;
  segment: Segment;
  cadences: Cadence[];
  /** The cadences after the moment that readings offered hear. */
  offeredCadences: NonNullable<AnalysisDocument["cadences"]["offered"]>;
  offeredPhrases: NonNullable<AnalysisDocument["phrases"]["offered"]>;
}

/** The rules and sources that the moments' explanations cite. */
export interface MomentCatalog {
  rules: Rule[];
  sources: Source[];
}

/** Splits the file's data into its catalog and its moments by name. */
export function momentsOf(data: Record<string, unknown>): {
  catalog: MomentCatalog;
  moments: Record<string, Moment>;
} {
  const catalog = data._catalog as MomentCatalog;
  const entries = Object.entries(data).filter(([name]) => name !== "_catalog");
  return { catalog, moments: Object.fromEntries(entries) as Record<string, Moment> };
}

/** The input the explanation of a moment is written from, with other offers or another inspected one if given. */
export function inputFor(
  moment: Moment,
  catalog: MomentCatalog,
  offers = moment.offers,
  inspected = moment.inspected,
): ExplanationInput {
  const starts = Object.entries(moment.measureStarts).sort((a, b) => a[1] - b[1]);
  return {
    offers,
    inspected,
    beatOf: (time) => {
      const [measure, start] = starts.findLast(([, start]) => start <= time + 1e-6) ?? ["0", 0];
      return { measure, beat: 1 + time - start };
    },
    measureOf: (slice) => moment.sliceMeasures[String(slice)],
    timeOf: (slice) => moment.sliceStarts[String(slice)],
    principle: (rule, about) =>
      principleOf(
        catalog.rules.find((r) => r.id === rule),
        catalog.sources,
        about,
      ),
  };
}

/** What later music did around a moment, for the whole-piece explanation. */
export function hindsightFor(moment: Moment): Hindsight {
  return {
    document: {
      cadences: { top: moment.cadences, offered: moment.offeredCadences },
      phrases: { top: [], offered: moment.offeredPhrases },
    } as unknown as AnalysisDocument,
    segment: moment.segment,
    place: (time, measure) => `m. ${measure} at ${time}`,
  };
}

/** The whole-piece explanation of each moment as plain text, a section title and its sentences per line. */
export function momentTexts(data: Record<string, unknown>): Record<string, string> {
  const { catalog, moments } = momentsOf(data);
  const text = (moment: Moment) =>
    explanation(inputFor(moment, catalog), hindsightFor(moment))
      .flatMap((section) => [
        section.title.toUpperCase(),
        ...section.sentences.map((s) => `${s.more ? "  - " : ""}${s.text}`),
        "",
      ])
      .join("\n");
  return Object.fromEntries(Object.entries(moments).map(([name, moment]) => [name, text(moment)]));
}
