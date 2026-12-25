import type { HeldSegment } from "../analysisDocument";
import { el } from "../dom/element";
import type { Heard } from "../lanes/heard";
import { cadencesHeldAt } from "../listening/heldCadences";
import { givenSlice, segmentAt } from "../listening/listening";
import { PIVOT_MEANING, pivotStatusSentence } from "../wording/pivotWords";
import {
  cadenceArrivalWords,
  cadenceNameWords,
  cadenceWords,
  readingInKey,
} from "../wording/readingWords";
import {
  MODULATION_DIFFERENCE,
  TONICIZATION_MEANING,
  turnStatusSentence,
  turnTitle,
} from "../wording/tonicizationWords";
import type { InspectorContext } from "./inspectorContext";
import {
  offeredCadencesSection,
  offeredKeyChangeSection,
  offeredTurnSection,
} from "./offeredInspector";
import { section } from "./parts";

const FINAL_ONLY =
  "What each rule found is recorded once the whole piece has been heard, not at each moment.";

/** Something of the reading held at the playhead, with the place from which the listener has known of it in the present run. */
interface HeldMark<Mark> {
  mark: Mark;
  heard: NonNullable<Heard>;
  since: string;
}

/** Finds a held cadence, ending, key change or tonicization that the listener holds at the playhead. */
function heldMark<Mark extends { moments: [number, number][] }>(
  context: InspectorContext,
  mark: Mark | undefined,
): HeldMark<Mark> | undefined {
  const heard = context.heard();
  const run =
    heard && mark?.moments.find(([first, last]) => first <= heard.slice && heard.slice <= last);
  if (!heard || !mark || !run) return undefined;
  const slice = heard.listening.slices[givenSlice(heard.listening, run[0])]!;
  return { mark, heard, since: context.place({ time: slice.start, measure: slice.measure }) };
}

/** Builds the inspector for a cadence as the listener holds it at the playhead. */
export function heldCadenceInspector(context: InspectorContext, index: number): Node[] {
  const found = heldMark(context, context.document.cadences.held?.[index]);
  if (!found) return [];
  const { mark: cadence, heard, since } = found;
  const segments = heard.listening.held[heard.slice] ?? [];
  const arrival = segments.findIndex((s) => s.start <= cadence.time && cadence.time < s.end);
  const chords = segments.slice(Math.max(0, arrival - 1), arrival + 1);
  return [
    el("h2", "", cadenceWords(cadence)),
    el("p", "insp-place", cadenceArrivalWords(cadence.kind, context.place(cadence))),
    el("p", "insp-status", `The listener hears a cadence here, and has done since ${since}.`),
    section("Chords as the listener hears them", [
      el(
        "table",
        "chords",
        chords.map((chord) => chordRow(context, chord, cadence.key)),
      ),
    ]),
    section("Rules", [el("p", "insp-note", FINAL_ONLY)]),
    offeredCadencesSection(context, cadence.slice),
  ].filter((node): node is HTMLElement => node !== null);
}

function chordRow(context: InspectorContext, chord: HeldSegment, key: string): HTMLElement {
  const { reading } = chord;
  return el("tr", "", [
    el("td", "figure", reading.key === key ? reading.figure : readingInKey(reading)),
    el("td", "place", context.place({ time: chord.start, measure: "" })),
  ]);
}

/** Builds the inspector for a phrase ending as the listener holds it at the playhead. */
export function heldPhraseInspector(context: InspectorContext, index: number): Node[] {
  const found = heldMark(context, context.document.phrases.held?.[index]);
  if (!found) return [];
  const { mark: ending, heard, since } = found;
  const cadence = cadencesHeldAt(context.document, heard.slice).find(
    (held) => held.cadence.slice === ending.slice,
  )?.cadence;
  const arrival = cadence ? ` ${cadenceNameWords(cadence)} arrives here.` : "";
  return [
    el("h2", "", "Phrase ending"),
    el("p", "insp-place", `The phrase ends at ${context.place(ending)}.${arrival}`),
    el("p", "insp-status", `The listener hears a phrase end here, and has done since ${since}.`),
    section("Rules", [el("p", "insp-note", FINAL_ONLY)]),
  ];
}

/** Builds the inspector for a pivot chord as the listener holds it at the playhead. */
export function heldPivotInspector(context: InspectorContext, index: number): Node[] {
  const found = heldMark(context, context.document.key_changes?.held[index]);
  if (!found?.mark.pivot) return [];
  const { mark: change, since } = found;
  return [
    el("h2", "", change.pivot!.label),
    el("p", "insp-place", `Pivot chord at ${context.place(change.pivot!)}`),
    el("p", "insp-status", pivotStatusSentence(change)),
    section("When the listener heard it", [
      el("p", "", `The listener has heard this chord as the pivot since ${since}.`),
    ]),
    section("What a pivot chord is", [el("p", "", PIVOT_MEANING)]),
    offeredKeyChangeSection(context, change),
  ].filter((node): node is HTMLElement => node !== null);
}

/** Builds the inspector for a tonicization as the listener holds it at the playhead. */
export function heldTonicizationInspector(context: InspectorContext, index: number): Node[] {
  const found = heldMark(context, context.document.tonicizations?.held[index]);
  if (!found) return [];
  const { mark: turn, heard, since } = found;
  const end = segmentAt(heard.listening.held[heard.slice] ?? [], turn.last)?.end ?? turn.last;
  const from = context.place({ time: turn.start, measure: turn.measure });
  return [
    el("h2", "", turnTitle(turn)),
    el("p", "insp-place", `From ${from}`),
    el("p", "insp-status", turnStatusSentence(turn)),
    section("When the listener heard it", [
      el("p", "", `The listener has heard this stretch as a tonicization since ${since}.`),
    ]),
    section("What a tonicization is", [
      el("p", "", TONICIZATION_MEANING),
      el("p", "", MODULATION_DIFFERENCE),
    ]),
    offeredTurnSection(context, turn, end),
  ].filter((node): node is HTMLElement => node !== null);
}
