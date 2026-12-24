import { momentTableView } from "../table/momentTableView";
import { type MomentTables, type TableNote, readMomentTables } from "../table/momentTable";
import { xAtTime } from "../timeAxis";
import { revealRange } from "../view/stripView";
import { NOTES_EVENT } from "./noteHighlight";
import { placeIn } from "./piece";
import type { Viewer } from "./viewer";

/** Opens the table of the moment at the playhead under the strip, or closes it. */
export function toggleTable(viewer: Viewer): void {
  const { drawer, tableButton, root } = viewer.parts;
  if (!viewer.piece.tables) return;
  drawer.hidden = !drawer.hidden;
  tableButton.setAttribute("aria-pressed", String(!drawer.hidden));
  root.classList.toggle("with-table", !drawer.hidden);
  if (drawer.hidden) mark(root, []);
  showTable(viewer);
}

/** Brings the open table up to the moment at the playhead. */
export function showTable(viewer: Viewer): void {
  const { drawer, root } = viewer.parts;
  const { tables } = viewer.piece;
  if (drawer.hidden || !tables) return;
  if (!viewer.state.tables) {
    drawer.textContent = "Reading the table…";
    void loadTables(viewer, tables);
    return;
  }
  const moment =
    viewer.state.tables.moments[viewer.state.position] ?? viewer.state.tables.moments.at(-1);
  if (!moment || drawer.dataset.slice === String(moment.slice)) return;
  drawer.dataset.slice = String(moment.slice);
  mark(root, []);
  const timeOf = (slice: number) => viewer.piece.analysis.slices?.[slice]?.start ?? 0;
  const table = momentTableView(viewer.state.tables, moment, {
    placeOf: (slice) => placeIn(viewer.piece, { time: timeOf(slice), measure: "" }),
    show: (notes, slice) => {
      mark(root, notes);
      const times = notes.length > 0 ? notes.map((note) => note.onset) : [timeOf(slice)];
      const place = (time: number) => xAtTime(viewer.state.axis, time);
      const range = { left: place(Math.min(...times)), right: place(Math.max(...times)) };
      revealRange(viewer.parts.strip, range);
    },
  });
  drawer.replaceChildren(table);
}

async function loadTables(viewer: Viewer, tables: string | MomentTables): Promise<void> {
  viewer.state.tables = typeof tables === "string" ? await readMomentTables(tables) : tables;
  showTable(viewer);
}

function mark(root: HTMLElement, notes: TableNote[]): void {
  root.dispatchEvent(new CustomEvent(NOTES_EVENT, { detail: notes }));
}
