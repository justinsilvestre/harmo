import "./styles.css";
import type { AnalysisDocument } from "./analysisDocument";
import type { ExpertDocument } from "./expertDocument";
import { type ViewerHandle, type ViewerInput, mount } from "./mountViewer";
import type { ScoreOutline } from "./scoreOutline";

export { mount };
export type { ViewerHandle, ViewerInput };

declare global {
  interface Window {
    /** The viewer of a page that `harmo view` wrote. */
    harmoViewer?: ViewerHandle;
  }
}

/** Mounts the viewer on the data that a page written by `harmo view` carries. */
function mountFromPage(): void {
  const container = document.getElementById("harmo-viewer");
  const analysis = readJson<AnalysisDocument>("harmo-analysis");
  if (!container || !analysis) return;
  const score = document.getElementById("harmo-score");
  const base64 = score?.textContent?.trim();
  const viewer = mount(container, {
    analysis,
    expert: readJson<ExpertDocument>("harmo-expert"),
    outline: readJson<ScoreOutline>("harmo-outline"),
    score: base64 ? { base64, compressed: score?.dataset.compressed === "true" } : undefined,
    tables: document.getElementById("harmo-table")?.textContent || undefined,
    verovioUrl: readJson<{ verovio?: string }>("harmo-settings")?.verovio,
  });
  window.harmoViewer = viewer;
  // The page is the viewer's alone, so the keys work before anything in it has the focus.
  document.addEventListener("keydown", (event) => {
    if (event.target === document.body) viewer.handleKey(event);
  });
}

function readJson<Value>(id: string): Value | undefined {
  const text = document.getElementById(id)?.textContent;
  return text ? (JSON.parse(text) as Value) : undefined;
}

mountFromPage();
