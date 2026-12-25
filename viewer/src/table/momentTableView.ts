import { el } from "../dom/element";
import { noteWords } from "../wording/explanationNotes";
import {
  type MomentTables,
  type TableMoment,
  type TableNote,
  type TableReason,
  type TableRow,
  judgedWords,
  notesOf,
  reasonAt,
} from "./momentTable";

/** What the table asks of the viewer around it. */
export interface TableContext {
  /** Names the place where a slice begins, such as "m. 14, beat 3". */
  placeOf(slice: number): string;
  /** Shows a reason in the score: its notes, or where it names none, the slice at which it was decided. */
  show(notes: TableNote[], slice: number): void;
}

const PASSED = "✓";
const STOPPED = "✗";

/** Builds the table of a moment: a row for each reading considered there and a column for each step it went through. */
export function momentTableView(
  tables: MomentTables,
  moment: TableMoment,
  context: TableContext,
): HTMLElement {
  const steps = tables.steps.map((step) => el("th", "", step.name, { title: step.asks }));
  const head = el("tr", "", [
    el("th", "", "Rank"),
    el("th", "", "Reading"),
    el("th", "", "Chord"),
    ...steps,
  ]);
  const said = el("p", "table-said", SAYS_HOW, { "aria-live": "polite" });
  const body = moment.rows.map((row) => rowView(tables, moment, row, { ...context, said }));
  const others =
    moment.others > 0
      ? `${moment.others} more readings stopped at once, before any interpretation of the music held them. harmo table --all lists them.`
      : "";
  return el("section", "moment-table", [
    el(
      "h2",
      "",
      `Readings considered at ${context.placeOf(moment.slice)}, as heard by ${context.placeOf(moment.given ?? moment.until)}`,
    ),
    said,
    el("div", "table-scroller", [
      el("table", "", [el("thead", "", [head]), el("tbody", "", body)]),
      others ? el("p", "insp-note", others) : null,
    ]),
  ]);
}

const SAYS_HOW =
  "Each reading goes from step to step until one stops it. Press a cell to see its reason, with its notes in the score.";

function rowView(
  tables: MomentTables,
  moment: TableMoment,
  row: TableRow,
  context: TableContext & { said: HTMLElement },
): HTMLElement {
  const reading = tables.readings[row.reading]!;
  const isExpert = moment.experts?.includes(row.reading);
  const name = `${reading.figure} in ${reading.key}`;
  const cells: HTMLElement[] = [];
  for (let step = 0; step < tables.steps.length; step += 1) {
    const reason = reasonAt(tables, row, step);
    // The reason that stops a reading takes the rest of its row, which has nothing more to tell.
    const rest = reason?.stops ? { colspan: String(tables.steps.length - step) } : undefined;
    const button = reason && reasonButton(tables, reason, name, context);
    cells.push(el("td", "", [button ?? throughWords(tables, row, step)], rest));
    if (reason?.stops) break;
  }
  const look = [row.rank ? "offered" : "stopped", isExpert ? "expert" : ""].filter(Boolean);
  return el("tr", look.join(" "), [
    el("td", "rank", row.rank ? String(row.rank) : ""),
    el(
      "th",
      "",
      [
        name,
        isExpert ? el("span", "tag", "expert") : null,
        ...judgedTags(tables, row, context.said),
      ],
      { scope: "row" },
    ),
    el("td", "table-chord", noteWords(reading.notes).replaceAll(" ", "–")),
    ...cells,
  ]);
}

/** Tags a reading with what past rounds' judges found, and gives their reasons when a tag is pressed. */
function judgedTags(tables: MomentTables, row: TableRow, said: HTMLElement): HTMLElement[] {
  return (row.judged ?? []).map((place) => {
    const judged = tables.judged![place]!;
    const words = judgedWords(judged);
    const isWrong = judged.judgements.every((judgement) => judgement.verdict === "wrong");
    const tag = el("button", isWrong ? "tag judged-wrong" : "tag", words, { type: "button" });
    tag.addEventListener("click", () =>
      said.replaceChildren(
        el("b", "", `${judged.named}, ${words}: `),
        judged.judgements.map(({ verdict, reason }) => `${verdict}: ${reason}`).join(" / "),
      ),
    );
    return tag;
  });
}

/** Says once in a row that another reading took the steps before. */
function throughWords(tables: MomentTables, row: TableRow, step: number): HTMLElement {
  const through = row.through === undefined ? undefined : tables.readings[row.through];
  const words = through && step === 0 ? `as ${through.figure} in ${through.key}` : "";
  return el("span", "table-through", words);
}

function reasonButton(
  tables: MomentTables,
  reason: TableReason,
  name: string,
  { said, show }: TableContext & { said: HTMLElement },
): HTMLElement {
  const words = reason.stops ? `${STOPPED} ${reason.short}` : PASSED;
  const button = el("button", reason.stops ? "table-stop" : "table-pass", words, {
    type: "button",
    title: `${tables.steps[reason.step]!.name}: ${reason.says}`,
  });
  button.addEventListener("click", () => {
    const pressed = button.closest("table")?.querySelector(".pressed");
    pressed?.classList.remove("pressed");
    button.classList.add("pressed");
    const source = reason.source === undefined ? "" : ` Rule: ${tables.sources[reason.source]}.`;
    said.replaceChildren(
      el("b", "", `${name}, ${tables.steps[reason.step]!.name.toLowerCase()}: `),
      `${reason.says}.`,
      el("span", "insp-note", source),
    );
    show(notesOf(tables, reason), reason.slice);
  });
  return button;
}
