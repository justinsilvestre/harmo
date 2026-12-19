import type { Reading } from "../analysisDocument";
import { el } from "../dom/element";
import { chordSymbol, chordWords } from "../wording/chordSymbol";

/** Builds a titled section of the inspector. */
export function section(
  title: string,
  children: (Node | string | null | false)[],
  note?: string,
): HTMLElement {
  return el("section", "insp-section", [
    el("h3", "", title),
    note ? el("p", "insp-note", note) : null,
    ...children,
  ]);
}

/** Writes a number with its sign, using a true minus sign. */
export function signed(value: number, digits = 2): string {
  const text = Math.abs(value).toFixed(digits);
  return value < 0 ? `−${text}` : `+${text}`;
}

/** Builds the line that names a reading's chord as a chord symbol and in words, whatever key it is read in. */
export function chordLine(reading: Reading): HTMLElement | null {
  if (reading.root === undefined) return null;
  return el("p", "insp-chord", [
    "Chord: ",
    el("b", "", chordSymbol(reading)),
    `, ${chordWords(reading)}`,
  ]);
}
