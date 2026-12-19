import { el } from "../dom/element";
import { type Selection, isOfferedSelection, selectionKey } from "../selection";
import { beatInspector } from "./beatFigureInspector";
import { cadenceInspector } from "./cadenceInspector";
import { heldBeatInspector, heldInspector } from "./heldInspector";
import { heldKeyInspector } from "./heldKeyInspector";
import {
  heldCadenceInspector,
  heldPhraseInspector,
  heldPivotInspector,
  heldTonicizationInspector,
} from "./heldMarksInspector";
import type { InspectorContext } from "./inspectorContext";
import { phraseInspector } from "./phraseInspector";
import { numeralInspector } from "./numeralInspector";
import { offeredInspector } from "./offeredInspector";
import { pivotInspector } from "./pivotInspector";
import { tonicizationInspector } from "./tonicizationInspector";

/** What each panel shows, written out, to tell whether showing a selection again would change it. */
const shown = new WeakMap<HTMLElement, string>();

/** Fills the inspector panel for a selection, or hides it when nothing is selected. */
export function showInspector(
  panel: HTMLElement,
  context: InspectorContext,
  selection: Selection | null,
  onClose: () => void,
): void {
  shown.delete(panel);
  refreshInspector(panel, context, selection, onClose);
  panel.scrollTop = 0;
}

/**
 * Brings the inspector panel up to date for a selection without scrolling it.
 * A panel that already says the same is left alone, so that what the reader opened in it stays open.
 */
export function refreshInspector(
  panel: HTMLElement,
  context: InspectorContext,
  selection: Selection | null,
  onClose: () => void,
): void {
  panel.hidden = selection === null;
  if (!selection) return panel.replaceChildren();
  const sections = el("div", "insp-sections", sectionsFor(context, selection));
  const written = `${selectionKey(selection)} ${sections.innerHTML}`;
  if (shown.get(panel) === written) return;
  const close = el("button", "insp-close", "×", {
    type: "button",
    "aria-label": "Close the inspector",
  });
  close.addEventListener("click", onClose);
  const scrolled = panel.scrollTop;
  panel.replaceChildren(close, ...sections.childNodes);
  panel.scrollTop = scrolled;
  shown.set(panel, written);
}

function sectionsFor(context: InspectorContext, selection: Selection): Node[] {
  if (isOfferedSelection(selection)) return offeredInspector(context, selection);
  if (selection.kind === "reading")
    return numeralInspector(context, selection.span, selection.offer);
  if (selection.kind === "beat") return beatInspector(context, selection.span, selection.chord);
  if (selection.kind === "cadence") return cadenceInspector(context, selection.cadence);
  if (selection.kind === "phrase") return phraseInspector(context, selection.phrase);
  if (selection.kind === "pivot") return pivotInspector(context, selection.change);
  if (selection.kind === "tonicization")
    return tonicizationInspector(context, selection.tonicization);
  if (selection.kind === "held") return heldInspector(context, selection.start, selection.offer);
  if (selection.kind === "heldBeat")
    return heldBeatInspector(context, selection.start, selection.chord);
  if (selection.kind === "heldKey") return heldKeyInspector(context, selection.slice);
  if (selection.kind === "heldPivot") return heldPivotInspector(context, selection.change);
  if (selection.kind === "heldTonicization")
    return heldTonicizationInspector(context, selection.tonicization);
  if (selection.kind === "heldPhrase") return heldPhraseInspector(context, selection.phrase);
  return heldCadenceInspector(context, selection.cadence);
}
