import type { Against, AgainstReason, Standing } from "../analysisDocument";
import { noteWords } from "./explanationNotes";
import { listWords } from "./grammar";
import { keyWords } from "./keyWords";

/** Each thing that speaks against a reading's chord, in a few words with its amount, in the order in which they are added up. */
export function againstWords(order: Standing[]): string[] {
  const against = order.find((standing) => standing.against)?.against ?? [];
  const told = new Set<Against>();
  return against.flatMap((one) => {
    if (told.has(one)) return [];
    const alike = against.filter(({ about }) => groupOf(about) === groupOf(one.about));
    alike.forEach((other) => told.add(other));
    const amount = alike.reduce((sum, other) => sum + other.amount, 0);
    return [`${WORDS[groupOf(one.about)](one, order)} (${decimal(amount)})`];
  });
}

/** A number with at most one decimal: "2", "3.5". */
export function decimal(amount: number): string {
  return `${Math.round(amount * 10) / 10}`;
}

/** Reasons that count for one and the same thing are told together, under the first of them. */
const TOGETHER: Partial<Record<AgainstReason, Group>> = {
  decorating_missing: "decorating",
  decorated_triad: "decorating",
  incomplete_later: "incomplete",
};

type Group = Exclude<AgainstReason, "decorating_missing" | "decorated_triad" | "incomplete_later">;

function groupOf(about: AgainstReason): Group {
  return TOGETHER[about] ?? (about as Group);
}

const WORDS: Record<Group, (against: Against, order: Standing[]) => string> = {
  outside: (one) => `${named(one)} ${isOne(one) ? "is" : "are"} outside it`,
  steps_on: (one) =>
    isOne(one)
      ? `${named(one)} is outside it but moves on by step to one of its notes, so it counts for less than another note would`
      : `${named(one)} are outside it but move on by step to one of its notes, so they count for less than other notes would`,
  decorating: (one, order) => {
    const isSeventh = !!found(order, "order.chord_tones")?.decorating?.length;
    const again = isSeventh ? ", and once more since it is the seventh" : "";
    return `${named(one)} belongs to the seventh chord but only decorates a simpler one, so it counts as a note outside the chord and as a missing one${again}`;
  },
  incomplete: () =>
    "not every note of the seventh chord sounds, which counts twice against hearing a seventh chord",
  unresolved: (one) => `${named(one)}, its seventh, does not move down by step`,
  unconvincing: (one) =>
    `${named(one)} ${isOne(one) ? "sounds" : "sound"} at the start of the beat outside the chord and ${isOne(one) ? "does" : "do"} not each time move straight on by step, so ${isOne(one) ? "it counts" : "they count"} once more`,
  missing: (one) =>
    `${named(one)} ${isOne(one) ? "belongs to the chord but does" : "belong to the chord but do"} not sound here`,
  six_four: () => "the chord is no more stable than a six-four",
  essential_notes: (_, order) => {
    const triad = found(order, "order.essential_notes")?.notes ?? [];
    return `it leaves out a note of ${listWords(triad.map(noteWords))}, the triad left without the passing and neighbour notes, which counts once more`;
  },
  bass: (_, order) => {
    const { bass, lowest, beneath, sounding } = found(order, "order.bass")!;
    if (sounding)
      return `its bass is ${noteWords(bass!)}, which only the music around the moment shows to be the bass, while ${noteWords(sounding)} is in the bass now, and the chord can be heard over that note too`;
    if (beneath)
      return `its bass is ${noteWords(bass!)}, though the chord began on ${noteWords(beneath)}, a low note that still counts as its bass, since the higher notes after it only fill in the chord`;
    return `its bass is ${noteWords(bass!)}, though ${noteWords(lowest!)} is the lowest note at the start of the beat`;
  },
  around_outside: (one) =>
    `around the moment, notes outside it are heard ${timesWords(one.times)} on average`,
  around_missing: (one) =>
    `around the moment, ${decimal(one.times)} of its own notes ${one.times === 1 ? "is" : "are"} missing on average`,
  returning: (one) =>
    `${named(one)} are heard as one chord just before and again just after, so another chord here means a change of chord and a change back`,
  over_dominant: (one) =>
    `the dominant, ${named(one)}, is heard elsewhere over this bass note, its root, so another chord here means a change of chord and a change back`,
  cadence_dominant: (one) =>
    `the bass goes on from here to the tonic, as at a cadence, where the dominant, ${named(one)}, stands over its root, so another chord here means a change of chord and a change back`,
  cadence_tonic: (one) =>
    `the dominant has just gone to ${named(one)} in the bass, as at a cadence, where the tonic chord follows, so another chord here means a change of chord and a change back`,
  steps: ({ times, in_key }) => {
    const [key, place] = in_key!;
    const likeliest = `${keyWords(key)}, the likeliest key`;
    const count = `${STEPS[times] ?? times} ${times === 1 ? "step" : "steps"}`;
    return `in ${likeliest}, ${PLACES[place]}, ${count} from the tonic chord`;
  },
};

/** What a chord other than the tonic is in the likeliest key. */
const PLACES: Record<string, string> = {
  pulling: "it holds the leading tone, which pulls to the tonic",
  neutral: "it lacks the leading tone",
  settled: "its leading tone is settled and hardly pulls to the tonic",
  applied: "it pulls to another chord than the tonic",
  foreign: "it is a foreign chord",
};

const STEPS = ["no", "one", "two", "three", "four", "five"];

function timesWords(times: number): string {
  if (times === 1) return "once";
  return times === 2 ? "twice" : `${decimal(times)} times`;
}

function named(against: Against): string {
  return listWords((against.notes ?? []).map(noteWords));
}

function isOne(against: Against): boolean {
  return against.notes?.length === 1;
}

function found(order: Standing[], comparison: string): Standing | undefined {
  return order.find((standing) => standing.comparison === comparison);
}
