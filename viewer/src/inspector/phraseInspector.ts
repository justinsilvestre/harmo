import type { PhraseAlternative } from "../analysisDocument";
import { el } from "../dom/element";
import { phraseFavourSentence } from "../wording/phraseFavourWords";
import { phraseStatusSentence } from "../wording/statusSentence";
import { findingEntry } from "./cadenceInspector";
import type { InspectorContext } from "./inspectorContext";
import { section } from "./parts";

/** Builds the inspector for a phrase ending: what each rule found and where else it could fall. */
export function phraseInspector(context: InspectorContext, index: number): Node[] {
  const ending = context.document.phrases.top[index]!;
  const findings = ending.trace.map((finding) => findingEntry(context, finding));
  return [
    el("h2", "", "Phrase ending"),
    el(
      "p",
      "insp-place",
      `The phrase ends at ${context.place(ending)}. ${phraseFavourSentence(ending)}`,
    ),
    el("p", "insp-status", phraseStatusSentence(ending)),
    section("What each rule found", findings),
    alternativesSection(context, ending.alternatives),
  ].filter((node): node is HTMLElement => node !== null);
}

function alternativesSection(
  context: InspectorContext,
  alternatives: PhraseAlternative[],
): HTMLElement | null {
  if (alternatives.length === 0) return null;
  const rows = alternatives.map((alternative) => {
    const name = alternative.place
      ? `Ending at ${context.place(alternative.place)} instead`
      : "No ending here";
    return el("div", "offer static", [el("span", "name", name)]);
  });
  return section("Other readings of this phrase ending", rows);
}
