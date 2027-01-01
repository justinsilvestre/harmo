/** The analysis document that `harmo analyze --json` writes, as far as the viewer reads it. */
export interface AnalysisDocument {
  offer_settings: OfferSettings;
  sources: Source[];
  rules: Rule[];
  segments: Segment[];
  cadences: Revisable<Cadence, CadencePlace> & {
    held?: HeldCadence[];
    offered?: OfferedMark<CadencePlace>[];
  };
  phrases: Revisable<PhraseEnding, Place> & { held?: HeldPlace[]; offered?: OfferedMark<Place>[] };
  /**
   * Where the reading ranked first at the end changes key, the key changes of the readings held after each slice,
   * and those that the readings offered where a new key begins hear.
   */
  key_changes?: {
    top: KeyChange[];
    held: HeldKeyChange[];
    offered?: OfferedMark<KeyChangeReading>[];
  };
  /**
   * The stretches that turn toward another key for a moment and are heard within the key around them,
   * in the reading ranked first at the end, in the readings held after each slice,
   * and in the readings offered where a stretch begins.
   */
  tonicizations?: {
    top: Tonicization[];
    held: HeldTonicization[];
    offered?: OfferedMark<TonicizationReading>[];
  };
  /** The stretches in which no note starts or stops. Every slice index in the document is a position here. */
  slices?: Slice[];
  /** For each slice, the segments of the reading held after it, from the first that changed. */
  moments?: Moment[];
  /** What was offered where a reading held after some slice begins a chord and the reading ranked first at the end does not. */
  held_starts?: HeldStart[];
  /** The key the listener is committed to and the key that leads at the time, as stretches in time order. */
  committed_keys?: CommittedKey[];
}
/** What was offered for the slice at which a held reading begins a chord. */
export interface HeldStart {
  slice: number;
  start: number;
  measure: string;
  offered: Offered;
  /** The readings offered for the slice once settled, as the bench judges them. */
  settled?: Offered;
  key_status: KeyStatus | null;
}
/** A stretch over which the committed key and the leading key stay the same. It lasts until the next begins. */
export interface CommittedKey {
  slice: number;
  time: number;
  measure: string;
  /** The key the listener is committed to: it changes only when no reading held is in it any longer. */
  key: string;
  /** The key of the first reading held at the time. */
  leading_key: string;
  /** The slice whose states the stretch is read from. */
  beam_slice: number;
}

export interface Slice {
  start: number;
  end: number;
  measure: string;
  /** The last slice that must have been heard before what is read from the states held after this slice can be given. */
  given_slice?: number;
}

/** A chord in a key over a stretch of music, as some reading has it. */
export interface HeldSegment {
  start: number;
  end: number;
  reading: Reading;
}

export interface Moment {
  segments: HeldSegment[];
}

export interface OfferSettings {
  count: number;
  /** How many quarter notes after a chord begins the states are held that offer its readings at the time. */
  lag: number;
  /** How many quarter notes after a chord begins the states are held that offer its readings once settled. */
  settled_lag?: number;
}

export interface Source {
  id: string;
  /** The authors as a short reference in running text names them, such as "Kostka, Payne and Almén". */
  short?: string;
  reference: string;
}

/** A rule's reasoning in a teacher's words, for one kind of finding, with the page of one of its citations. */
export interface Principle {
  /** A finding's kind, or a kind and one of its conditions, as "seventh.short". */
  about: string;
  text: string;
  /** The index of the citation, among the rule's, that states it. */
  citation: number;
  pages: string;
}

export interface Citation {
  source: string;
  locator: string;
}

export interface Rule {
  id: string;
  topic: string;
  summary: string;
  citations: Citation[];
  principles?: Principle[];
  /** Where a search rule is registered in the source, as "file:line". */
  location?: string;
}

export type Status = "Determined" | "Interpretive";

export interface Reading {
  key: string;
  figure: string;
  chord: string;
  /** The chord's root as the score spells it, such as "F#", and its quality, such as "Mm7". */
  root?: string;
  quality?: string;
  inversion: number;
}

/** How a reading held at another level of detail relates to the chord of the reading that was strongest at the time. */
export interface Detail {
  segmentation: "finer" | "coarser" | "other";
  role: string;
}

/** A note that a rule's finding names, with what the rule judged it to be. */
export interface FoundNote {
  slice: number;
  /** The note's name with its octave, such as "C4" or "F#5". */
  name: string;
  midi: number;
  /** Where the note begins, in quarter notes, which may be before the slice. */
  onset: number;
  part: number;
  melody: boolean;
  /** Such as "root", "third", "nonchord", or "step_to" for the note a nonchord tone moves to. */
  role: string;
}

/** A condition of a rule that applied, and whether the rule lets it count for the reading, against it, or neither. */
export interface Condition {
  name: string;
  bears: "for" | "against" | "neither";
}

/** What a rule found in a segment. */
export interface RuleFinding {
  rule: string;
  kind: string;
  slice?: number;
  found_notes?: FoundNote[];
  values?: Record<string, unknown>;
  conditions?: Condition[];
}

/** A segment that follows an offered reading's segment in the same hypothesis, as heard by then. */
export interface FollowingSegment {
  reading: Reading;
  span: [number, number];
  findings: RuleFinding[];
}

export interface JointOffer {
  reading: Reading;
  /** True for its holder's harmony as heard at the beat, with another bass or seventh than the holder's reading. */
  heard_at_beat?: boolean;
  /** True for a reading that names another chord or key than its holder hears, chosen by its evidence in the notes. */
  named_by_evidence?: boolean;
  /** True for its holder's harmony as heard over the bass at the moment itself, the lowest note of the beat so far. */
  bass_at_moment?: boolean;
  /** True for a chord heard above a tonic pedal, and so written without inversion though none of its notes is the bass. */
  above_pedal?: boolean;
  /** The bass of the chord where it isn't the lowest note at the moment, but one that the chord had before or comes to have. */
  bass_elsewhere?: { is_to_come: boolean; name: string; onset: number };
  /** True for a reading recalled from those offered at the time: the chord in the key it was heard in then, or its harmony as heard then. */
  recalled?: boolean;
  /** True for a reading whose hearing a new chord merged away since the moment, offered at its standing. */
  merged?: boolean;
  /** Where the segment of the offering hypothesis begins and ends as heard by then. */
  span?: [number, number];
  /** What the rules that report findings found in that segment. */
  findings?: RuleFinding[];
  /** The segments of that hypothesis heard by then after that segment. */
  following?: FollowingSegment[];
  detail?: Detail | null;
  /** What that hypothesis remembered as the segment's chord arrived; absent for the piece's first segment. */
  remembered?: Remembered;
  /** What each comparison that orders the readings offered found in this reading, in the order they decide. */
  order?: Standing[];
  /**
   * Its rank among the readings offered, from 1. Readings that no comparison tells apart share a rank; within it
   * they are listed in the order they were found, which says nothing about which is likelier.
   */
  rank?: number;
  /** Why it is preferred; absent for a reading that is only possible. */
  preferred?: Preference;
}

/** Why a reading offered is preferred: the rule that decided it, and its reason in a few words and in a sentence. */
export interface Preference {
  rule: string;
  short: string;
  says: string;
  /** The other reading that the sentence names, if it names one. */
  beside?: { key: string; figure: string };
}

/** What a chord heard is in a reading's key, by its pull to the tonic (`offers::order::chords`). */
export interface ChordInKey {
  /** Its notes, from the root. */
  notes: string[];
  /** The slice at which it begins, which may come after the moment. */
  slice?: number;
  /** Its Roman numeral, in root position; none where it is foreign to the key. */
  figure?: string;
  /** The tonic triad; a chord whose leading tone is unsettled and pulls to the tonic; one without the leading tone; one
   * where it is settled; the dominant or leading-tone chord of another chord of the key; or none of these. */
  place: "tonic" | "raised_tonic" | "pulling" | "neutral" | "settled" | "applied" | "foreign";
  /** The key's leading tone, where the chord holds it, and which member of the chord it is. */
  leading_tone?: string;
  member?: "root" | "third" | "fifth" | "seventh";
}

/** One thing that speaks against a reading's chord (`offers::order::against`): what it is, the notes it is about, how many times
 * it counts and what it comes to in all; for `steps`, the likeliest key and what the chord is in it (`ChordInKey.place`). */
export interface Against {
  about: AgainstReason;
  notes?: string[];
  times: number;
  amount: number;
  in_key?: [string, ChordInKey["place"]];
}

export type AgainstReason =
  | "outside"
  | "steps_on"
  | "decorating"
  | "decorating_missing"
  | "decorated_triad"
  | "incomplete"
  | "incomplete_later"
  | "unresolved"
  | "unconvincing"
  | "missing"
  | "six_four"
  | "essential_notes"
  | "bass"
  | "around_outside"
  | "around_missing"
  | "returning"
  | "over_dominant"
  | "cadence_dominant"
  | "cadence_tonic"
  | "steps";

/** What speaks against a reading (`order.least_cost`), its chord and its key apart, as natural logarithms: a note that nothing
 * explains counts ln 12. */
export interface WholeCost {
  /** All that speaks against its chord: the amounts of `Standing.against`. */
  chord: number;
  /** What speaks against its key: how much less likely it makes the music heard than the likeliest key. */
  key: number;
  /** Both together. */
  total: number;
  /** The place in the list, from 0, of the reading this one comes after since the notes state that one's chord in full, though
   * its key would put it before; and all that speaks against that one. */
  behind?: { place: number; total: number };
  /** Which question puts it after the reading ranked first; absent for that one and those level with it. */
  decided_by?: "chord" | "key" | "both" | "stated_chord";
}

/** Why a moment keeps the key in which it was first heard: the key's dominant goes to its tonic, at the slice `tonic`, or its dominant
 * is heard, at the slice `dominant`, but none of the key `later`, which later music would put first; or the music opens
 * on its tonic, and its dominant goes to its tonic, at the slice `tonic`. */
export type KeptBy =
  | { why: "cadence"; tonic: number }
  | { why: "dominant"; dominant: number; later: string }
  | { why: "opening"; tonic: number };

/** The cadence that makes a key clear, and where the key begins because of it (`offers::order::look_back`). */
export interface ArrivalAhead {
  /** Whether the music comes to a cadence there, to rest on the dominant, or from a dominant to its tonic: in any
   * position, going on in the key, in the other mode than the one heard before, or both heard first in the key without going back. */
  by: "cadence" | "half_cadence" | "resolution" | "mode" | "dominant";
  /** The slice at which the chord that makes the key clear arrives. */
  arrival: number;
  /** The slice at which the key begins. */
  from: number;
  /** Whether the key begins with the first chord that belongs to it and not to the key before, with the phrase or the piece,
   * only with the tonic of the cadence, or with the chord that leads to its dominant. */
  begins: "chord" | "phrase" | "cadence" | "leading";
  /** The notes, from the root, of the first chord that belongs to it and not to the key before. */
  chord?: string[];
  /** The slice at which that chord is heard, where the key begins with the chord before it, or at which the dominant begins to which
   * the chord leads. */
  turns_at?: number;
  /** The key before, to which that chord doesn't belong, or in which the chord that leads to the dominant is heard first. */
  before?: string;
}

/**
 * What a comparison that orders the readings offered found in one reading (`offers::order`). For
 * `order.chord_tones`, the notes it looked at, sounding on the moment's beat, and those the reading hears outside its
 * chord; the reading that hears fewer outside its chord comes first, and of readings that hear as many, one whose seventh
 * only decorates the triad comes later. Where the beat holds more than one chord, the notes are only those of the part of it
 * in which the moment falls (`is_part`), also where that part is struck as a chord of its own though one chord could take in the beat's notes
 * (`is_struck`), and where a chord is broken up over more than the beat, those of the half bar or bar
 * around it (`is_broken`). For `order.key_fit`, the log probability of the
 * likeliest analysis of the music heard, its notes and its chords, that puts the reading's key at the moment's segment,
 * those segments (the moment's, counted from 1, and the number heard), what the chords around the moment are in the key, and
 * how many keys come before it; the likelier comes first, and a key in which the music last closed, or into which it is
 * resolving, comes just before the closely related key it displaces. The key of a cadence to which the moment leads comes
 * before every other (`leads_to`), and the key that a moment keeps from when it was first heard comes before that (`kept_by`). For
 * `order.nonchord_tones`, the notes outside its chord that sound at the beat's onset and do not each time move on by step
 * (`outside`); the reading that has fewer comes first. For `order.complete`, the members of the reading's
 * chord that no note of the beat sounds; the reading that lacks fewer comes first. For `order.essential_notes`, the notes of
 * the beat left without its passing and neighbour notes, where they make up a triad, and those the reading hears outside its
 * chord; a reading that hears one outside comes later, unless each is an appoggiatura or a suspension to its chord. For
 * `order.near_tonic`, the note the
 * reading's chord is placed by and how many fifths lie between it and the tonic of the reading's key; the reading whose
 * chord lies fewer fifths away comes first. For
 * `order.bass`, the note sounding lowest at the onset of the moment's beat and the reading's bass; the reading whose
 * bass is that note comes first.
 */
export interface Standing {
  /** The comparison's id, such as "order.chord_tones", which the document's rules list. */
  comparison: string;
  /** What it found, the `about` of the comparison's principle. */
  kind: string;
  /** `order.least_cost`: this decides before every other comparison. */
  cost?: WholeCost;
  /** `order.least_cost`: all that speaks against the reading's chord, thing by thing; the amounts add up to `cost.chord`. */
  against?: Against[];
  notes?: string[];
  is_part?: boolean;
  is_struck?: boolean;
  is_broken?: boolean;
  /** `order.essential_notes`: the notes that sound on the beat only as passing or neighbour notes, without which those left,
   * `notes`, make up a triad. */
  ornaments?: string[];
  outside?: string[];
  /** `order.chord_tones`: the root of the reading's seventh chord where it sounds only as a passing or neighbour note
   * and the seventh does not, so that the chord is only an apparent seventh chord; it counts as a note outside it. */
  apparent?: string[];
  /** `order.chord_tones` and `order.complete`: the seventh of the reading's chord where it only passes by or moves on up by
   * step, so that it decorates the triad; like `apparent`, it counts as a note outside the chord, and as a member that
   * does not sound. */
  decorating?: string[];
  is_apart?: boolean;
  /** `order.chord_tones`: whether the reading's chord is a seventh chord, neither a dominant nor a fully diminished one, of
   * which some member does not sound; it counts as one more note outside the chord, and the reading comes later among those
   * that hear as many. */
  is_incomplete?: boolean;
  /** `order.chord_tones`: the seventh of the reading's chord, neither a dominant nor a fully diminished one, where it is
   * heard to go on, but not down by step; it counts as one more note outside the chord. */
  unresolved?: string[];
  /** `order.chord_tones`: the notes of `outside` that stand for a member of the chord, to which they move on by step over
   * the same bass, as a suspension does; they do not count as outside the chord. `order.complete`: that note where it is
   * the only one, so that its member, though in `missing`, does not count as missing. `order.essential_notes`: all the
   * notes of `outside`, where each is an appoggiatura or a suspension to the chord, so that the reading does not come
   * later. `is_sixth`: the note is the sixth above a dominant's root, which takes the place of its fifth without having to
   * move there. */
  stands_for?: { note: string; member: string; is_sixth?: boolean }[];
  /** `order.chord_tones`: the tonic that stays in the bass as a pedal point under the reading's chord, a dominant or
   * leading-tone chord. It is among the notes `outside`, but need not move on by step, and is not the chord's bass. */
  pedal?: string;
  /** `order.chord_tones`: the notes of `outside` that each time move on at once by step to a member of the chord. They count
   * for less than other notes outside it. */
  ornamental?: string[];
  /** `order.chord_tones` and `order.complete`: the sixth above the bass (`note`) that comes in after the start of the beat in
   * place of the chord's fifth (`member`), which does not sound, over the tonic or the dominant. The note counts as outside the
   * chord still, but its fifth, though in `missing`, does not count as missing. */
  in_place_of_fifth?: { note: string; member: string };
  missing?: string[];
  /** `order.six_four`: whether the reading's chord is a triad over its fifth; if so, it comes later, unless it stands
   * in one of the two uses below. */
  is_six_four?: boolean;
  /** `order.six_four`: whether that six-four is a pedal one, over a bass that stays from a triad in root position. */
  is_pedal?: boolean;
  /** `order.six_four`: whether that six-four is on the tonic and delays the dominant that follows over the same bass.
   * `order.position`: whether the reading's chord makes such a six-four there, so that it comes first over its fifth. */
  is_cadential?: boolean;
  /** `order.six_four`: whether the reading's chord is a triad in first inversion over the fifth degree or the tonic that the
   * notes do not set apart from the six-four over the same bass; if so, it comes as late as a six-four. */
  is_apparent_six_three?: boolean;
  /** `order.key_fit`: how well the reading's key fits the music heard, the likelier the higher. */
  fit?: number;
  /** `order.key_fit`: how many of the 24 keys come before the reading's; this decides. */
  key_rank?: number;
  /** `order.key_fit`: the closely related key just before which the reading's key comes, since the music last closed in
   * the reading's key. */
  displaces?: string;
  /** `order.key_fit`: where the tonic of that close came without its third, the third degree heard last before it. */
  third_before?: string;
  /** `order.key_fit`: the closely related key just before which the reading's key comes, since the music is resolving into
   * the reading's key. */
  resolves_before?: string;
  /** `order.key_fit`: the cadence in the reading's key to which the moment leads, where the key owes its place to it. */
  leads_to?: ArrivalAhead;
  /** `order.key_fit`: why the moment keeps the reading's key from when it was first heard, where it does. */
  kept_by?: KeptBy;
  segments?: [number, number];
  /** `order.key_fit`: what the chords that come in around the moment are in the reading's key, in the order heard. */
  chords?: ChordInKey[];
  /** `order.near_tonic`: the note the reading's chord is placed by, its root, or its member farthest from the tonic of the
   * key where the chord holds a note outside the key (`is_chromatic`), and how many fifths lie between that note and the
   * tonic. */
  placed_by?: string;
  is_chromatic?: boolean;
  fifths?: number;
  lowest?: string;
  /** `order.bass`: the note of an earlier, stronger beat that goes on as the chord's bass beneath the moment. */
  beneath?: string;
  /** `order.bass`: the note in the bass at the moment, where the chord is named both over it and over another note that only the
   * music around the moment shows as its bass. */
  sounding?: string;
  bass?: string;
  /** `order.bass`: whether the bass has only moved on from the reading's bass through the notes of its chord, within the bar. */
  is_arpeggiated?: boolean;
  /** `order.position`: whether the reading's chord is in inversion; if so, it comes later. */
  is_inverted?: boolean;
  /** `order.numeral`: where another reading names the same chord in the same key, whether this one names it by way of a degree, as its
   * dominant or otherwise; the chord's own numeral comes first, then the dominant. */
  by_way?: "dominant" | "other";
}

/**
 * What a hypothesis remembered as a chord arrived: the key it held (the memory kind `memory.key_held`), the
 * dominant chord whose goal it awaited (`memory.open_items`), and the last cadence it heard
 * (`memory.cadences_heard`). Times are in quarter notes.
 */
export interface Remembered {
  key: string;
  /** When the key's area began. */
  since: number;
  /** The key of the piece's first area. */
  home: string;
  /** The key of the area before, if any. */
  before?: string;
  /**
   * The keys that some interpretation had held as its main key ever since the piece began: several while the opening was
   * open between them, one once it had settled.
   */
  opening_keys?: string[];
  /** What had confirmed the key by then, if anything. */
  confirmed_by?: KeyConfirmation;
  /** The dominant chord, in its key or applied, whose goal was awaited then, if any. */
  awaited?: AwaitedDominant;
  /** The last cadence heard before then, in any key, if any. */
  last_cadence?: CadenceHeard;
}

/** A cadence heard, in the key it was heard in, and when its last chord arrived. */
export interface CadenceHeard {
  kind: "authentic_cadence" | "cadential_six_four";
  key: string;
  at: number;
}

/** A dominant chord heard and the goal it points to, the tonic chord of the key it is the dominant of. */
export interface AwaitedDominant {
  /** When the notes that identify it had all sounded, for the first of a run of dominants on its root. */
  at: number;
  /** Its Roman numeral as heard there, in root position, such as "V7/IV". */
  figure: string;
  /** The key it was heard in. */
  key: string;
  /** The key it points to. */
  goal: string;
  /** Whether it was heard as applied to another degree. */
  applied: boolean;
}

/**
 * What confirmed a key, and when: where the last slice of a phrase that ended at a fermata begins, where the
 * tonic of an authentic cadence arrived, or where the dominant that resolved a cadential six-four arrived.
 */
export interface KeyConfirmation {
  kind: "phrase_ending" | "authentic_cadence" | "cadential_six_four";
  at: number;
}

/** A chord offered whatever its key, with the strongest reading that holds it. */
export interface ChordOffer {
  chord: string;
  inversion: number;
  /**
   * True for the figure heard at the beat: the bass and the seventh sounding at the beat
   * inside a harmony that some reading holds, though no reading holds the chord in this form.
   */
  heard_at_beat: boolean;
  /**
   * True for the other spelling of the dominant: the leading-tone triad beside a dominant seventh whose root is
   * silent, or the dominant seventh beside the leading-tone triad, which no reading holds in this form.
   */
  rootless?: boolean;
  /**
   * True for the supertonic triad over the subdominant's bass, with its root a sixth above that bass sounding where
   * the subdominant's fifth is silent: ii6 beside IV, or ii°6 or the Neapolitan sixth beside iv.
   */
  subdominant_sixth?: boolean;
  /** True for the seventh chord of the reading that holds it without its seventh, which is silent at the moment. */
  without_seventh?: boolean;
  /** True for the chord of the reading that holds it with the other of its root and third as the bass, which the bass arpeggiates. */
  arpeggiated_bass?: boolean;
  /** True for the harmony of the reading that holds it over the bass at the moment itself, the lowest note of the beat so far. */
  bass_at_moment?: boolean;
  /**
   * For a chord that no reading holds in this form, such as a figure heard at the beat, another spelling of the
   * dominant or a triad without its seventh, the Roman numeral it makes of the harmony of the reading that holds it.
   */
  heard_as?: Reading;
  held_by: Reading;
}
/** The readings offered for a slice, from the states held after the slice `beam_slice`. */
export interface Offered {
  beam_slice: number;
  /** When they can be given: once the music that the rules listened to has been heard, in quarter notes. */
  given_at?: number;
  joint: JointOffer[];
  chords?: ChordOffer[];
}
export interface KeyRival {
  key: string;
  reading: Reading;
  rivalry: "scope" | "common_chord" | "same_chord" | "different_chord";
  parted: number | null;
  parted_measure: string | null;
}

export interface KeyStatus {
  open: boolean;
  leading_key: string;
  leading_reading: Reading;
  rival: KeyRival | null;
}

/** A span of the main line: one chord in one key. */
export interface Segment {
  start: number;
  end: number;
  measure: string;
  reading: Reading;
  status: Status;
  /** The readings offered for the span's first slice at the time. */
  offered: Offered;
  /** The readings offered for it once settled, as the bench judges them. */
  settled?: Offered;
  key_status: KeyStatus | null;
}

export interface Place {
  slice: number;
  time: number;
  measure: string;
}

/** A phrase ending with the runs of slices, first to last, after which the division held has it. */
export interface HeldPlace extends Place {
  moments: [number, number][];
}

export interface Revisable<Top, Revised> {
  top: Top[];
  only_held_at_moment: Revised[];
  only_in_top: Revised[];
}

export interface CadenceName {
  kind: string;
  key: string;
}

export interface CadencePlace extends CadenceName, Place {
  /** Whether it is an authentic cadence that the notes bear out and that arrives on a beat. */
  is_clear?: boolean;
}

/** A cadence with the runs of slices, first to last, after which the reading held has it. */
export interface HeldCadence extends CadencePlace {
  moments: [number, number][];
}

export interface CadenceChord {
  role: string;
  time: number;
  chord: string;
  figure: string;
  key: string;
}

export interface Finding {
  rule: string;
  found: string;
}

export interface CadenceAlternative {
  cadence: CadenceName | null;
  within_reading: boolean;
  time?: number;
  trace: Finding[];
}

export interface Cadence extends CadencePlace {
  status: Status;
  chords: CadenceChord[];
  trace: Finding[];
  alternatives: CadenceAlternative[];
}

export interface PhraseAlternative {
  place: Place | null;
}

export interface PhraseEnding extends Place {
  status: Status;
  cadence: CadenceName | null;
  trace: Finding[];
  alternatives: PhraseAlternative[];
}

/** A chord that belongs to both keys of a key change, with its Roman numeral in each. */
export interface Pivot {
  /** Where the chord begins. */
  time: number;
  measure: string;
  chord: string;
  from_figure: string;
  to_figure: string;
  /** The double label, such as "C: IV = G: I". */
  label: string;
}

/** A key change as one reading has it: where its new key begins, and how it passes into that key. */
export interface KeyChangeReading {
  time: number;
  measure: string;
  from: string;
  to: string;
  passage: "pivot" | "no_common_chord" | "change_of_mode";
  pivot: Pivot | null;
}

/** A key change of the reading ranked first at the end. */
export interface KeyChange extends KeyChangeReading {
  /** The index of the first span in the new key. */
  span: number;
  pivot_span: number | null;
  trace: Finding[];
  /** The slice after which the listener first held this key change. */
  heard: Place | null;
}

/** A key change with the runs of slices, first to last, after which the reading held has it. */
export interface HeldKeyChange extends KeyChangeReading {
  moments: [number, number][];
}

/** A stretch that turns toward another key within the key around it, as one reading has it. */
export interface TonicizationReading {
  /** Where the first chord of the stretch begins. */
  start: number;
  /** Where the last chord of the stretch begins. The stretch ends where that chord ends in the reading. */
  last: number;
  measure: string;
  /** The key around the stretch, which the listener keeps as the key. */
  home: string;
  /** The key that the stretch turns toward. */
  key: string;
  /** The Roman numeral of the tonicized key's tonic triad in the key around it, such as "V". */
  degree: string;
  /**
   * How the reading writes the stretch: with chords applied to the tonicized key, such as V7/V,
   * or in the tonicized key, as a key area that it enters and leaves at once without confirming it.
   */
  notation: "applied_chords" | "brief_key_area";
}

/** A tonicization of the reading ranked first at the end. */
export interface Tonicization extends TonicizationReading {
  end: number;
  /** The indices of the first and the last span of the stretch. */
  spans: [number, number];
  trace: Finding[];
  /** The slice after which the listener first held this tonicization. */
  heard: Place | null;
}

/** A tonicization with the runs of slices, first to last, after which the reading held has it. */
export interface HeldTonicization extends TonicizationReading {
  moments: [number, number][];
}

/** A reading offered at a moment, as the offer list gives it. */
export interface OfferedHearer {
  /** Its rank among the readings offered, from 1, shared by readings that no comparison tells apart. */
  rank: number;
  /** True where another reading offered at the moment shares its rank. */
  shares_rank?: boolean;
  key: string;
  figure: string;
  /** True for a reading recalled from those offered at the time. */
  recalled?: boolean;
}

/**
 * A cadence, phrase ending, key change or tonicization that readings offered where it arrives or begins hear,
 * judged as they stand two bars later.
 */
export type OfferedMark<Mark> = Mark & {
  /** The offered readings that hear it, in offer order. */
  heard_by: OfferedHearer[];
  /** The slice after which the offered readings are judged, from which the listener knows of it. */
  heard: Place;
  /** "Interpretive" where some reading offered at its place does not hear it, otherwise "Determined". */
  status: Status;
  /** Whether the reading ranked first at the end has it too, which only the whole-piece view may read. */
  in_top: boolean;
};
