import { el } from "../dom/element";
import { type KeyBand, heldKeysAt } from "../lanes/heldKeys";
import { COMMITTED_KEY_MEANING, leadingStretchWords } from "../wording/committedKeyWords";
import { keyWords } from "../wording/keyWords";
import type { InspectorContext } from "./inspectorContext";
import { section } from "./parts";

/**
 * Builds the inspector for a band of the committed key, as the listener at the playhead knows it:
 * since when the listener holds the key, where another key was ahead without taking over,
 * and what the committed key is.
 */
export function heldKeyInspector(context: InspectorContext, slice: number): Node[] {
  const heard = context.heard();
  const bands = heard ? heldKeysAt(context.document, heard).bands : [];
  const index = bands.findIndex((band) => band.stretches[0]!.slice === slice);
  const band = bands[index];
  if (!band) return [];
  const placeAt = (time: number) => context.place({ time, measure: "" });
  const isLast = index === bands.length - 1;
  const lasted = isLast
    ? `from ${placeAt(band.start)}, and still at the playhead`
    : `from ${placeAt(band.start)} to ${placeAt(band.end)}`;
  return [
    el("h2", "", keyWords(band.key)),
    el("p", "insp-place", `The key the listener holds ${lasted}`),
    el("p", "insp-status", arrivalSentence(band, bands[index - 1])),
    section("Where another key is also heard", leadingRows(band, placeAt)),
    section("What the key shown here is", [el("p", "", COMMITTED_KEY_MEANING)]),
  ];
}

/** Says how the listener came to hold the key of a band. */
function arrivalSentence(band: KeyBand, before: KeyBand | undefined): string {
  const key = keyWords(band.key);
  if (!before) return `${key} is the first key the listener hears, and the listener keeps it.`;
  return `The listener was in ${keyWords(before.key)} before. ${key} took over here, once no reading held was in ${keyWords(before.key)} any longer.`;
}

/** Lists the stretches of a band in which another key was heard without taking over. */
function leadingRows(band: KeyBand, placeAt: (time: number) => string): HTMLElement[] {
  const rows = band.stretches
    .filter((stretch) => stretch.leading !== stretch.key)
    .map((stretch) =>
      el(
        "p",
        "",
        leadingStretchWords(stretch.leading, placeAt(stretch.start), placeAt(stretch.end)),
      ),
    );
  if (rows.length > 0) return rows;
  return [el("p", "insp-note", `No other key is marked in this stretch.`)];
}
