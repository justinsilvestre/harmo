// What the step-through view of a page shows at a place of the playhead, read for comparing two pages.

/** What a label of the main line says or looks like, which the step-through view must not show. */
const FINAL_WORDS =
  /revised later|only later|final reading|whole piece is heard|ranked first at the end|main line|harmo.s reading ranked first|what replaced/i;

/**
 * Moves the playhead of a page to a slice and reads what the page shows there, by name:
 * each label of harmo's lanes, each mark on the map, and the inspector opened on the last label of each row.
 * It also lists whatever the lanes show that belongs to the reading ranked first at the end.
 * The expert lanes are left out: they show the expert's analysis of the whole piece.
 */
export function readListening(page, place) {
  return page.evaluate(
    ({ time, finalWords }) => {
      const viewer = window.harmoViewer;
      viewer.showFinalReading(false);
      viewer.select(null);
      viewer.setPlayhead(time);
      const lanes = [...document.querySelectorAll(".lanes .lane:not(.lane-expert)")];
      const looks = (box) =>
        [...box.classList].filter((name) => !["box-flash", "selected"].includes(name)).join(".");
      // A cadence, ending, pivot chord or tonicization is selected by its place in the document's list
      // of all that were ever held. That number names it to the page only, so it is left out.
      const selects = (box) =>
        (box.dataset.key ?? "no selection").replace(
          /^(held-(?:cadence|phrase|pivot|tonicization))-\d+$/,
          "$1",
        );
      const shown = {};
      const finalMarks = [];
      const lastOfRows = [];
      for (const lane of lanes) {
        const name = lane.querySelector(".lane-name").firstChild.textContent;
        [...lane.querySelectorAll(".lane-row")].forEach((row, index) => {
          const boxes = [...row.querySelectorAll(".box")];
          for (const box of boxes) {
            const label = `${name} row ${index + 1} at ${box.dataset.start}: ${box.dataset.label}`;
            shown[`${label} (${selects(box)})`] = [
              `to ${box.dataset.end}`,
              looks(box),
              box.title,
            ].join(" | ");
            if (
              box.matches(".box-revised, .box-ghost") ||
              new RegExp(finalWords, "i").test(box.title)
            )
              finalMarks.push(`${label} shows a mark of hindsight: ${box.title}`);
          }
          // A row left empty is kept for the height of the lane and shows nothing.
          const open = row.querySelectorAll(".q-tab").length;
          if (boxes.length + open > 0)
            shown[`${name} row ${index + 1}: marks of open labels`] = String(open);
          const last = boxes.filter((box) => box.dataset.key).at(-1);
          if (last) lastOfRows.push({ label: `${name} row ${index + 1}`, box: last });
        });
      }
      [...document.querySelectorAll(".map-content > div")].forEach((row) => {
        const marks = [...row.children].map((mark) => `${mark.className}: ${mark.title}`);
        shown[`map ${row.className}`] = marks.join(" ; ");
      });
      for (const { label, box } of lastOfRows) {
        const key = selects(box);
        box.click();
        const panel = document.querySelector(".inspector");
        shown[`inspector on ${label} (${key})`] = panel.hidden ? "closed" : panel.innerHTML;
        const said = new RegExp(`.{0,60}(${finalWords}).{0,60}`, "i").exec(panel.textContent);
        if (said)
          finalMarks.push(`the inspector on ${label} (${key}) speaks of hindsight: ${said[0]}`);
      }
      viewer.select(null);
      return { shown, finalMarks };
    },
    { time: place.start, finalWords: FINAL_WORDS.source },
  );
}
