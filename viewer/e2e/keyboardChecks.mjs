// Checks of the keyboard that run inside a page written by `harmo view`.

/** Reads where the page stands: the playhead, the selection, the focus and the switches. */
function readState(page) {
  return page.evaluate(() => {
    const analysis = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const position = window.harmoViewer.stepPlayhead(0);
    const selected = document.querySelector(".lanes .box.selected");
    const marksShown = (lane) =>
      [...document.querySelectorAll(`.lane-${lane} .box:not(.box-ghost) .box-mark`)].map((mark) =>
        Number(mark.dataset.time),
      );
    return {
      cadenceMarks: marksShown("cadences"),
      phraseMarks: marksShown("phrases"),
      pivotsShown: [...document.querySelectorAll(".lane-key .look-pivot")].map((box) =>
        Number(box.dataset.start),
      ),
      nestedShown: [...document.querySelectorAll(".lane-key .look-nested")].map((box) =>
        Number(box.dataset.start),
      ),
      position,
      time: analysis.slices[position]?.start ?? null,
      readout: document.querySelector(".transport-readout")?.textContent ?? null,
      selected: selected && {
        start: Number(selected.dataset.start),
        end: Number(selected.dataset.end),
      },
      selectedHasFocus: selected !== null && selected === document.activeElement,
      focusInViewer: document.querySelector(".harmo-viewer").contains(document.activeElement),
      inspectorOpen: !document.querySelector(".inspector").hidden,
      inspectorTitle: document.querySelector(".inspector h2")?.textContent ?? null,
      final: document.querySelector(".transport-final input").checked,
      sound: document.querySelector(".transport-sound input").checked,
      playing: document.querySelector(".transport-play").textContent === "Pause",
      helpOpen: document.querySelector(".keys-help").open,
    };
  });
}

/**
 * Lists the times of the reading ranked first at the end that the keys jump to.
 * A cadence, a phrase ending, a key change or a tonicization is listed with the time at which the playhead stops for it:
 * the start of the moment at which the listener first held it, or its arrival when it was only found later.
 * The way into or out of a tonicization that the reading writes as a key area is not a key change.
 */
function readLandmarks(page) {
  return page.evaluate(() => {
    const analysis = JSON.parse(document.getElementById("harmo-analysis").textContent);
    const { segments, cadences, phrases, slices } = analysis;
    const givenAt = (slice) => slices[slices[slice].given_slice ?? slice].start;
    const turns = analysis.tonicizations?.top ?? [];
    const isWithinTurn = (change, among = turns) =>
      among.some(
        (turn) =>
          turn.notation === "brief_key_area" &&
          [change.from, change.to].sort().join() === [turn.home, turn.key].sort().join() &&
          turn.start <= change.time &&
          change.time <= (turn.end ?? turn.last),
      );
    // At the moment a change is first heard, the line may still hear it as the way into a tonicization, which has no pivot box.
    const heldAt = (events, slice) =>
      (events?.held ?? []).filter((event) =>
        event.moments.some(([first, last]) => first <= slice && slice <= last),
      );
    const isShownAsTurn = ({ heard, pivot }) => {
      if (!heard) return false;
      const asHeard = heldAt(analysis.key_changes, heard.slice).filter(
        (held) => held.pivot?.time === pivot.time && held.pivot.label === pivot.label,
      );
      const turnsThen = heldAt(analysis.tonicizations, heard.slice);
      return asHeard.some((held) => isWithinTurn(held, turnsThen));
    };
    const tonicizations = turns.map((turn) => ({
      stop: turn.heard ? givenAt(turn.heard.slice) : turn.start,
      start: turn.start,
    }));
    const allKeyChanges = (analysis.key_changes?.top ?? []).map((change) => ({
      isWithinTurn: isWithinTurn(change),
      stop: change.heard ? givenAt(change.heard.slice) : change.time,
      pivot: change.pivot && !isShownAsTurn(change) ? segments[change.pivot_span].start : null,
      label: change.pivot?.label ?? null,
      agreesWithNumeral:
        !change.pivot ||
        change.pivot.label
          .split(" = ")
          .includes(
            `${segments[change.pivot_span].reading.key}: ${segments[change.pivot_span].reading.figure}`,
          ),
    }));
    const keyChanges = allKeyChanges.filter((change) => !change.isWithinTurn);
    const isOpen = (item) => item.status === "Interpretive";
    const openChords = segments.filter(
      (span, index) => isOpen(span) && !isOpen(segments[index - 1] ?? {}),
    );
    const firstHeld = (cadence) =>
      (cadences.held ?? [])
        .filter(
          (held) =>
            held.slice === cadence.slice && held.kind === cadence.kind && held.key === cadence.key,
        )
        .flatMap((held) => held.moments.map(([first]) => first))
        .sort((a, b) => a - b)[0];
    const firstHeldEnding = (ending) =>
      (phrases.held ?? [])
        .filter((held) => held.slice === ending.slice)
        .flatMap((held) => held.moments.map(([first]) => first))
        .sort((a, b) => a - b)[0];
    const phraseStops = phrases.top.map((ending) => {
      const moment = firstHeldEnding(ending);
      const stop = moment === undefined ? ending.time : givenAt(moment);
      return { time: ending.time, stop, isOpen: isOpen(ending) };
    });
    const cadenceStops = cadences.top.map((cadence) => {
      const moment = firstHeld(cadence);
      const stop = moment === undefined ? cadence.time : givenAt(moment);
      return { time: cadence.time, stop, isHeard: moment !== undefined, isOpen: isOpen(cadence) };
    });
    return {
      chords: segments.map((span) => span.start),
      cadences: cadenceStops,
      phrases: phraseStops,
      keyChanges,
      tonicizations,
      open: [
        ...openChords.map((span) => span.start),
        ...phraseStops.filter((ending) => ending.isOpen).map((ending) => ending.stop),
        ...cadenceStops.filter((cadence) => cadence.isOpen).map((cadence) => cadence.stop),
      ],
      bars: slices
        .filter((slice, index) => slice.measure !== slices[index - 1]?.measure)
        .map((slice) => slice.start),
    };
  });
}

/** Presses keys one after another and returns where the page stands afterwards. */
async function after(page, ...keys) {
  for (const key of keys) await page.keyboard.press(key);
  return readState(page);
}

const first = (times, from) => times.filter((time) => time > from).sort((a, b) => a - b)[0];

/** Moves the playhead with every key that moves it, starting with nothing focused. */
async function movePlayhead(page) {
  const marks = await readLandmarks(page);
  const opening = await readState(page);
  const start = await after(page, "Home");
  const stepped = await after(page, "ArrowRight");
  const bar = await after(page, "Home", "Shift+ArrowRight");
  const chord = await after(page, "Home", ".");
  const chordBack = await after(page, ",");
  const beat = await after(page, "Home", "b");
  const cadence = await after(page, "Home", "c");
  const phrase = await after(page, "Home", "p");
  const open = await after(page, "Home", "o");
  const keyChange = await after(page, "Home", "k");
  const beforeKeyChange = await after(page, "ArrowLeft");
  const tonicization = await after(page, "Home", "t");
  const end = await after(page, "End");
  const pastEnd = await after(page, "ArrowRight");
  const lands = (state, times) => state.time === (first(times, start.time) ?? start.time);
  const reached = marks.cadences.find((mark) => mark.stop === cadence.time && mark.isHeard);
  const ending = marks.phrases.find((mark) => mark.stop === phrase.time);
  const turn = marks.keyChanges.find((mark) => mark.stop === keyChange.time && mark.pivot !== null);
  const nested = marks.tonicizations.find((mark) => mark.stop === tonicization.time);
  return {
    opensAtStart: opening.position === 0 && opening.readout !== "the end",
    keysWorkUnfocused: start.position === 0 && stepped.position === 1,
    focusMovesIntoViewer: stepped.focusInViewer,
    barStep: lands(bar, marks.bars),
    chordStep: lands(chord, marks.chords),
    chordStepBack: chordBack.position === 0,
    beatStep: beat.position > 0 && beat.position <= bar.position,
    cadenceStep: lands(
      cadence,
      marks.cadences.map((mark) => mark.stop),
    ),
    cadenceShownWhereStopped: !reached || cadence.cadenceMarks.includes(reached.time),
    phraseStep: lands(
      phrase,
      marks.phrases.map((mark) => mark.stop),
    ),
    phraseShownWhereStopped: !ending || phrase.phraseMarks.includes(ending.time),
    openStep: lands(open, marks.open),
    keyChangeStep: lands(
      keyChange,
      marks.keyChanges.map((mark) => mark.stop),
    ),
    pivotLabelsAgreeWithNumerals: marks.keyChanges.every((mark) => mark.agreesWithNumeral),
    pivotShownWhereStopped: !turn || keyChange.pivotsShown.includes(turn.pivot),
    pivotNotShownBefore: !turn || !beforeKeyChange.pivotsShown.includes(turn.pivot),
    tonicizationStep: lands(
      tonicization,
      marks.tonicizations.map((mark) => mark.stop),
    ),
    tonicizationShownWhereStopped: !nested || tonicization.nestedShown.includes(nested.start),
    atEnd: end.readout === "the end",
    rightArrowAtEndStays: pastEnd.position === end.position && pastEnd.readout === "the end",
  };
}

/** Counts the slices heard before the listener can report the states held after the first one. */
function slicesBeforeFirstReading(page) {
  return page.evaluate(() => {
    const { slices } = JSON.parse(document.getElementById("harmo-analysis").textContent);
    return slices[0].given_slice ?? 0;
  });
}

/**
 * Opens the inspector with the keyboard where the first reading is shown, lets it follow the playhead, and closes it.
 * It shows the chord at the playhead, or the latest one before it whose reading can be given by then.
 */
async function inspect(page) {
  const toFirstReading = ["Home"];
  toFirstReading.push(...Array(await slicesBeforeFirstReading(page)).fill("ArrowRight"));
  const opened = await after(page, ...toFirstReading, "Enter");
  // The readings are shown a little after their chords, so the playhead goes on by several chords.
  const followed = await after(page, ...Array(8).fill("."));
  // At the end of a short piece the playhead stands at no slice and has no time.
  const hasFollowed = ({ selected, time }) =>
    selected !== null &&
    selected.start <= (time ?? Infinity) &&
    selected.start > opened.selected?.start;
  const cadence = await after(page, ...toFirstReading, "Enter", "c");
  const hasCadence = cadence.position > opened.position;
  const keyChange = await after(page, ...toFirstReading, "Enter", "k");
  const pivot = (await readLandmarks(page)).keyChanges.find(
    (mark) => mark.stop === keyChange.time && mark.pivot !== null,
  );
  const tonicization = await after(page, ...toFirstReading, "Enter", "t");
  const hasTonicization = tonicization.position > opened.position;
  const closed = await after(page, "Escape");
  return {
    tonicizationInspected:
      !hasTonicization || tonicization.inspectorTitle.startsWith("Tonicization of "),
    pivotInspected: !pivot || keyChange.inspectorTitle === pivot.label,
    selected: opened.selected !== null,
    focused: opened.selectedHasFocus,
    inspectorOpen: opened.inspectorOpen,
    inspectorFollows: followed.inspectorOpen && hasFollowed(followed) && followed.selectedHasFocus,
    cadenceInspected: !hasCadence || cadence.inspectorTitle !== opened.inspectorTitle,
    closedByEscape: !closed.inspectorOpen && closed.focusInViewer,
  };
}

/** Uses the switches: the reading ranked first at the end, playing, and the list of keys. */
async function useSwitches(page) {
  const final = await after(page, "Home", "f");
  const heard = await after(page, "f");
  const muted = await after(page, "m");
  const sounding = await after(page, "m");
  const help = await after(page, "?");
  const whileHelp = await after(page, "ArrowRight");
  const helpClosed = await after(page, "Escape");
  await page.focus(".transport-play");
  const playing = await after(page, "Space");
  const paused = await after(page, "Space");
  return {
    finalToggles: final.final && !heard.final,
    soundToggles: !muted.sound && sounding.sound,
    helpOpens: help.helpOpen && !helpClosed.helpOpen,
    helpKeepsKeys: whileHelp.position === help.position,
    spaceOnPlayButton: playing.playing && !paused.playing,
  };
}

/**
 * Uses every key of the viewer and reports, by name, whether each did what it should.
 * It leaves the playhead at the end of the piece, where the lanes show the reading ranked first at the end.
 */
export async function useKeyboard(page) {
  const checks = {
    ...(await movePlayhead(page)),
    ...(await inspect(page)),
    ...(await useSwitches(page)),
  };
  await page.keyboard.press("End");
  return checks;
}
