import type { FoundNote } from "../analysisDocument";
import { noteKey } from "../score/engraveScore";
import type { Viewer } from "./viewer";

/** The event by which the inspector asks for notes of the score to be marked; an empty list clears the marks. */
export const NOTES_EVENT = "harmo-notes";

/** Marks in the drawn score the notes that the inspector names, while the reader points at its sentence. */
export function listenForNoteHighlights(viewer: Viewer): void {
  viewer.parts.root.addEventListener(NOTES_EVENT, (event) => {
    const host = viewer.parts.strip.scoreHost;
    for (const marked of host.querySelectorAll(".note-found"))
      marked.classList.remove("note-found");
    const drawn = viewer.state.drawn;
    if (!drawn) return;
    for (const note of (event as CustomEvent<Pick<FoundNote, "name" | "onset">[]>).detail) {
      const parts = /^([A-G])[#bx-]*(-?\d+)$/.exec(note.name);
      if (!parts) continue;
      const ids = drawn.engraved.noteIds.get(noteKey(note.onset, parts[1]!, parts[2]!)) ?? [];
      for (const id of ids) host.querySelector(`#${CSS.escape(id)}`)?.classList.add("note-found");
    }
  });
}
