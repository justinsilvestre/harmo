import type {
  AnalysisDocument,
  CadencePlace,
  KeyChangeReading,
  OfferedKeyChange,
  OfferedMark,
  Place,
  TonicizationReading,
} from "../analysisDocument";
import type { Heard } from "../lanes/heard";
import type { OfferedSelection } from "../selection";
import { cadencesHeldAt } from "./heldCadences";
import { keyChangesHeldAt } from "./heldKeyChanges";
import { endingsHeldAt } from "./heldPhrases";
import { isSameTurn, tonicizationsHeldAt } from "./heldTonicizations";

/** Something that readings offered hear, with its index in its `offered` list. */
export interface IndexedOffered<Mark> {
  mark: OfferedMark<Mark>;
  index: number;
}

/** The marks of what the readings offered hear that a point of view shows, by kind. */
export interface OfferedShown {
  cadences: IndexedOffered<CadencePlace>[];
  endings: IndexedOffered<Place>[];
  keyChanges: IndexedOffered<OfferedKeyChange>[];
  tonicizations: IndexedOffered<TonicizationReading>[];
}

/**
 * Returns what the readings offered hear that a point of view shows. The whole-piece view shows what the
 * reading ranked first at the end does not have. The listener at a slice knows of a mark once the slice after
 * which its readings are judged has passed, and is shown it where the reading held then does not have it.
 */
export function offeredShownAt(document: AnalysisDocument, heard: Heard): OfferedShown {
  const slice = heard?.slice;
  const show = <Mark>(marks: OfferedMark<Mark>[] | undefined, isHeld: (mark: Mark) => boolean) =>
    (marks ?? [])
      .map((mark, index) => ({ mark, index }))
      .filter(({ mark }) =>
        slice === undefined ? !mark.in_top : mark.heard.slice <= slice && !isHeld(mark),
      );
  const at = slice ?? 0;
  const cadences = slice === undefined ? [] : cadencesHeldAt(document, at).map((c) => c.cadence);
  const endings = slice === undefined ? [] : endingsHeldAt(document, at).map((e) => e.ending);
  const changes = slice === undefined ? [] : keyChangesHeldAt(document, at).map((c) => c.change);
  const turns = slice === undefined ? [] : tonicizationsHeldAt(document, at);
  return {
    cadences: show(document.cadences.offered, (mark) =>
      cadences.some((c) => isSameCadence(c, mark)),
    ),
    endings: show(document.phrases.offered, (mark) => endings.some((e) => e.slice === mark.slice)),
    keyChanges: show(document.key_changes?.offered, (mark) =>
      changes.some((change) => isHeardAs(change, mark)),
    ),
    tonicizations: show(document.tonicizations?.offered, (mark) =>
      turns.some(({ tonicization }) => isSameTurn(tonicization, mark)),
    ),
  };
}

/** Reports whether two cadences arrive at the same place with the same kind in the same key. */
export function isSameCadence(a: CadencePlace, b: CadencePlace): boolean {
  return a.slice === b.slice && a.kind === b.kind && a.key === b.key;
}

/** Reports whether a key change is one hearing of an offered one: between the same keys, where the new one may begin. */
export function isHeardAs(change: KeyChangeReading, offered: OfferedKeyChange): boolean {
  const isBetweenSameKeys = change.from === offered.from && change.to === offered.to;
  return isBetweenSameKeys && isWithin(offered, change.time, change.time);
}

/** Reports whether the new key of an offered key change may begin somewhere from one time to another. */
function isWithin(offered: OfferedKeyChange, from: number, to: number): boolean {
  return offered.time <= to && from <= offered.until.time;
}

/** How far apart, in quarter notes, a key change and another hearing of it may lie to count as at the same place. */
const NEAR = 8;

/** Returns the offered marks that hear a key change between the same keys near another, or a tonicization in its place. */
export function offeredNearKeyChange(
  shown: OfferedShown,
  change: KeyChangeReading,
): {
  keyChanges: IndexedOffered<OfferedKeyChange>[];
  tonicizations: IndexedOffered<TonicizationReading>[];
} {
  const isNear = (time: number) => Math.abs(time - change.time) <= NEAR;
  return {
    keyChanges: shown.keyChanges.filter(
      ({ mark }) =>
        mark.from === change.from &&
        mark.to === change.to &&
        isWithin(mark, change.time - NEAR, change.time + NEAR),
    ),
    tonicizations: shown.tonicizations.filter(
      ({ mark }) => mark.home === change.from && mark.key === change.to && isNear(mark.start),
    ),
  };
}

/**
 * Returns the offered marks that hear a tonicization otherwise: as a change of key toward the key it turns to,
 * within the stretch, or as a turn toward another key from the same place.
 */
export function offeredNearTurn(
  shown: OfferedShown,
  turn: TonicizationReading,
  end: number,
): {
  keyChanges: IndexedOffered<OfferedKeyChange>[];
  tonicizations: IndexedOffered<TonicizationReading>[];
} {
  return {
    keyChanges: shown.keyChanges.filter(
      ({ mark }) =>
        mark.from === turn.home &&
        mark.to === turn.key &&
        turn.start <= mark.time &&
        mark.time < end,
    ),
    tonicizations: shown.tonicizations.filter(
      ({ mark }) => mark.start === turn.start && !isSameTurn(mark, turn),
    ),
  };
}

/** Returns the marks of one kind that a point of view shows, for the kind of an offered selection. */
export function shownOfKind(
  shown: OfferedShown,
  kind: OfferedSelection["kind"],
): IndexedOffered<CadencePlace | Place | OfferedKeyChange | TonicizationReading>[] {
  if (kind === "offeredCadence") return shown.cadences;
  if (kind === "offeredPhrase") return shown.endings;
  if (kind === "offeredKeyChange") return shown.keyChanges;
  return shown.tonicizations;
}

/** Reports whether a point of view shows the offered mark that a selection names. */
export function isOfferedShown(
  document: AnalysisDocument,
  heard: Heard,
  selection: OfferedSelection,
): boolean {
  const shown = shownOfKind(offeredShownAt(document, heard), selection.kind);
  return shown.some(({ index }) => index === selection.mark);
}
