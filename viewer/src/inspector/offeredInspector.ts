import type {
  CadencePlace,
  KeyChangeReading,
  OfferedHearer,
  OfferedMark,
  Place,
  TonicizationReading,
} from "../analysisDocument";
import { el } from "../dom/element";
import {
  type IndexedOffered,
  offeredNearKeyChange,
  offeredNearTurn,
  offeredShownAt,
  shownOfKind,
} from "../listening/offeredMarks";
import type { OfferedSelection } from "../selection";
import { capitalized } from "../wording/grammar";
import {
  OFFERED_MEANING,
  hearerWords,
  heardByWords,
  offeredCadenceWords,
  offeredKeyChangeWords,
  offeredKnownSentence,
  offeredStatusSentence,
  offeredTurnWords,
} from "../wording/offeredWords";
import type { TimedPlace } from "../wording/placeWords";
import { MODULATION_DIFFERENCE } from "../wording/tonicizationWords";
import type { InspectorContext } from "./inspectorContext";
import { section } from "./parts";

type AnyMark = CadencePlace | Place | KeyChangeReading | TonicizationReading;

/** Something that readings offered hear, as the inspector names it. */
export interface OfferedEntry {
  selection: OfferedSelection;
  mark: OfferedMark<AnyMark>;
}

/**
 * Builds the inspector for something that readings offered hear and the reading shown does not: what they hear
 * and where, which readings hear it, whether the readings offered there differ on it, and from when the listener
 * knows of it.
 */
export function offeredInspector(context: InspectorContext, selection: OfferedSelection): Node[] {
  const heard = context.heard();
  const shown = shownOfKind(offeredShownAt(context.document, heard), selection.kind);
  const mark = shown.find(({ index }) => index === selection.mark)?.mark;
  if (!mark) return [];
  const words = markWords({ selection, mark });
  const place = context.place(placeOf(mark));
  const status = offeredStatusSentence(mark.status);
  const final = heard ? "" : " The reading ranked first at the end does not hear it so.";
  const meaning = [el("p", "", OFFERED_MEANING)];
  if (selection.kind === "offeredKeyChange" || selection.kind === "offeredTonicization")
    meaning.push(el("p", "", MODULATION_DIFFERENCE));
  return [
    el("h2", "", capitalized(words)),
    el("p", "insp-place", `${capitalized(words)} at ${place}`),
    el("p", "insp-status", `${capitalized(heardByWords(mark.heard_by))}.${status}${final}`),
    section(
      "Readings that hear it",
      mark.heard_by.map((hearer) => hearerRow(hearer)),
    ),
    section("When the listener knows of it", [
      el("p", "", offeredKnownSentence(context.place(givenPlace(context, mark.heard)))),
    ]),
    section("What these marks are", meaning),
  ];
}

/** Returns the place that must have been heard before what is read from the states held after a place can be given. */
function givenPlace({ document }: InspectorContext, held: Place): TimedPlace {
  const given = document.slices?.[document.slices[held.slice]?.given_slice ?? held.slice];
  return given ? { time: given.start, measure: given.measure } : held;
}

function hearerRow(hearer: OfferedHearer): HTMLElement {
  return el("div", "offer static", [
    el("span", "name", capitalized(hearerWords(hearer))),
    hearer.recalled ? el("span", "value", "as first heard") : null,
  ]);
}

/**
 * Builds the section of an inspector that names what else the readings offered hear at the same place,
 * each with a link to its own inspector, or nothing when they hear nothing else there.
 */
function offeredHereSection(
  context: InspectorContext,
  entries: OfferedEntry[],
): HTMLElement | null {
  if (entries.length === 0) return null;
  return section(
    "Also heard by readings offered here",
    entries.map((entry) => {
      const open = el("button", "link", capitalized(markWords(entry)), { type: "button" });
      open.addEventListener("click", () => context.select(entry.selection));
      const where = context.place(placeOf(entry.mark));
      return el("p", "", [open, `, at ${where}: ${heardByWords(entry.mark.heard_by)}.`]);
    }),
    "The readings offered here may hear this place in more than one way.",
  );
}

/** Builds the section on the other cadences that readings offered hear arriving at the same slice. */
export function offeredCadencesSection(
  context: InspectorContext,
  slice: number,
): HTMLElement | null {
  const shown = offeredShownAt(context.document, context.heard()).cadences;
  const here = shown.filter(({ mark }) => mark.slice === slice);
  return offeredHereSection(context, entriesOf("offeredCadence", here));
}

/** Builds the section on how offered readings hear a key change otherwise: elsewhere, or as a tonicization. */
export function offeredKeyChangeSection(
  context: InspectorContext,
  change: KeyChangeReading,
): HTMLElement | null {
  const near = offeredNearKeyChange(offeredShownAt(context.document, context.heard()), change);
  return offeredHereSection(context, [
    ...entriesOf("offeredKeyChange", near.keyChanges),
    ...entriesOf("offeredTonicization", near.tonicizations),
  ]);
}

/** Builds the section on how offered readings hear a tonicization otherwise: as a change of key, or another turn. */
export function offeredTurnSection(
  context: InspectorContext,
  turn: TonicizationReading,
  end: number,
): HTMLElement | null {
  const near = offeredNearTurn(offeredShownAt(context.document, context.heard()), turn, end);
  return offeredHereSection(context, [
    ...entriesOf("offeredKeyChange", near.keyChanges),
    ...entriesOf("offeredTonicization", near.tonicizations),
  ]);
}

/** Lists indexed offered marks as entries of one kind. */
function entriesOf(
  kind: OfferedSelection["kind"],
  found: IndexedOffered<AnyMark>[],
): OfferedEntry[] {
  return found.map(({ mark, index }) => ({
    selection: { kind, mark: index } as OfferedSelection,
    mark,
  }));
}

/** Names what an offered mark hears, to stand in a sentence. */
function markWords({ selection, mark }: OfferedEntry): string {
  if (selection.kind === "offeredCadence") return offeredCadenceWords(mark as CadencePlace);
  if (selection.kind === "offeredPhrase") return "a phrase ending";
  if (selection.kind === "offeredKeyChange") return offeredKeyChangeWords(mark as KeyChangeReading);
  return offeredTurnWords(mark as TonicizationReading);
}

function placeOf(mark: AnyMark): { time: number; measure: string } {
  return "start" in mark ? { time: mark.start, measure: mark.measure } : mark;
}
