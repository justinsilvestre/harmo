import type { Direction } from "../lanes/neighbourSelection";

/** The distances the playhead can move by: a change in the notes, a beat, a chord, a bar, or to a landmark. */
export type StepUnit =
  | "moment"
  | "beat"
  | "chord"
  | "bar"
  | "cadence"
  | "phrase"
  | "open"
  | "keyChange"
  | "tonicization";

/** What a key asks of the viewer. */
export type Command =
  | { kind: "step"; unit: StepUnit; direction: 1 | -1 }
  | { kind: "edge"; edge: "start" | "end" }
  | { kind: "neighbour"; direction: Direction }
  | {
      kind:
        | "inspect"
        | "letGo"
        | "playPause"
        | "toggleFinal"
        | "toggleSound"
        | "toggleTable"
        | "locate"
        | "help";
    };

export type KeyPress = Pick<KeyboardEvent, "key" | "shiftKey" | "ctrlKey" | "metaKey" | "altKey">;

/** What the meaning of a key depends on. */
export interface KeyContext {
  hasSelection: boolean;
  /** False for a document that does not say what the listener held, which has no playhead. */
  hasPlayhead: boolean;
}

const ARROWS: Record<string, Direction> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
};

const SIDEWAYS: Record<string, 1 | -1> = { ArrowLeft: -1, ArrowRight: 1 };

const CHORD_KEYS: Record<string, 1 | -1> = { ",": -1, ".": 1 };

/** The letters that move the playhead on by a unit, or back with Shift. */
const LETTER_UNITS: Record<string, StepUnit> = {
  b: "beat",
  c: "cadence",
  k: "keyChange",
  p: "phrase",
  o: "open",
  t: "tonicization",
};

const SIMPLE_KEYS: Record<string, Command> = {
  Home: { kind: "edge", edge: "start" },
  End: { kind: "edge", edge: "end" },
  " ": { kind: "playPause" },
  f: { kind: "toggleFinal" },
  l: { kind: "locate" },
  m: { kind: "toggleSound" },
  r: { kind: "toggleTable" },
};

/**
 * Returns what a key press asks for, or undefined for a key the viewer does not use.
 * Keys pressed with Ctrl, Alt or the command key are left to the browser.
 */
export function keyCommand(press: KeyPress, context: KeyContext): Command | undefined {
  if (press.ctrlKey || press.metaKey || press.altKey) return undefined;
  return (
    inspectorCommand(press, context) ??
    (context.hasPlayhead ? playheadCommand(press) : labelCommand(press, context))
  );
}

function inspectorCommand({ key }: KeyPress, { hasSelection }: KeyContext): Command | undefined {
  if (key === "?") return { kind: "help" };
  if (key === "Enter") return { kind: "inspect" };
  if (key === "Escape") return hasSelection ? { kind: "letGo" } : undefined;
  if (key !== "ArrowUp" && key !== "ArrowDown") return undefined;
  if (hasSelection) return { kind: "neighbour", direction: ARROWS[key]! };
  return key === "ArrowDown" ? { kind: "inspect" } : undefined;
}

function playheadCommand({ key, shiftKey }: KeyPress): Command | undefined {
  const sideways = SIDEWAYS[key];
  if (sideways) return { kind: "step", unit: shiftKey ? "bar" : "moment", direction: sideways };
  const chord = CHORD_KEYS[key];
  if (chord) return { kind: "step", unit: "chord", direction: chord };
  const unit = LETTER_UNITS[key.toLowerCase()];
  if (unit) return { kind: "step", unit, direction: shiftKey ? -1 : 1 };
  return SIMPLE_KEYS[key.length === 1 ? key.toLowerCase() : key];
}

/** Without a playhead, the arrow keys move between labels once one is selected. */
function labelCommand({ key }: KeyPress, { hasSelection }: KeyContext): Command | undefined {
  const direction = SIDEWAYS[key] && ARROWS[key];
  return hasSelection && direction ? { kind: "neighbour", direction } : undefined;
}
