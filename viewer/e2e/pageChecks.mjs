// Checks that run inside a page written by `harmo view`. Each returns plain data for the report.

/**
 * The words of the engine's search that the main view must not show.
 * "Offered" is not among them: the readings offered are what the view is about, and its texts say so.
 */
export const ENGINE_TERMS = /\b(beam|hypothes[ie]s|slices?|shortfall|pruned)\b/i;

/** Returns the engine terms found in the main view's text and hover texts. */
export function findEngineTerms(page) {
  return page.evaluate((source) => {
    const pattern = new RegExp(source, "i");
    const main = [...document.querySelectorAll(".top-bar, .strip-column")];
    const texts = main.flatMap((root) => [
      root.textContent,
      ...[...root.querySelectorAll("[title]")].map((element) => element.title),
      ...[...root.querySelectorAll("[aria-label]")].map((element) =>
        element.getAttribute("aria-label"),
      ),
    ]);
    return texts.filter((text) => pattern.test(text)).map((text) => text.slice(0, 80));
  }, ENGINE_TERMS.source);
}

/**
 * Measures how far each label starts from the notes that begin at its time.
 * The notes' times come straight from the engraver and their positions from the drawn page,
 * so this does not rely on the viewer's own mapping from time to position.
 * It also compares each span's measure number with the number of the drawn measure it lies under.
 */
export function measureAlignment(page) {
  return page.evaluate(() => {
    const drawn = window.harmoViewer.drawnScore();
    const analysis = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const host = document.querySelector(".score-host");
    // Times are compared to the nearest 4096th of a quarter note: the engine's sums of tuplets are not exact.
    const rounded = (time) => Math.round(time * 4096);
    const noteLefts = new Map();
    for (const entry of drawn.engraved.timemap) {
      const lefts = (entry.on ?? []).map((id) => {
        const note = host.querySelector(`#${CSS.escape(id)}`);
        return (note.querySelector(".notehead") ?? note).getBoundingClientRect().left;
      });
      if (lefts.length > 0) noteLefts.set(rounded(entry.qstamp), lefts);
    }
    const measures = [...host.querySelectorAll(".measure")].map((measure) => {
      // The staff lines give the measure's extent: words sung under the staff can reach past its barline.
      const lines = measure.querySelector(".staff > path") ?? measure.querySelector(".staff");
      const staff = lines.getBoundingClientRect();
      return {
        left: staff.left,
        right: staff.right,
        number: drawn.engraved.measureNumbers.get(measure.id),
      };
    });
    const deviation = (left, time) => {
      const lefts = noteLefts.get(rounded(time));
      return lefts ? Math.min(...lefts.map((noteLeft) => Math.abs(noteLeft - left))) : null;
    };
    const measureUnder = (left) =>
      measures.find((m) => m.left - 1 <= left + 4 && left + 4 < m.right)?.number;
    const spans = [...document.querySelectorAll(".lane-numerals .lane-row:first-child .box")].map(
      (box, index) => {
        const left = box.getBoundingClientRect().left;
        const segment = analysis.segments[index];
        return {
          time: segment.start,
          measure: segment.measure,
          drawnMeasure: measureUnder(left),
          deviation: deviation(left, segment.start),
        };
      },
    );
    const marks = (lane) =>
      [...document.querySelectorAll(`.lane-${lane} .box-mark`)].map((mark) => {
        const time = Number(mark.dataset.time);
        return { time, deviation: deviation(mark.getBoundingClientRect().left, time) };
      });
    // The axis holds on to the notes drawn in time order. Beside an ornament drawn before its beat it has
    // no note at the beat itself, and an expert label that begins there is placed between its neighbours.
    const anchored = new Set(drawn.axis.anchors.map((anchor) => rounded(anchor.time)));
    const expert = [...document.querySelectorAll(".lane-expert .look-expert-numeral")].map(
      (box) => {
        const time = Number(box.dataset.start);
        const left = box.getBoundingClientRect().left;
        return { time, deviation: anchored.has(rounded(time)) ? deviation(left, time) : null };
      },
    );
    return {
      spans,
      cadences: marks("cadences"),
      phrases: marks("phrases"),
      expert,
      measures: measures.length,
    };
  });
}

/**
 * Counts what the page's expert document holds and what the expert lanes show of it,
 * or returns null for a page without expert analyses.
 */
export function countExpert(page) {
  return page.evaluate(() => {
    const text = document.getElementById("harmo-expert")?.textContent;
    if (!text) return null;
    const { analysts } = JSON.parse(text);
    const shown = (selector) => document.querySelectorAll(`.lane-expert ${selector}`).length;
    const total = (items) => analysts.reduce((sum, analyst) => sum + items(analyst).length, 0);
    return {
      analysts: analysts.length,
      lanes: document.querySelectorAll(".lane-expert").length,
      labels: total((analyst) => analyst.labels),
      labelsShown: shown(".look-expert-numeral"),
      differences: total((analyst) => analyst.differences),
      differencesShown: shown(":is(.look-rewritten, .look-defensible, .look-unexplained)"),
    };
  });
}

/** The most moments at which the tonicizations are looked at, so that a long piece is checked in good time. */
const NESTED_MOMENTS = 300;

/**
 * Looks at the tonicizations in the reading ranked first at the end and at every moment where the listener's tonicizations change,
 * and lists those that do not lie inside a band of the row above them, which is the key around them.
 * It also counts the tonicizations of the reading ranked first at the end and of the expert analyses against those shown.
 */
export function checkNestedKeys(page) {
  return page.evaluate((mostMoments) => {
    const viewer = window.harmoViewer;
    const analysis = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const expert = JSON.parse(document.getElementById("harmo-expert")?.textContent ?? "null");
    const { top = [], held = [] } = analysis.tonicizations ?? {};
    const edges = (box) => box.getBoundingClientRect();
    const isInside = (box, band) =>
      Number(band.dataset.start) <= Number(box.dataset.start) &&
      Number(box.dataset.end) <= Number(band.dataset.end) &&
      edges(band).left <= edges(box).left + 1 &&
      edges(box).right <= edges(band).right + 1 &&
      edges(band).top <= edges(box).top &&
      edges(box).bottom <= edges(band).bottom;
    const stray = (when) =>
      [...document.querySelectorAll(".row-nested .box")]
        .filter((box) => {
          const bands = [...box.parentElement.previousElementSibling.querySelectorAll(".box")];
          return !bands.some((band) => isInside(box, band));
        })
        .map((box) => `${box.textContent} at ${box.dataset.start} (${when})`);
    const shown = (selector) => document.querySelectorAll(selector).length;
    viewer.showFinalReading(true);
    const strays = stray("whole piece");
    const counts = {
      top: top.length,
      topShown: shown(".lane-key .look-nested"),
      expert: (expert?.analysts ?? []).reduce(
        (sum, analyst) => sum + (analyst.tonicizations ?? []).length,
        0,
      ),
      expertShown: shown(".lane-expert .look-expert-nested"),
    };
    viewer.showFinalReading(false);
    const moments = [...new Set(held.flatMap((turn) => turn.moments.flat()))]
      .sort((a, b) => a - b)
      .slice(0, mostMoments);
    for (const moment of moments) {
      viewer.setPlayhead(analysis.slices[analysis.slices[moment].given_slice ?? moment].start);
      strays.push(...stray(`heard up to ${analysis.slices[moment].start}`));
    }
    return { strays, moments: moments.length, ...counts };
  }, NESTED_MOMENTS);
}

/** Lists the boxes of the expert lanes, to tell whether they change. */
export function readExpertLanes(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".lane-expert .look-expert-numeral")].map((box) =>
      [box.dataset.start, box.dataset.end, box.textContent, box.style.left].join("|"),
    ),
  );
}

/** Lists what the lanes show, box by box. */
export function readLanes(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".lane .lane-row")].flatMap((row, index) =>
      row.hidden
        ? []
        : [...row.querySelectorAll(".box")]
            .map((box) =>
              [
                index,
                box.dataset.start,
                box.dataset.end,
                box.textContent,
                box.className.replace(/ ?(selected|box-flash)/g, ""),
              ].join("|"),
            )
            .sort(),
    ),
  );
}

/** Describes the boxes of the first row of the readings lane that sound within a stretch of time. */
export function readingsBetween(page, from, to) {
  return page.evaluate(
    ([start, end]) =>
      [...document.querySelectorAll(".lane-numerals .lane-row:first-child .box")]
        .filter((box) => Number(box.dataset.end) > start && Number(box.dataset.start) < end)
        .map((box) => `${box.dataset.start}-${box.dataset.end}: ${box.title}`),
    [from, to],
  );
}

/** Steps the playhead from the start of the piece and returns the time each step took, redrawing included. */
export function timeSteps(page, steps) {
  return page.evaluate((count) => {
    const viewer = window.harmoViewer;
    viewer.setPlayhead(0);
    const times = [];
    let position = 0;
    for (let step = 0; step < count; step += 1) {
      const started = performance.now();
      const next = viewer.stepPlayhead(1);
      document.querySelector(".strip").getBoundingClientRect();
      times.push(performance.now() - started);
      if (next === position) break;
      position = next;
    }
    return times;
  }, steps);
}

/**
 * Steps the playhead from the start until a label replaces an earlier hearing,
 * and reports whether that label's flash is running. Returns null when the piece has no such step.
 */
export function flashOnStep(page) {
  return page.evaluate(() => {
    const viewer = window.harmoViewer;
    viewer.setPlayhead(0);
    let position = 0;
    for (;;) {
      const next = viewer.stepPlayhead(1);
      const flashing = [...document.querySelectorAll(".box-flash")];
      if (flashing.length > 0) {
        return flashing.some(
          (box) => getComputedStyle(box).animationName !== "none" && box.getAnimations().length > 0,
        );
      }
      if (next === position) return null;
      position = next;
    }
  });
}

/**
 * Plays the piece from its start for a while and reports how far the playhead came,
 * how far the score's tempo would bring it in that time, and how many notes sounded.
 */
export async function playFromStart(page, milliseconds) {
  await page.evaluate(() => window.harmoViewer.setPlayhead(0));
  const soundedBefore = await page.evaluate(() => window.harmoViewer.soundedNotes());
  const started = Date.now();
  await page.click(".transport-play");
  await page.waitForTimeout(milliseconds);
  await waitForFirstStep(page);
  const elapsed = Date.now() - started;
  const reached = await page.evaluate(() => {
    const { slices } = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const outline = JSON.parse(document.getElementById("harmo-outline").textContent);
    const tempo = Number(
      document.querySelector(".transport-tempo").textContent.replace(/\D+/g, ""),
    );
    return {
      time: slices[window.harmoViewer.stepPlayhead(0)]?.start ?? null,
      tempo,
      notes: outline.notes.length,
      sounded: window.harmoViewer.soundedNotes(),
      isPlaying: document.querySelector(".transport-play").textContent === "Pause",
    };
  });
  await page.click(".transport-play");
  const isPaused = await page.evaluate(
    () => document.querySelector(".transport-play").textContent === "Play",
  );
  const expected = (elapsed / 1000) * (reached.tempo / 60);
  return {
    ...reached,
    sounded: reached.sounded - soundedBefore,
    expected,
    isPaused,
    milliseconds: elapsed,
  };
}

/** The time allowed beyond the length of the first slice for the playhead to leave it, in milliseconds. */
const STEP_SLACK = 1000;

/**
 * Waits until playing has moved the playhead off the first slice, for no longer than
 * that slice lasts at the score's tempo plus a little. A piece that opens with a long chord
 * keeps the playhead on its first slice for as long as the chord sounds.
 */
async function waitForFirstStep(page) {
  const firstSliceTime = await page.evaluate(() => {
    const { slices } = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const tempo = Number(
      document.querySelector(".transport-tempo").textContent.replace(/\D+/g, ""),
    );
    return slices.length > 1 && tempo > 0 ? (slices[0].end / tempo) * 60000 : 0;
  });
  await page
    .waitForFunction(() => window.harmoViewer.stepPlayhead(0) > 0, undefined, {
      timeout: firstSliceTime + STEP_SLACK,
    })
    .catch(() => undefined);
}

/** Lists the labels of the chords and Roman numerals of the reading ranked first at the end that are cut short. */
export async function cutLabels(page) {
  await page.evaluate(() => window.harmoViewer.showFinalReading(true));
  const cut = await page.evaluate(() =>
    [...document.querySelectorAll(":is(.lane-chords, .lane-numerals) .box .box-label")]
      .filter((label) => label.scrollWidth > label.clientWidth + 0.5)
      .map((label) => `${label.textContent} at ${label.parentElement.dataset.start}`),
  );
  await page.evaluate(() => window.harmoViewer.showFinalReading(false));
  return cut;
}
