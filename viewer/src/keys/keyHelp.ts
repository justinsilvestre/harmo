/** A line of the list of keys: the keys as printed on them, and what they do. */
export interface KeyHelpLine {
  keys: string[];
  does: string;
}

export interface KeyHelpGroup {
  title: string;
  lines: KeyHelpLine[];
}

const PLAYHEAD: KeyHelpGroup = {
  title: "Move the playhead",
  lines: [
    { keys: ["←", "→"], does: "Back or on by one change in the notes" },
    { keys: ["B", "b"], does: "Back or on by a beat" },
    { keys: [",", "."], does: "Back or on by a chord of the reading ranked first at the end" },
    { keys: ["Shift ←", "Shift →"], does: "Back or on by a bar" },
    { keys: ["C", "c"], does: "To the cadence before or after" },
    { keys: ["P", "p"], does: "To the phrase ending before or after" },
    { keys: ["K", "k"], does: "To the key change before or after" },
    {
      keys: ["T", "t"],
      does: "To the tonicization before or after: a brief turn toward another key",
    },
    { keys: ["O", "o"], does: "To the place open to interpretation before or after" },
    { keys: ["Home", "End"], does: "To the start or the end of the piece" },
    { keys: ["Space"], does: "Play or pause, at the score's tempo" },
    { keys: ["m"], does: "Turn the sound of playing off or on" },
    { keys: ["l"], does: "Bring the playhead to the middle of the view" },
    {
      keys: ["f"],
      does: "Show the readings once the whole piece is heard, or as heard up to the playhead",
    },
    {
      keys: ["r"],
      does: "Show or hide the table of the readings considered at the playhead, with the step that stopped each",
    },
  ],
};

const INSPECTOR: KeyHelpGroup = {
  title: "Inspect a label",
  lines: [
    {
      keys: ["Enter"],
      does: "Inspect the Roman numeral at the playhead; the inspector then follows the playhead",
    },
    { keys: ["↑", "↓"], does: "Move to the other readings and labels at the same place" },
    { keys: ["Esc"], does: "Close the inspector" },
  ],
};

const LABELS: KeyHelpGroup = {
  title: "Inspect a label",
  lines: [
    { keys: ["Enter"], does: "Inspect the last Roman numeral" },
    { keys: ["←", "→", "↑", "↓"], does: "Move between labels" },
    { keys: ["Esc"], does: "Close the inspector" },
  ],
};

const ABOUT: KeyHelpLine = { keys: ["?"], does: "Show or hide this list" };

/** Returns the list of keys, for a viewer with or without a playhead. */
export function keyHelp(hasPlayhead: boolean): KeyHelpGroup[] {
  const inspector = hasPlayhead ? INSPECTOR : LABELS;
  const last = { ...inspector, lines: [...inspector.lines, ABOUT] };
  return hasPlayhead ? [PLAYHEAD, last] : [last];
}
