import type {
  AnalysisDocument,
  Cadence,
  JointOffer,
  KeyChange,
  OfferedMark,
  PhraseEnding,
  Reading,
  Segment,
  Tonicization,
} from "../analysisDocument";

/** Builds a reading from a key and a Roman numeral, for tests. Its chord is a stand-in named after both. */
export function reading(key: string, figure: string, chord: Partial<Reading> = {}): Reading {
  return { key, figure, chord: `${key}:${figure}`, inversion: 0, ...chord };
}

export function offer(key: string, figure: string, extra: Partial<JointOffer> = {}): JointOffer {
  return { reading: reading(key, figure), ...extra };
}

/**
 * Builds what readings offered hear at a mark's place, for tests: heard by the reading offered there ranked second,
 * V in G, and known after slice 6. It is open to interpretation unless the status given says otherwise.
 */
export function offeredMark<Mark>(
  mark: Mark,
  extra: Partial<OfferedMark<object>> = {},
): OfferedMark<Mark> {
  return {
    ...mark,
    heard_by: [{ rank: 2, key: "G", figure: "V" }],
    heard: { slice: 6, time: 6, measure: "2" },
    status: "Interpretive",
    in_top: false,
    ...extra,
  };
}

/** Builds a span of the reading ranked first at the end that offers its own reading and any others given. */
export function segment(
  start: number,
  end: number,
  figure: string,
  extra: Partial<Segment> = {},
): Segment {
  const own = extra.reading ?? reading("G", figure);
  return {
    start,
    end,
    measure: String(Math.floor(start / 4) + 1),
    reading: own,
    status: "Determined",
    offered: { beam_slice: 0, joint: [{ reading: own }] },
    key_status: null,
    ...extra,
  };
}

export function cadence(time: number, firstChord: number, extra: Partial<Cadence> = {}): Cadence {
  const chords = [{ role: "dominant", time: firstChord, chord: "DM", figure: "V", key: "G" }];
  const place = { kind: "PAC", key: "G", slice: 0, time, measure: "1" };
  return {
    ...place,
    status: "Determined",
    chords,
    trace: [],
    alternatives: [],
    ...extra,
  };
}

export function phraseEnding(time: number, extra: Partial<PhraseEnding> = {}): PhraseEnding {
  return {
    slice: 0,
    time,
    measure: "1",
    status: "Determined",
    cadence: null,
    trace: [],
    alternatives: [],
    ...extra,
  };
}

/**
 * Builds a key change of the reading ranked first at the end between two keys, whose new key begins at a time.
 * Given a time and the chord's Roman numeral in each key, it passes through a pivot chord there.
 */
export function keyChange(
  [from, to]: [string, string],
  time: number,
  pivot?: [number, string, string],
  extra: Partial<KeyChange> = {},
): KeyChange {
  const [start = 0, fromFigure = "", toFigure = ""] = pivot ?? [];
  return {
    time,
    measure: String(Math.floor(time / 4) + 1),
    from,
    to,
    passage: pivot ? "pivot" : "no_common_chord",
    pivot: pivot
      ? {
          time: start,
          measure: String(Math.floor(start / 4) + 1),
          chord: "CM",
          from_figure: fromFigure,
          to_figure: toFigure,
          label: `${from}: ${fromFigure} = ${to}: ${toFigure}`,
        }
      : null,
    span: 0,
    pivot_span: pivot ? 0 : null,
    trace: [],
    heard: null,
    ...extra,
  };
}

/**
 * Builds a tonicization of the reading ranked first at the end: a stretch that turns from the first key toward the second.
 * It is written with applied chords unless told otherwise.
 */
export function tonicization(
  [home, key, degree]: [string, string, string],
  [start, end]: [number, number],
  extra: Partial<Tonicization> = {},
): Tonicization {
  return {
    start,
    last: start,
    end,
    measure: String(Math.floor(start / 4) + 1),
    home,
    key,
    degree,
    notation: "applied_chords",
    spans: [0, 0],
    trace: [],
    heard: null,
    ...extra,
  };
}

export function analysis(
  segments: Segment[],
  extra: Partial<AnalysisDocument> = {},
): AnalysisDocument {
  return {
    offer_settings: { count: 4, lag: 2 },
    sources: [],
    rules: [],
    segments,
    cadences: { top: [], only_held_at_moment: [], only_in_top: [] },
    phrases: { top: [], only_held_at_moment: [], only_in_top: [] },
    ...extra,
  };
}
