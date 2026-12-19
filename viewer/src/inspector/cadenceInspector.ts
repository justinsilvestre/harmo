import type { Cadence, CadenceAlternative, CadenceChord, Finding } from "../analysisDocument";
import { el } from "../dom/element";
import { cadenceArrivalWords, cadenceWords } from "../wording/readingWords";
import { cadenceStatusSentence } from "../wording/statusSentence";
import type { InspectorContext } from "./inspectorContext";
import { offeredCadencesSection } from "./offeredInspector";
import { section } from "./parts";
import { ruleDetails, ruleName } from "./ruleDetails";

const ROLE_WORDS: Record<string, string> = {
  preceding: "before the dominant",
  cadential_six_four: "cadential six-four",
  dominant: "dominant",
  arrival: "arrival",
  resolution: "resolution",
  beginning: "beginning of the next phrase",
};

/** Builds the inspector for a cadence: its chords, what each rule found, and how else it may be heard. */
export function cadenceInspector(context: InspectorContext, index: number): Node[] {
  const cadence = context.document.cadences.top[index]!;
  return [
    el("h2", "", cadenceWords(cadence)),
    el("p", "insp-place", cadenceArrivalWords(cadence.kind, context.place(cadence))),
    el("p", "insp-status", cadenceStatusSentence(cadence)),
    section("Chords", [
      el(
        "table",
        "chords",
        cadence.chords.map((chord) => chordRow(context, cadence, chord)),
      ),
    ]),
    section(
      "What each rule found",
      cadence.trace.map((finding) => findingEntry(context, finding)),
    ),
    alternativesSection(context, cadence),
    offeredCadencesSection(context, cadence.slice),
  ].filter((node): node is HTMLElement => node !== null);
}

function chordRow(context: InspectorContext, cadence: Cadence, chord: CadenceChord): HTMLElement {
  const figure = chord.key === cadence.key ? chord.figure : `${chord.figure} in ${chord.key}`;
  return el("tr", "", [
    el("td", "role", ROLE_WORDS[chord.role] ?? chord.role),
    el("td", "figure", figure),
    el("td", "place", context.place({ time: chord.time, measure: "" })),
  ]);
}

/** Builds a rule's finding. */
export function findingEntry(context: InspectorContext, finding: Finding): HTMLElement {
  const line = [ruleName(finding.rule), el("span", "found", finding.found)];
  return ruleDetails(context.catalog, finding.rule, line);
}

function alternativesSection(context: InspectorContext, cadence: Cadence): HTMLElement | null {
  if (cadence.alternatives.length === 0) return null;
  const entries = cadence.alternatives.map((alternative) => alternativeEntry(context, alternative));
  return section("Other readings of this cadence", entries);
}

function alternativeEntry(context: InspectorContext, alternative: CadenceAlternative): HTMLElement {
  const at =
    alternative.time === undefined
      ? ""
      : `, arriving at ${context.place({ time: alternative.time, measure: "" })}`;
  const name = alternative.cadence
    ? `${cadenceWords(alternative.cadence)}${at}`
    : "No cadence here";
  const origin = alternative.within_reading
    ? "The same chords allow this hearing."
    : "Another reading of the chords around the arrival implies this.";
  return el("div", "alternative", [
    el("div", "offer static", [el("span", "name", name)]),
    el("p", "insp-note", origin),
    ...alternative.trace.map((finding) => findingEntry(context, finding)),
  ]);
}
