# What the sources fix and what they leave open

harmo works on the assumption that harmonic analysis is deterministic up to a point, and that the parts open to interpretation can be marked as such. This page sets out where the project's sources draw that line: what they say the notes decide, what they leave to the analyst, and where they disagree with one another or leave the line unclear. The last section lists, for developers, where the engine treats a question as open or as settled without a source, or against one.

The sources are those that the rules cite, listed in `crates/harmo/src/rules/sources.rs`:
- **Kostka, Payne and Almén 2023**, *Tonal Harmony*, 9th edition: the textbook most rules cite.
- **Burstein and Straus 2016**, *Concise Introduction to Tonal Harmony*. Its pages are those of the ebook, which numbers its pages from the cover.
- **Caplin 2024**, *Cadence: A Study of Closure in Tonal Music*.
- **Temperley 2001**, *The Cognition of Basic Musical Structures*, and **Temperley 2007**, *Music and Probability*.
- **Condit-Schultz, Ju and Fujinaga 2018**, a study of several experts' analyses of the same Bach chorales, cited here as Condit-Schultz et al.

Every page cited below was checked against the text of the source.

## Three kinds of statement

The sources make three kinds of statement about a passage, and only the third makes a question open:
- **A definition or a fact**, which the notes settle: what notes a dominant seventh chord has, which member of a chord is in the bass. Two analysts who agree on the notes agree on these.
- **A tendency**, stated with words such as "usually", "almost always" or "preferably": suspensions almost always fall on accented beats (Kostka, Payne and Almén 2023, p. 195). A tendency says which reading is more likely, not that the other is wrong. The engine's rules turn tendencies into scores. Temperley's rules of harmony and key are of this kind by design: a few well-formedness rules define which analyses are possible, and preference rules give each possible analysis a score (2001, p. 15), as where "metrically weak ornamental dissonances are preferred" (p. 154).
- **A question left to the analyst**, where the source says that either reading is correct, that the line is not clearly defined, or that listeners differ. These are the questions open to interpretation, and the engine offers each of their readings where the notes allow it.

The sources also say plainly that analysis is not fully determined. Kostka, Payne and Almén write of one passage analyzed two ways that "there is no right or wrong here—there are just the interpretations of different listeners" (2023, p. 299). Condit-Schultz et al. find that "harmonic theory is underspecified with regards to many musical passages", and that analyses, "even by the same analyst", can be "extremely inconsistent" (2018, p. 67). Temperley's models produce one analysis, but he notes that in assuming "a single analysis shared by all listeners" he assumes "a degree of uniformity that is not really present" (2001, p. 9).

## What the sources fix

**Chord types.** A triad is major, minor, diminished or augmented, and tonal music uses five common types of seventh chord: major seventh, dominant seventh, minor seventh, half-diminished and diminished seventh (Kostka, Payne and Almén 2023, pp. 38–41). An augmented sixth chord has the lowered sixth degree in the bass and the raised fourth degree above it (p. 382).

**The bass and the inversion.** The bass is the lowest voice (Kostka, Payne and Almén 2023, p. 21), and "the inversion of a triad or seventh chord is determined only by what member of the chord is in the bass" (p. 43). Which note counts as the bass where the lowest voice moves under one chord is a judgment (see [below](#which-note-is-the-bass)).

**Nonchord tones are classed by how they are approached and left.** A passing tone fills the space between two other tones by step (Kostka, Payne and Almén 2023, pp. 186–187); a neighbor tone leaves a tone by step and returns to it (p. 195); a suspension is held over from the chord before and resolves down by step, and its preparation and resolution are almost always chord tones (p. 195), and a retardation resolves up (p. 198); an appoggiatura is approached by leap and left by step (p. 205); an escape tone is approached by step and left by leap in the other direction (p. 207); an anticipation moves early to a note of the next chord (p. 208); a pedal point begins as a chord tone and becomes a nonchord tone as the harmonies above it change, and may be struck again or broken by rests (pp. 210–211). The engine classes each note outside a chord so, following the note's own line, its part and voice, to the note before it and the notes up to two quarter notes after it (`chord.ornamental_dissonance`); a note held into a chord is judged first as a suspension or retardation, and a note after silence in its line fits no kind. A note of no kind costs the chord in full, and a note of a kind costs it less only where a note a step away follows it at once (Temperley 2001, pp. 153–154). The sources differ at the edges. Burstein and Straus require chord tones on either side of passing and neighbor tones (2016, p. 129), where Kostka, Payne and Almén class each kind by its approach and leaving alone (p. 186) and let the tones a passing tone connects be nonchord tones themselves (p. 187); the engine judges only the motion. Burstein and Straus's incomplete neighbor is approached by step and left by leap, or approached by leap and left by step, in either direction (p. 133), where Kostka, Payne and Almén's escape tone leaves by leap in the direction opposite its approach and an approach by leap makes an appoggiatura (pp. 205, 207); the engine names an escape tone where the directions are opposite and an incomplete neighbor where they are the same. In the Bach chorales, Condit-Schultz et al. take a dissonant note to be a nonchord tone, and a note that fits none of these figures to be a chord tone (2018, pp. 67–68).

**Scales, diatonic chords and the chords that can be tonicized.** In minor the sixth and seventh degrees vary (Kostka, Payne and Almén 2023, p. 65), which gives the triads common in minor (p. 58). Only major and minor triads can be tonicized by secondary dominants, since a tonic is always major or minor (p. 256). A leading-tone triad or diminished seventh chord can tonicize a major or minor triad, but a half-diminished seventh can tonicize only a major one (p. 297).

**Keys.** Relative keys share a key signature (Kostka, Payne and Almén 2023, p. 11). The closely related keys of a key are those whose signatures differ from it by at most one sharp or flat, which are the keys of the major and minor diatonic triads of the home key (pp. 300–301). A key respelled enharmonically is the same key, and a move between parallel keys, such as C major and C minor, is a change of mode, not a modulation (p. 300). Temperley treats keys spelled differently as different keys, since they have different profiles (2001, p. 187).

**The function of a few chords.** The cadential six-four, the tonic triad with its fifth in the bass before a cadential dominant, "does not represent a tonic triad": its sixth and fourth are suspensions or appoggiaturas over the dominant (Kostka, Payne and Almén 2023, p. 135; Caplin 2024, p. 59). The dominant and the leading-tone chord "share the dominant function", so a move from one to the other "is not considered to be a 'progression' at all" (Kostka, Payne and Almén 2023, p. 102).

**Pivot chords.** A modulation through a common chord passes through a chord that is diatonic in both keys (Kostka, Payne and Almén 2023, pp. 302–303; Burstein and Straus 2016, p. 371).

**The keys in which a chord can be heard.** A chord is heard in the key the music holds, or as the way into a new key: a modulation enters the new key at a chord common to both keys, or at the first chord that works more naturally in the new key than in the old (Kostka, Payne and Almén 2023, pp. 302, 304), and the common chord may be altered in either key or in both, as a secondary, borrowed, Neapolitan or enharmonically respelled chord (pp. 313–314, 370–371, 406–407; Burstein and Straus 2016, pp. 453, 457, 460). Applied chords are named in the key of the passage (Kostka, Payne and Almén 2023, p. 256), and no source reads a chord in a key that the music neither holds nor is entering. Before the first chord no key is held, so the first chord may be heard in any key (Temperley 2007, p. 83; Caplin 2024, p. 21). Which of the keys left a listener prefers, how closely related they are and whether the new key is confirmed are tendencies or questions left to the analyst (below). In the engine, `key.entry` lets a reading in another key than the one held open only at a chord whose notes all lie in the new key's scale or that is a chord of the key held, whatever its spelling. Since almost every triad and dominant seventh is a chord of the key held, diatonic, applied or borrowed, the rule rules out few readings.

**What makes a modulation and what makes a tonicization**, in Caplin's terms: a modulation's new tonic is "confirmed as such by cadential function", and a tonicized region "does not receive cadential confirmation" (2024, pp. 588, 591). Burstein and Straus agree that a modulation is "most importantly" confirmed with a cadence (2016, p. 374). Kostka, Payne and Almén count a cadence as one sign among several (see [Where the sources disagree](#where-the-sources-disagree)).

**Cadences.** The sources agree on the core types. A perfect authentic cadence is V or V7 to I, both in root position, with the tonic in the melody at the end (Kostka, Payne and Almén 2023, p. 145; Caplin 2024, p. 56; Burstein and Straus 2016, p. 122). An imperfect authentic cadence is an authentic cadence that is not perfect (Kostka, Payne and Almén 2023, p. 146; Caplin 2024, p. 82). A deceptive cadence replaces the final tonic, usually with the submediant (Kostka, Payne and Almén 2023, p. 147; Caplin 2024, p. 60). A half cadence ends on the dominant (Kostka, Payne and Almén 2023, p. 147; Caplin 2024, p. 23). A cadence's final chord arrives where it first sounds (Caplin 2024, p. 31). The sources differ on which inversions and which other progressions count (see [below](#where-the-sources-disagree)).

**Phrase endings.** The last note of a piece ends a phrase (Temperley 2001, p. 71). In the Bach chorales, Condit-Schultz et al. place a phrase ending wherever all four voices reach a fermata (2018, p. 69); this is a convention of their data for chorales, not a general rule.

## What the sources leave open

Each question below is one the sources leave to the analyst. For each, the page says which readings it allows, what must hold in the notes for each to stand, and how the engine treats it: where it keeps both readings in the search, offers the other beside the first, or counts the other as acceptable when it compares its readings with the experts' ([measures.md](measures.md#practical-verdicts)).

### Tonicization or modulation

- **The question:** whether a passage in another key is a brief tonicization within the main key or a real change of key.
- **The readings:** in C major, a D major chord followed by G major can be V/V and V, staying in C, or V and I in G.
- **What must hold:** for a modulation, the music goes on in the new key and, in Caplin's view, a cadence confirms it there (Caplin 2024, p. 588; Kostka, Payne and Almén 2023, p. 256). Signs that make a modulation more convincing are a cadential six-four and dominant, or V/V, in the new key, time spent there, and its accidentals used consistently (Kostka, Payne and Almén 2023, pp. 298–299). These are tendencies, not conditions.
- **The sources:** the line "is not clearly defined in tonal music, nor is it meant to be" (Kostka, Payne and Almén 2023, p. 298); "listeners frequently will disagree as to whether a particular passage really modulates" (p. 312); many short modulations "might more properly be called tonicizations" (p. 315); "there is no strict dividing line", and a passage "might be characterized either way" (Burstein and Straus 2016, p. 374); "it is unclear whether to consider it a modulation or not" (Temperley 2001, p. 222). Caplin hears a cadence in the dominant's key followed at once by the home key both ways: as a cadence in the new key and as a half cadence of the old, both "entirely operative in our listening experience" (2024, pp. 121–122).
- **In the engine:** both readings are kept in the search, and the other is offered beside the first even when its score is far below (`crates/harmo/src/offers/offer/related_keys.rs`, `crates/harmo/src/offers/offer/tonic_arrival.rs`, `crates/harmo/src/offers/added/tonicized_key.rs`). A chord reached through a dominant applied to it is offered as the tonic of its own key with no further sign, since "one listener might find that a very short passage tonicizing a new key is enough to make a convincing modulation" (Kostka, Payne and Almén 2023, p. 298). The key status of a span names the rivalry as tonicization or modulation. A reading that answers the question otherwise than the expert is defensible (the relation `Tonicization` on the whole label, and the key relation of the same name); an applied chord against the same chord read in its key counts so where the music after the expert's applied chord goes on with a chord of that key. A key judged alone that hears the expert's key only as tonicized counts so only where no cadence in the expert's labels confirms that key, since a tonicized region "does not receive cadential confirmation" ([measures.md](measures.md#key-alone)).

### Where a change of key happens

- **The question:** at which chord a modulation takes place.
- **The readings:** going from C major to G major through a C major chord, that chord as I in C or as IV in G; more generally, the change written at any of the chords common to both keys before the first chord that belongs only to the new key.
- **What must hold:** the chords between the two places are diatonic in both keys (Burstein and Straus 2016, p. 371).
- **The sources:** finding the point of modulation "is open to differing interpretations, but often, this chord contains an accidental not found in the first key", or is a tonic six-four in the new key (Kostka, Payne and Almén 2023, p. 304).
- **In the engine:** the same chord in a key that the first reading's interpretation holds shortly before or after the moment is offered beside it (`crates/harmo/src/offers/offer/related_keys.rs`). A reading that places the change at another chord up to 8 quarter notes away is defensible where every chord between is common to both keys (the relation `Pivot` on the whole label, and the key relation `Placement`).

### A seventh that sounds for only part of a chord

- **The question:** whether a seventh above a triad is a member of the chord or a nonchord tone.
- **The readings:** V7 or V with a passing tone.
- **What must hold:** the seventh sounds for part of the chord's duration. How long it sounds, and whether it is held into the next chord, decides which reading is more natural (Kostka, Payne and Almén 2023, p. 247).
- **The sources:** where the seventh occupies only a portion of the chord, "the chord may be labeled either as a 7th chord or as a triad with an NCT; either analysis is correct" (Kostka, Payne and Almén 2023, p. 219); "the chord 7th could be analyzed as an NCT, as is frequently the case with seventh chords of all types" (p. 247). Condit-Schultz et al. list "are sevenths chords true harmonies, or are they always decorative?" first among the questions on which analysts differ (2018, p. 67).
- **In the engine:** the triad and the seventh chord are kept as rivals in the search (`chord.seventh_rival`, and the seventh parents of [search.md](search.md#what-happens-at-each-slice)); a seventh chord whose seventh does not sound at the moment is also offered as the triad. The other answer is defensible (the relation `Seventh`, and the chord relation of the same name).

### A brief chord, or part of the chord around it

- **The question:** whether a short chord between two statements of another is a harmony of its own or an embellishment of the chord around it.
- **The readings:** I–V4/3–I6, or I throughout with passing tones.
- **What must hold:** the brief chord lies between the same chord on either side, and is a passing or neighbour chord: its bass is held or moves by step from the bass before it and to the bass after it. Accented, complete chords favour a harmony of its own; weak, stepwise motion favours the embellishment.
- **The sources:** embellishing chords that "involve a passing or neighbor tone in the bass" are passing or neighbor chords (Burstein and Straus 2016, p. 330), and of these one may label "all the chords", "or … just the underlying harmonies, depending on the level of detail desired" (p. 331); "perhaps the most common source of uncertainty is whether something constitutes a chord, or is just an ornamental event", and of one passing chord, "we hear it both ways at once" (Temperley 2001, pp. 221–222); "some theorists prefer not to assign a roman numeral to passing six-fours" (Kostka, Payne and Almén 2023, p. 137). Condit-Schultz et al. list consonant passing tones and passing chords among the questions on which analysts differ (2018, p. 67).
- **In the engine:** a chord that began within the last two quarter notes and a chord held longer are kept side by side at two levels of detail (`chord.segmentation_rival`). The other answer is defensible where the brief chord lasts a quarter note or less and its bass is held or moves by step on either side (the relation `Detail`).

### The cadential six-four written as I64 or as V

- **The question:** how to label the six-four chord over the dominant before a cadence.
- **The readings:** I64–V, or V64–53, the dominant delayed by its sixth and fourth.
- **What must hold:** the tonic six-four over the dominant in the bass, followed by the dominant. Its function is not open: it is dominant either way (see [What the sources fix](#what-the-sources-fix)).
- **The sources:** the matter "has led to much debate over the years as to what symbols to use", and "your instructor may prefer" V64–53 (Kostka, Payne and Almén 2023, p. 135); it is "sometimes called either a I 6/4 or a V 6/4, to reflect these two interpretations" (Temperley 2001, p. 221).
- **In the engine:** both are kept as rival candidates wherever a slice sounds only a six-four over the fifth degree (`function.cadential_rival`). The two labels count as one reading written differently (the relation `SixFour`).

### Which note is the bass

- **The question:** which note is the bass where the lowest voice moves among the chord's notes, as in an arpeggiated bass, or where the note struck with the chord is not the lowest that sounds under it.
- **The readings:** I or I6, where C and E both take turns as the lowest note under one C major chord.
- **What must hold:** each candidate sounds as the lowest note under the chord, with other notes above it. Metric placement, duration and register favour one or the other.
- **The sources:** "your analysis of the 'real' bass note will depend on the context, taking into account such factors as metric placement, duration, and register" (Kostka, Payne and Almén 2023, p. 134). Caplin describes one bass as an arpeggiated embellishment of the real bass and then gives the other perspective (2024, p. 60). The line between this question and the fact that the bass names the inversion is discussed [below](#where-the-line-is-unclear).
- **In the engine:** the note struck with the chord is kept as a rival bass (`chord.bass_rivals`), and the chord as heard at the beat, over the bass sounding at the moment, over the other note of an arpeggiated bass, or over a bass the listener remembers, is offered beside the first reading. The other answer is defensible where the bass it names is the lowest note sounding under another (the relations `Inversion`, `Bass` and `Arpeggio` on the whole label, and the chord relation `Bass`).

### Chords over a pedal point

- **The question:** whether the chords above a held bass are written with inversions.
- **The readings:** IV over a held tonic, or IV64.
- **What must hold:** the bass is held, or restruck, under two or more chords, beginning and ending as a chord tone.
- **The sources:** "inversions above the pedal point are not indicated", which "is generally a good practice to follow" (Kostka, Payne and Almén 2023, p. 210).
- **In the engine:** another inversion of the chord above a pedal point counts as written differently (the relation `Pedal`), and the chord of the pedal note named over the whole pedal as defensible, a level of detail (the relation `PedalChord`).

### The harmony of a single line or two voices

- **The question:** which chords a melody alone, octaves or two voices imply.
- **The readings:** several, each consistent with the notes heard.
- **What must hold:** the notes nearby state no complete chord.
- **The sources:** analyses of nonchord tones in "melodies alone are arbitrary", and an analysis given is "one interpretation (others are possible)" (Kostka, Payne and Almén 2023, p. 213); with two lines, "the chords are necessarily incomplete" (p. 153); for implied harmonies, "more than one good solution is possible" (p. 131); the harmonies of a melody "are not uniquely identified by the pitches present" (Temperley 2001, p. 160).
- **In the engine:** a slice with a single pitch class counts for less in a chord's fit, so the harmony already heard tends to continue under it (`chord.compatibility`). Moments whose notes state no chord are measured apart from the rest ([measures.md](measures.md#thin-textures)), and there another chord that fits the notes as well as the expert's, at the moment and over the expert's whole chord, is defensible (the chord relation `Implied`). Temperley's model chooses harmonies for spans, not single notes, and its strong beat rule keeps a single note of a line from being taken as a chord of its own (2001, p. 160).

### A chord with an added sixth

- **The question:** whether a triad with the sixth above its root is that triad with an added note or the seventh chord a third below.
- **The readings:** IV with an added sixth, or ii65; iv with an added sixth, or iiø65.
- **What must hold:** the sixth sounds with the triad.
- **The sources:** "perhaps a better explanation" of a iiø65 "is that it is a ivadd6" (Kostka, Payne and Almén 2023, p. 240); "whichever analysis you choose, the cadence is plagal" (p. 419).
- **In the engine:** no rule keeps both readings in the search. The other reading is defensible where the sixth sounds (the chord relation `AddedSixth`).

### The dominant and the leading-tone chord

- **The question:** whether V, V7 and vii° are told apart.
- **The readings:** V65 or vii°6 over the leading tone, where the dominant's root does not sound; V7 or vii°7 written in turn over one harmony.
- **What must hold:** the two chords share their bass and most of their notes.
- **The sources:** Condit-Schultz et al. list the V, V7 and vii° chords, which "share many pitch classes and have similar musical function", as a question on which analysts differ (2018, p. 67). Kostka, Payne and Almén say the two share the dominant function (2023, p. 102), and Burstein and Straus that V43 and vii°6 are "extremely similar" (2016, p. 198). Neither textbook says that a dominant seventh without its root is the leading-tone chord.
- **In the engine:** the dominant named the other way is offered beside a reading whose dominant's root does not sound. The other reading is defensible where the dominant's root is silent (the relation `Rootless`), where the expert writes the two in turn and the reading names the expert's bass or the lowest note sounding (the relation `Dominant`), and otherwise over either of those basses (the chord relation `Dominant`).

### Whether a passage ends with a cadence, and which

- **A dominant–tonic progression, as a cadence or as a prolonged tonic.** I–V–I can close a phrase or prolong its opening tonic; Caplin calls this an ambiguity of progression types and leaves it to the formal context: at the end of a thematic unit with a closing melody it is likely a cadence, at the start likely a prolongation (2024, p. 24).
- **Two cadences in a row.** When a cadence is followed by another, Caplin gives three views, that the first closes, the second, or both, and writes that "it is not clear that we can decisively invoke any one as the definitive way" (2024, p. 45).
- **An imperfect authentic cadence with the fifth degree in the melody.** It may be better heard as a perfect cadence whose melody lies in an inner part, and "the topic requires further research" (Caplin 2024, pp. 92–93).
- **A held dominant.** Hepokoski and Darcy hear a dominant that first ends a half cadence go on to become the penultimate chord of an authentic cadence; Caplin "cannot rule it out as a theoretical possibility" (2024, p. 52, note 216).
- **A cadence in the dominant's key followed at once by the home key**, heard both as a perfect cadence in the new key and as a half cadence in the old (Caplin 2024, pp. 121–122).
- **In the engine:** each interpretation has its own cadences, so different readings can hear different cadences at a moment, and a half cadence held inside an authentic cadence marks the cadence open to interpretation. That half cadence is offered where the reading's division into phrases ends a phrase on its dominant. The cadence rules settle the first four questions one way, as the developer list below records.

### Where phrases end

- **The question:** where phrases end, and whether a group is a phrase or part of one.
- **The sources:** "there is a good deal of subjectivity involved in identifying phrases. What sounds like a phrase to one listener might be a subphrase to another" (Kostka, Payne and Almén 2023, p. 151); "you might hear two-measure phrases … instead" (p. 155).
- **In the engine:** other endings within a margin of the first are offered (`phrase.alternative_ending`). A cadence favours an ending where it arrives, but an ending needs none (`phrase.cadence`), so the reader takes no side on whether a phrase must end with a cadence (see [below](#where-the-sources-disagree)). In the search that holds a listener state, with the readings offered by its states, no division is chosen: every ending in play that the notes have not contradicted is offered, at a cadence, at a gap and at the end of the piece (`crates/harmo/src/readers/phrase/conditions.rs`; [design](design/listener-state.md#phrase-endings)).

## Where the sources disagree

- **Which progressions are cadences.** Kostka, Payne and Almén admit an imperfect authentic cadence with an inverted chord or with vii° in place of V, a half cadence on any V, the plagal cadence IV–I and the Phrygian half cadence (2023, pp. 146–148). Caplin requires a root-position dominant for every genuine cadence (2024, pp. 23, 31), as Burstein and Straus do for the half cadence (2016, p. 122); he calls the plagal cadence "a fiction, at least for the classical repertory" (2024, p. 24) and the Phrygian half cadence rare in the classical style (p. 114). Caplin grants that his root-position requirement is axiomatic, so that he "cannot claim" the opposing view "is wrong" (p. 102).
- **Which chords replace the tonic in a deceptive cadence.** Caplin accepts VI, VII6/V or I6 (2024, p. 60); Kostka, Payne and Almén name the submediant usually, "but others are possible" (2023, p. 147).
- **What confirms a modulation.** For Caplin a cadence in the new key is part of the definition (2024, p. 588); Kostka, Payne and Almén name no cadence among the factors that "might contribute to convince the listener of a modulation, including the appearance of a cadential I64–V or V/V in the new key, the length of time spent in the new key area, and the consistent use of accidentals that distinguish the second key from the first key" (2023, pp. 298–299).
- **Whether a phrase must end with a cadence.** Kostka, Payne and Almén define a phrase as "terminated by a cadence" (2023, p. 150). Caplin's presentation phrase "never closes with a cadence", and he notes there is "simply no consensus" on whether a phrase must end with one (2024, p. 17 and note 27).
- **The diminished seventh chord.** Kostka, Payne and Almén root it on the leading tone; Temperley reads it as a dominant ninth without its root, and says his treatment differs from Kostka's (2001, p. 163).
- **Pivot chords in minor.** Kostka, Payne and Almén use the chords i, ii°, III, iv, V, VI and vii°, and others less often (2023, p. 303); Burstein and Straus allow any chord whose notes come from the ascending or descending melodic minor (2016, p. 384).

## Where the line is unclear

- **The bass names the inversion, but which note is the bass is a judgment.** Kostka, Payne and Almén fix the inversion by the member in the bass (2023, p. 43) and leave the "real" bass to context (p. 134). Of one arpeggiated bass they name the root as "the primary bass" and suggest marking the arpeggiation with arabic numerals or not at all (p. 115), which favours the root-position label in that case.
- **A diatonic chord with the notes of an applied one.** Because V/IV sounds like I, composers "most often use V7/IV" (Kostka, Payne and Almén 2023, p. 257), a tendency of composers rather than a rule of labelling; in minor, VII tonicizing III "should be labeled as V/III" (p. 263), while V/VI "would usually be analyzed as III" (p. 257).
- **Relative keys.** Minor music "has a decided tendency to drift" toward its relative major (Kostka, Payne and Almén 2023, p. 105), and moves between relative keys are common modulations (p. 300). Neither page says that a passage may be written in either key. The bench counts the relative key as an answer to whether the music has modulated, which is open (p. 298), only where an authentic cadence in it is heard nearby, the sign that confirms a modulation (Burstein and Straus 2016, p. 374; Caplin 2024, p. 588), and none in the expert's key, and otherwise as unexplained (`KeyVerdict::Relative`).
- **Chorale conventions.** Condit-Schultz et al.'s rules for nonchord tones and phrase endings were written for Bach chorales (2018, pp. 67–69); the sources do not say whether they hold for other textures.

## For developers: treatments without a source, or against one

These are places in the code where a question is treated as open or as settled with no source, or with a source that says otherwise. Values chosen by measurement on `tune` are expected and are listed only where they decide whether a question is open.

### Treated as open without a source

- **Margins and windows.** The offer margin, the margins of the readings offered by layer and the interpretive margin are calibration figures (see [search.md](search.md#settings)). The equivalences' tolerances, an eighth note for `Timing`, a quarter note for `Detail`, 8 quarter notes for `Pivot` and the defensible `Placement` (`crates/harmo-bench/src/runner.rs`), and the eighth note and quarter note of `Arpeggio` (`crates/harmo-bench/src/equivalence.rs`), are measured. `Timing` has no source at all, and the bench names it and counts it as unexplained.
- **Rootless dominant against the leading-tone chord** (`crates/harmo/src/theory/label/equivalence.rs`, `crates/harmo/src/offers/added/rootless.rs`): the sources say the two are similar and share a function (Burstein and Straus 2016, p. 198; Kostka, Payne and Almén 2023, p. 102), not that one is the other. Burstein and Straus compare V43 with vii°6 only; the code applies the relation to every inversion. Condit-Schultz et al. (2018, p. 67) support treating the question as open.
- **Another chord that fits the notes as well where the notes state no chord** (`ChordVerdict::Implied`, `crates/harmo-bench/src/practical/chord.rs`): the sources leave the harmony of a single line or two voices open, but the fit test that decides which chords count follows Pardo and Birmingham (2002), which is not among the sources.
- **The supertonic beside the subdominant** (`crates/harmo/src/offers/added/sixth.rs`): ii6 is offered beside IV citing only how inversions are named (p. 43). Kostka, Payne and Almén leave IV with an added sixth against ii65 open (p. 419), but call the sister reading of a dominant with a sixth for its fifth as iii6 "an error" (p. 420).
- **Search parents and offers with no source:** the parent in another key and the parents that hear where a key area began (`crates/harmo/src/engine/search.rs`), the merged-hearing offer (`crates/harmo/src/offers/offer/pool.rs`), and the beat figure among the chords offered by layer (`crates/harmo/src/offers/added/figure.rs`).
- **`key.tonic_rival`** (`crates/harmo/src/rules/key/tonic_rival.rs`) keeps every major or minor triad also as the tonic of its own key, including applied chords and V in minor. Its source defines the closely related keys as those of the diatonic triads "(only)", with minor taken from the natural minor (Kostka, Payne and Almén 2023, pp. 300–301), and does not say the key is open.
- **The parallel minor offered by layer** (`crates/harmo/src/offers/added/parallel_key.rs`): its citation of p. 300 concerns terms (a change of mode is not a modulation); only p. 362, on borrowed chords in longer passages of the parallel minor, bears on offering the other key.

### Treated as settled without a source

- **`function.vocabulary` is a hard constraint** (`crates/harmo/src/rules/function/vocabulary.rs`): in minor, ii7 and the major seventh on the subtonic have no reading, and IV7 and the raised vi° and viø7 have only applied readings, by measurement. A chord with a diatonic reading never gets an applied one, so the subtonic triad in minor is never V/III, although Kostka, Payne and Almén say VII tonicizing III "should be labeled as V/III" (2023, p. 263). There is no common-tone diminished seventh (p. 428).
- **The minor-major seventh** is a chord type (`crates/harmo/src/theory/chord.rs`) outside the five common types (Kostka, Payne and Almén 2023, p. 40).
- **The cadence rules settle open questions one way** (`crates/harmo/src/readers/cadence/rules.rs`): `prolonged_tonic` rejects I–V–I as a cadence except under a fermata, where Caplin leaves it to formal context (2024, p. 24): he hears it as likely cadential at the end of a unit with a closing melody, and a fermata marks an end (p. 191), but the rule does not ask for the closing melody and hears no cadence at the end of a unit without a fermata; `goal_of_passage` takes the first of two cadences in a row, where Caplin says no one view settles it (p. 45); `standing_on_dominant` rules out the held dominant that becomes penultimate (p. 52, note 216); `lone_arrival` and `half_arrival` reject a cadence in a single voice, where Caplin allows one in the bass or with the harmony clearly implied (pp. 114, 139); `deceptive_arrival` accepts only a root-position VI, where Caplin also gives VII6/V and I6 (p. 60).
- **Unsourced thresholds that decide a cadence or a key:** `GOAL_BARS = 2` (`crates/harmo/src/readers/cadence/reader.rs`), where Kostka, Payne and Almén say only "usually at least a few measures" (2023, p. 147); the bar counts and window of `restated_beginning`; the exception in `lone_arrival` after a dominant seventh; and the test for a confirmed key in `tonicization.brief_key_area` and the equivalence `Tonicization`, a root-position V–I followed by a chord on another root, which is a second definition of a confirming cadence apart from the cadence detector. A third, a root-position V–I in the expert's labels within 8 quarter notes, decides whether a key judged alone may hear the expert's key as tonicized (`KeyVerdict::Tonicization`); the root-position tonic in it has no page.
- **The point of modulation** (`crates/harmo/src/readers/modulation/`): the first chord that is not diatonic in both keys, though Kostka, Payne and Almén call the point open and also name a tonic six-four in the new key (2023, p. 304).
- **A tonic six-four is excluded** from the relations `Bass` and `Detail` on the reasoning that it may be cadential, without a page.
- **`chord.seventh_rival` is narrower than its source:** it covers only major triads and dominant sevenths, while Kostka, Payne and Almén speak of seventh chords of all types (2023, p. 247).
- **The cadences offered are judged against one label of one type** (`crates/harmo-bench/src/cadence/labels.rs`, `crates/harmo-bench/src/cadence/offered.rs`), so a cadence offered that answers one of the cadence questions above otherwise than the label counts as unexplained. Crediting the reinterpreted half cadence (Caplin 2024, pp. 121–122) wherever the analyst's next label returns to the home key was judged wrong at most places it touched: what tells the short turn to the dominant at the end of a unit from the close of a whole section in the dominant is form, which the bench does not read. The half cadence held inside an authentic cadence is offered only where the reading ends a phrase on its dominant (`crates/harmo/src/offers/offered/closure.rs`); offered wherever the detector holds it, it was mostly where no analyst marks a cadence.
- **Chorale conventions applied to all music:** a fermata ends a phrase in `key.phrase_close`, `function.picardy_third` and `memory.pitch` (Condit-Schultz et al. 2018, p. 69, on chorales).
- **A borrowed chord, for a key judged alone** (`borrows_from_minor`, `crates/harmo-bench/src/practical/key.rs`), is one holding the minor third or minor sixth above the tonic. Chords that hold only the minor seventh of the parallel minor, such as v and ♭VII, are left out without a source, because a chord applied to IV holds the minor seventh too; the parallel minor against them is unexplained rather than against a tendency.
- **`key.opening_tonic`** favours only the tonic, where its source allows "a tonic or a dominant triad", and that page is a guideline for writing, not for analysis (Kostka, Payne and Almén 2023, p. 180).
- **`key.signature`**: "a major-mode piece seldom turns to its relative minor" has no source.

### Contrary to the cited source

- **`crates/harmo/src/offers/offer/filter.rs`** cites Kostka, Payne and Almén 2023, p. 219, for naming a seventh chord only where its seventh sounds; the page says a partial seventh may be read either way.


### Supporting passages not cited

- Condit-Schultz et al. 2018, p. 67, on sevenths and on passing chords.
- Temperley 2001, p. 222, on tonicization.
