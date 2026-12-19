import type { Reading } from "../analysisDocument";
import { chordSymbol, chordWords } from "../wording/chordSymbol";
import { listWords, withFullStop } from "../wording/grammar";
import { withOpenNote, withoutOpenNote } from "../wording/openNote";
import { readingInKey } from "../wording/readingWords";
import { type Lane, type LaneBox, rowsOfStacks } from "./lane";

const LANE = { id: "chords", name: "Chords", note: "whatever the key" } as const;

/** The Roman-numeral boxes of one stack that name the same chord, in the order offered. */
interface ChordGroup {
  symbol: string;
  boxes: LaneBox[];
}

/**
 * Builds the lane of chords from the stacks of Roman-numeral readings: each chord as a chord symbol,
 * whatever key it is read in. Readings that name the same chord become one box, at the place of the highest-ranked of them,
 * so a span whose readings differ only in key shows one chord, and a span open between chords shows them in one block.
 */
export function chordLane(numeralStacks: LaneBox[][]): Lane {
  return { ...LANE, rows: rowsOfStacks(numeralStacks.map(chordStack)) };
}

function chordStack(stack: LaneBox[]): LaneBox[] {
  const groups = chordGroups(stack);
  const inBlock = groups.filter((group) => group.boxes.some((box) => box.block));
  const isOpen = inBlock.length > 1;
  return groups.map((group) => {
    const place = isOpen ? inBlock.indexOf(group) : -1;
    return chordBox(group, blockPlace(place, inBlock.length));
  });
}

/** Groups the boxes of a stack by the chord they name, keeping the order in which the chords first appear. */
function chordGroups(stack: LaneBox[]): ChordGroup[] {
  const groups: ChordGroup[] = [];
  for (const box of stack) {
    const symbol = box.reading ? chordSymbol(box.reading) : "";
    const known = symbol === "" ? undefined : groups.find((group) => group.symbol === symbol);
    if (known) known.boxes.push(box);
    else groups.push({ symbol, boxes: [box] });
  }
  return groups;
}

function blockPlace(place: number, count: number): LaneBox["block"] {
  if (place < 0) return undefined;
  return place === 0 ? "first" : place === count - 1 ? "last" : "middle";
}

function chordBox(group: ChordGroup, block: LaneBox["block"]): LaneBox {
  const best = group.boxes[0]!;
  return {
    start: best.start,
    end: best.end,
    label: group.symbol,
    hint: group.symbol === "" ? "" : chordHint(group, block !== undefined),
    uncertain: block === "first",
    texture: best.texture,
    strength: best.strength,
    block,
    revised: wasAnotherChord(best) || undefined,
    look: best.look === "beat" ? "beat" : undefined,
    selection: best.selection,
    reading: best.reading,
  };
}

/** Says what a chord symbol stands for and which Roman-numeral readings name it. */
function chordHint(group: ChordGroup, isOpen: boolean): string {
  const [best, ...others] = group.boxes;
  const readings = others.flatMap((box) => (box.reading ? [readingInKey(box.reading)] : []));
  const read = withoutOpenNote(best!.hint, "readings");
  const hint = [
    `${group.symbol}: ${chordWords(best!.reading as Reading)}.`,
    `Read as ${withFullStop(read)}`,
    ...(readings.length > 0 ? [`Also read as ${listWords(readings)}.`] : []),
  ].join(" ");
  return isOpen ? withOpenNote(hint, "chords") : hint;
}

/** Reports whether the listener heard another chord at the time than the one a box of the reading ranked first at the end shows. */
function wasAnotherChord(box: LaneBox): boolean {
  if (!box.before || !box.reading) return false;
  return chordSymbol(box.before) !== chordSymbol(box.reading);
}
