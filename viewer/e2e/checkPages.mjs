// Checks pages written by `harmo view` in a real browser:
//   HARMO_BROWSER=/path/to/chrome node e2e/checkPages.mjs PAGE.html...
// For each page: it loads without console errors and opens with the playhead at the start, the main view shows no engine terms,
// every key does what the list of keys says, stepping the playhead is quick, playing sounds the notes at the score's tempo,
// no label of the chords and Roman numerals is cut short, and every label starts at the notes that begin at its time.
// Every tonicization lies inside the band of the key around it, in the reading ranked first at the end and as the listener heard it.
// A page written with --expert also shows every expert label and difference, aligned to the score.
// The expert's labels stay the same wherever the playhead stands; the differences are marked beside the reading ranked first at the end only.
import { statSync } from "node:fs";
import { basename } from "node:path";
import { launchBrowser, openPage } from "./browser.mjs";
import { useKeyboard } from "./keyboardChecks.mjs";
import {
  checkNestedKeys,
  countExpert,
  findEngineTerms,
  flashOnStep,
  measureAlignment,
  cutLabels,
  playFromStart,
  readExpertLanes,
  readLanes,
  timeSteps,
} from "./pageChecks.mjs";

/** The farthest, in pixels, that a label may start from the nearest note beginning at its time. */
const TOLERANCE = 4;

const worst = (items) => Math.max(0, ...items.map((item) => item.deviation ?? 0));
const unmatched = (items) => items.filter((item) => item.deviation === null).length;

const failedNames = (checks) =>
  Object.entries(checks)
    .filter(([, passed]) => !passed)
    .map(([name]) => name);

/** A page whose score could not be loaded says so on the console, which is expected of it. */
const isAboutMissingScore = (problem) =>
  /Failed to load resource|ERR_FILE_NOT_FOUND|Verovio|verovio/.test(problem);

/** The engraver remarks on notation in the score file that it reads loosely, which is not a fault of the page. */
const isEngraverRemark = (problem) => problem.startsWith("warning: [Warning]");

/** Checks that every label starts at its notes and lies under its own measure, and returns a summary. */
async function checkAlignment(page, failures) {
  const alignment = await measureAlignment(page);
  const groups = {
    spans: alignment.spans,
    cadences: alignment.cadences,
    phrases: alignment.phrases,
  };
  for (const [name, items] of Object.entries(groups)) {
    if (worst(items) > TOLERANCE)
      failures.push(`${name} start up to ${worst(items).toFixed(1)} px from their notes`);
    if (unmatched(items) > 0)
      failures.push(`${unmatched(items)} ${name} begin where no note begins`);
  }
  // An expert may change the harmony where no note begins, so only the labels at the notes
  // that the time axis holds on to are measured.
  if (worst(alignment.expert) > TOLERANCE)
    failures.push(
      `expert labels start up to ${worst(alignment.expert).toFixed(1)} px from their notes`,
    );
  const misplaced = alignment.spans.filter((span) => span.drawnMeasure !== span.measure);
  if (misplaced.length > 0) {
    const examples = misplaced
      .slice(0, 3)
      .map((span) => `${span.time}: m${span.measure} under m${span.drawnMeasure}`);
    failures.push(`${misplaced.length} spans lie under another measure (${examples.join("; ")})`);
  }
  return (
    `${alignment.measures} measures, ${alignment.spans.length} spans (worst ${worst(alignment.spans).toFixed(1)} px), ` +
    `${alignment.cadences.length} cadences (worst ${worst(alignment.cadences).toFixed(1)} px), ` +
    `${alignment.phrases.length} phrase endings (worst ${worst(alignment.phrases).toFixed(1)} px)`
  );
}

/**
 * Checks that the expert lanes show the whole expert document: every label wherever the playhead stands,
 * and the marks of where the reading ranked first at the end differs beside the reading ranked first at the end only.
 */
async function checkExpert(page, failures) {
  await page.evaluate(() => window.harmoViewer.showFinalReading(true));
  const counts = await countExpert(page);
  if (!counts) return "no expert analyses";
  if (counts.lanes !== counts.analysts)
    failures.push(`${counts.lanes} expert lanes for ${counts.analysts} analysts`);
  if (counts.labelsShown !== counts.labels)
    failures.push(`${counts.labelsShown} of ${counts.labels} expert labels shown`);
  if (counts.differencesShown !== counts.differences)
    failures.push(`${counts.differencesShown} of ${counts.differences} differences marked`);
  const atEnd = await readExpertLanes(page);
  await page.evaluate(() => {
    window.harmoViewer.showFinalReading(false);
    window.harmoViewer.setPlayhead(0);
  });
  const atStart = await readExpertLanes(page);
  if (JSON.stringify(atStart) !== JSON.stringify(atEnd))
    failures.push("the expert's labels change with the playhead");
  const whileListening = (await countExpert(page)).differencesShown;
  if (whileListening > 0)
    failures.push(
      `${whileListening} differences from the reading ranked first marked while listening`,
    );
  return `${counts.analysts} expert analyses: ${counts.labels} labels, ${counts.differences} differences marked`;
}

/** Checks that every tonicization is shown, and inside the band of the key around it, in the reading ranked first at the end and as the listener heard it. */
async function checkNested(page, failures) {
  const nested = await checkNestedKeys(page);
  if (nested.strays.length > 0)
    failures.push(
      `${nested.strays.length} tonicizations lie outside the band of their key (${nested.strays.slice(0, 3).join("; ")})`,
    );
  if (nested.topShown !== nested.top)
    failures.push(
      `${nested.topShown} of ${nested.top} tonicizations shown with the Whole piece switch on`,
    );
  if (nested.expertShown !== nested.expert)
    failures.push(`${nested.expertShown} of ${nested.expert} expert tonicizations shown`);
  return `${nested.top} tonicizations and ${nested.expert} of the experts', each inside the band of its key, also at ${nested.moments} moments of listening`;
}

/** Checks that a label replacing an earlier hearing flashes, and does not when the reader asks for less motion. */
async function checkFlash(page, failures) {
  const flashes = await flashOnStep(page);
  if (flashes === null) return "no step replaces an earlier hearing, so nothing flashes";
  await page.emulateMedia({ reducedMotion: "reduce" });
  const flashesWhenReduced = await flashOnStep(page);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  if (!flashes) failures.push("a label that replaces an earlier hearing does not flash");
  if (flashesWhenReduced) failures.push("labels flash although reduced motion is asked for");
  return `flash on a revising step: ${flashes ? "runs" : "missing"}; with reduced motion: ${flashesWhenReduced ? "runs" : "absent"}`;
}

/** How long the check plays each piece at least, in milliseconds. It plays on until the playhead leaves the first slice. */
const PLAYING_TIME = 1500;

/** Checks that playing sounds the notes and moves the playhead at the score's tempo. */
async function checkPlaying(page, failures) {
  const played = await playFromStart(page, PLAYING_TIME);
  if (!played.isPlaying || !played.isPaused) failures.push("Play does not start and pause");
  if (played.notes > 0 && played.sounded === 0) failures.push("playing sounds no notes");
  if (played.time === null || played.time <= 0) failures.push("playing does not move the playhead");
  if (played.time > played.expected + 0.5)
    failures.push(`playing runs ahead of the tempo: at ${played.time} after ${played.expected}`);
  return `played ${played.milliseconds} ms at ${played.tempo} quarter notes a minute: playhead at ${played.time}, ${played.sounded} notes sounded`;
}

/** Checks that the table of the playhead's moment ranks the readings offered there, and that a reason marks its notes in the score. */
async function checkTable(page, failures) {
  if ((await page.locator(".table-toggle").count()) === 0) return "no table";
  await page.evaluate(() => window.harmoViewer.setPlayhead(0));
  await page.click(".table-toggle");
  await page.waitForSelector(".moment-table table");
  const passed = page.locator(".moment-table .offered .table-pass");
  if ((await passed.count()) === 0) failures.push("the table ranks no reading");
  else await passed.first().click();
  const marked = await page.locator(".note-found").count();
  const hasScore = await page.evaluate(() => window.harmoViewer.drawnScore() !== undefined);
  if (hasScore && marked === 0) failures.push("a reason in the table marks no note in the score");
  const rows = await page.locator(".moment-table tbody tr").count();
  await page.click(".table-toggle");
  return `table: ${rows} readings at the start, ${marked} notes marked by a reason`;
}

async function checkPage(browser, file) {
  const { page, problems, milliseconds } = await openPage(browser, file);
  const failures = [];
  const keyboard = await useKeyboard(page);
  const keyboardWorks = Object.values(keyboard).every(Boolean);
  if (!keyboardWorks) failures.push(`keyboard: ${failedNames(keyboard).join(", ")}`);
  const terms = await findEngineTerms(page);
  if (terms.length > 0) failures.push(`engine terms in the main view: ${JSON.stringify(terms)}`);
  const hasScore = await page.evaluate(() => window.harmoViewer.drawnScore() !== undefined);
  const alignment = hasScore
    ? await checkAlignment(page, failures)
    : "no score drawn, labels on a plain time axis";
  const cut = await cutLabels(page);
  if (cut.length > 0)
    failures.push(`${cut.length} labels are cut short (${cut.slice(0, 3).join("; ")})`);
  const stepping = await checkPlayhead(page, failures);
  const expert = await checkExpert(page, failures);
  const nested = await checkNested(page, failures);
  const flash = await checkFlash(page, failures);
  const playing = await checkPlaying(page, failures);
  const table = await checkTable(page, failures);
  const ours = problems.filter((problem) => !isEngraverRemark(problem));
  const unexpected = hasScore ? ours : ours.filter((problem) => !isAboutMissingScore(problem));
  failures.push(...unexpected.map((problem) => `console ${problem}`));
  await page.close();
  const megabytes = (statSync(file).size / 1e6).toFixed(1);
  console.log(
    `${basename(file)}: ${megabytes} MB, interactive after ${milliseconds} ms, ${alignment}`,
  );
  console.log(`  ${stepping}`);
  console.log(`  ${playing}`);
  console.log(`  ${flash}`);
  console.log(`  ${expert}`);
  console.log(`  ${nested}`);
  console.log(`  ${table}`);
  for (const failure of failures) console.log(`  FAILED: ${failure}`);
  return failures.length === 0;
}

/** The longest a step of the playhead may take on average, in milliseconds. */
const STEP_BUDGET = 50;

/** Checks that the end of the piece shows the reading ranked first at the end, then steps through the piece and times it. */
async function checkPlayhead(page, failures) {
  const atEnd = await readLanes(page);
  await page.evaluate(() => window.harmoViewer.showFinalReading(true));
  const final = await readLanes(page);
  await page.evaluate(() => window.harmoViewer.showFinalReading(false));
  if (JSON.stringify(atEnd) !== JSON.stringify(final))
    failures.push("the lanes at the end of the piece differ from the Whole piece view");
  const times = await timeSteps(page, Number(process.env.HARMO_STEPS ?? 400));
  const mean = times.reduce((sum, time) => sum + time, 0) / Math.max(1, times.length);
  if (mean > STEP_BUDGET)
    failures.push(`a step of the playhead takes ${mean.toFixed(1)} ms on average`);
  return `${times.length} steps of the playhead: ${mean.toFixed(1)} ms on average, ${Math.max(0, ...times).toFixed(1)} ms at most`;
}

const files = process.argv.slice(2);
if (files.length === 0) throw new Error("Name at least one page written by `harmo view`.");
const browser = await launchBrowser();
const results = [];
for (const file of files) results.push(await checkPage(browser, file));
await browser.close();
process.exit(results.every(Boolean) ? 0 : 1);
