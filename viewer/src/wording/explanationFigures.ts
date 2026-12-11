import type { FoundNote, RuleFinding } from "../analysisDocument";
import { listWords } from "./grammar";
import { noteWords, pitchName } from "./explanationNotes";
import type { Argument, Located } from "./explanationTypes";
import { has } from "./explanationTypes";

/** How a note outside the chord moves, as a nonchord-tone finding records it: words, the principle that explains it, and the argument. */
export interface NoteFigure {
  /** Words that follow the note's name: "steps straight up to D". */
  words: string;
  /** The principle's key under `chord.ornamental_dissonance`, such as "nonchord_tone.suspension". */
  about: string;
  argument: Argument;
}

const PHRASES: Record<string, string> = {
  followed_by_step: "is followed at once by a note a step away",
  not_followed_by_step: "is not followed at once by a note a step away",
  arrival_figure: "resolves over the arriving bass",
  accented: "is accented",
  strong_bass: "is struck in the bass on a strong beat",
  struck_chord: "is struck with the other voices as a whole chord",
};

/** The kinds of nonchord tone the engine names, in the words of a theory text. */
const KINDS = [
  "passing_tone",
  "neighboring_tone",
  "suspension",
  "embellished_suspension",
  "retardation",
  "appoggiatura",
  "escape_tone",
  "incomplete_neighbor",
  "neighbor_group",
  "anticipation",
  "pedal_point",
] as const;
type Kind = (typeof KINDS)[number];

/** The words for the conditions of a nonchord-tone finding, as an argument gives it. */
export function conditionWords(name: string): string | undefined {
  return PHRASES[name];
}

function target(notes: FoundNote[], role: string): FoundNote | undefined {
  return notes.find((note) => note.role === role);
}

/** Returns the kind of nonchord tone a finding names, if it names one. */
function kindOf(finding: RuleFinding): Kind | undefined {
  return KINDS.find((kind) => has(finding, kind));
}

/** The words that say what kind of nonchord tone a note is and how it moves, for one note or several. */
function kindWords(kind: Kind, finding: RuleFinding, plural: boolean, toWords: string): string {
  const [is, a] = plural ? ["are", ""] : ["is", "a "];
  const s = plural ? "s" : "";
  const verb = (one: string, many: string) => (plural ? many : one);
  const struck = has(finding, "attacked");
  switch (kind) {
    case "passing_tone":
      return `${is} ${a}passing note${s}, moving on by step in the same direction${toWords}`;
    case "neighboring_tone":
      return `${is} ${a}neighbour note${s}, stepping back${toWords}`;
    case "suspension":
      return `${is} ${a}suspension${s}, ${struck ? "struck again from the note before" : "held over from the chord before"} and falling by step${toWords}`;
    case "embellished_suspension":
      return `${is} ${a}suspension${s}, ${struck ? "struck again from the note before" : "held over from the chord before"} and falling by step only after other notes`;
    case "retardation":
      return `${is} ${a}retardation${s}, ${struck ? "struck again from the note before" : "held over from the chord before"} and rising by step${toWords}`;
    case "appoggiatura":
      return `${is} ${plural ? "" : "an "}appoggiatura${s}, reached by a leap and moving on by step${toWords}`;
    case "escape_tone":
      return `${is} ${plural ? "" : "an "}escape note${s}, reached by step and leaping away the other way${toWords}`;
    case "incomplete_neighbor":
      return `${is} ${plural ? "" : "an "}incomplete neighbour note${s}, reached by step and leaping on${toWords}`;
    case "neighbor_group":
      return `${verb("belongs", "belong")} to a pair of notes that circle the note they decorate, one on either side of it`;
    case "anticipation":
      return `${is} ${plural ? "" : "an "}anticipation${s}, sounding early and then repeated`;
    case "pedal_point":
      return `${is} ${a}pedal note${s}, held on while the chords change around ${verb("it", "them")}`;
  }
}

/**
 * Describes how one nonchord tone moves, and the kind of nonchord tone it is, from what the ornamental
 * dissonance rule found. `targets` names the notes moved to when several notes of one figure are described
 * together: "G♯ and B".
 */
export function noteFigure(finding: RuleFinding, plural = false, targets?: string): NoteFigure {
  const notes = finding.found_notes ?? [];
  const from = notes.find((note) => note.role === "nonchord");
  const to = target(notes, "step_to") ?? target(notes, "moves_to");
  const up = from && to ? to.midi > from.midi : false;
  const toName = targets ?? (to ? noteWords(pitchName(to.name)) : "");
  const toWords = toName ? ` to ${toName}` : "";
  const verb = (one: string, many: string) => (plural ? many : one);
  const conditions = finding.conditions ?? [];
  const named = (bears: string) =>
    conditions.filter((c) => c.bears === bears && PHRASES[c.name] !== undefined);
  const kind = kindOf(finding);
  const fits = kind !== undefined || has(finding, "arrival_figure");
  const argument: Argument = {
    conclusion: fits ? "for" : "against",
    reasons: named(fits ? "for" : "against"),
    concessions: named(fits ? "against" : "for"),
  };
  if (kind)
    return {
      words: kindWords(kind, finding, plural, toWords),
      about: `nonchord_tone.${kind}`,
      argument,
    };
  if (has(finding, "arrival_figure"))
    return {
      words: `${verb("leans", "lean")} on the new bass and ${verb("resolves", "resolve")} by step${toWords}`,
      about: "nonchord_tone.arrival_figure",
      argument,
    };
  const interval = from && to ? Math.abs(to.midi - from.midi) : 0;
  const move = interval > 2 ? verb("leaps", "leap") : verb("steps", "step");
  const motion = !to
    ? `${verb("is", "are")} not followed by another note in ${verb("its", "their")} own part`
    : interval === 0
      ? `${verb("is", "are")} struck again`
      : `${move} ${up ? "up" : "down"}${toWords}`;
  return {
    words: `${motion}, which makes ${verb("it", "them")} none of the usual kinds of decorating note`,
    about: "nonchord_tone.no_kind",
    argument,
  };
}

/** Joins the words of several figures that are alike: "steps straight up to D". */
export function figuresWords(figures: NoteFigure[]): string {
  return listWords([...new Set(figures.map((figure) => figure.words))]);
}

/**
 * Keeps one nonchord-tone finding for each note outside the chord, where a held note is found in several
 * slices: the first that names the note it moves to, or else the first.
 */
export function oneFindingEachNote(found: Located[]): Located[] {
  const byNote = new Map<string, Located>();
  for (const located of found) {
    const note = target(located.finding.found_notes ?? [], "nonchord");
    if (!note) continue;
    const key = `${note.midi} ${note.part} ${note.onset}`;
    const kept = byNote.get(key);
    if (!kept || (!hasTarget(kept) && hasTarget(located))) byNote.set(key, located);
  }
  return [...byNote.values()];
}

function hasTarget(located: Located): boolean {
  const notes = located.finding.found_notes ?? [];
  return target(notes, "step_to") !== undefined || target(notes, "moves_to") !== undefined;
}
