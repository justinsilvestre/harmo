import type { Condition, FoundNote, RuleFinding } from "../analysisDocument";
import { listWords, withArticle } from "./grammar";
import { noteWords, onsetsWords } from "./explanationNotes";
import type { ExplanationInput, Located } from "./explanationTypes";

/**
 * Says in plain words what a rule found, for a rule that has no wording of its own: where, the notes it names
 * with the role it gave each, and the values it measured, with the
 * conditions that bear each way on the reading that holds it: "At m. 3, beat 1, key.melody_scale found a melody
 * note: F4 in the melody, as in scale, with degree 3, since “in scale” applied."
 */
export function findingWords(input: ExplanationInput, located: Located): string {
  const { finding } = located;
  const notes = (finding.found_notes ?? []).map(noteRoleWords);
  const values = Object.entries(finding.values ?? {})
    .filter(([name]) => name !== "last_slice")
    .map(([name, value]) => `${plainWords(name)} ${valueWords(value)}`);
  const what = [
    notes.length > 0 ? listWords(notes) : "",
    values.length > 0 ? `with ${listWords(values)}` : "",
  ];
  const details = what.filter((part) => part !== "").join(", ");
  const found = `${finding.rule} found ${withArticle(plainWords(finding.kind))}${details ? `: ${details}` : ""}`;
  const place = placeWords(input, finding);
  const opening = place ? `${place}, ${found}` : `The rule ${found}`;
  return `${opening}${conditionsWords(finding.conditions ?? [])}.`;
}

/** Writes a name of a finding's kind, value, role or condition in plain words: "in_scale" as "in scale". */
export function plainWords(name: string): string {
  return name.replaceAll("_", " ");
}

/** Gives the conditions that bear for the reading as reasons and those that bear against it as concessions. */
function conditionsWords(conditions: Condition[]): string {
  const way = "for";
  const named = (list: Condition[]) => listWords(list.map((c) => `“${plainWords(c.name)}”`));
  const reasons = conditions.filter((c) => c.bears === way);
  const concessions = conditions.filter((c) => c.bears !== way && c.bears !== "neither");
  const noted = conditions.filter((c) => c.bears === "neither");
  const parts = [
    reasons.length > 0 ? `, since ${named(reasons)} applied` : "",
    concessions.length > 0 ? `, although ${named(concessions)} applied` : "",
    noted.length > 0 ? `, noting ${named(noted)}` : "",
  ];
  return parts.join("");
}

function noteRoleWords(note: FoundNote): string {
  return `${noteWords(note.name)}${note.melody ? " in the melody" : ""}, as ${plainWords(note.role)}`;
}

/** Names where a finding is, or the stretch it stands for when it merges a run of slices alike. */
function placeWords(input: ExplanationInput, finding: RuleFinding): string {
  const at = (slice: number | undefined) => {
    const time = slice === undefined ? undefined : input.timeOf?.(slice);
    return time === undefined ? "" : onsetsWords(input, [time], true);
  };
  const first = at(finding.slice);
  const last = at(finding.values?.last_slice as number | undefined);
  if (!first) return "";
  return last ? `From ${first} to ${last}` : `At ${first}`;
}

function valueWords(value: unknown): string {
  if (typeof value === "number") return numberWords(value);
  if (typeof value === "boolean") return value ? "yes" : "no";
  if (Array.isArray(value)) return listWords(value.map(valueWords));
  return typeof value === "object" && value !== null ? JSON.stringify(value) : String(value);
}

function numberWords(value: number): string {
  return String(Math.round(value * 100) / 100);
}
