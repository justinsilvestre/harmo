# Design: explanations that come from the decisions themselves

The trace is built so (steps 2 and 3 below): it tells keys, chords and readings left out from the account of each reading, and nothing is recorded during the search. The rest is a proposal. It covers the explanation for learners (`harmo explain` and the viewer) and the trace for developers (`harmo explain --trace`).

## Summary

- **What is wrong.** The engine decides, and other code afterwards works out what to say about it. That code collects facts from every interpretation the engine followed, matches them by the name of a key or a chord, and sometimes computes them a second time by another method.
- **What changes.** Each step of the engine returns what it decided together with the notes and the earlier decisions it went by. An explanation follows one offered reading back through the steps that led to it and puts each step into words. No other code may write a sentence about the music or the engine.
- **One mechanism serves both.** The learner's explanation and the trace are two tellings of the same account.
- **What it guarantees.** A sentence can only report something that a step decided, for the reading being explained, with the notes that the step read.
- **What it can't guarantee.** That the engine's own hearing is right. Where the engine believes in a chord that the notes barely support, the explanation says "is heard as", names the notes that sound, and so shows the fault instead of hiding it.

## How explanations were made before

The trace has since been rebuilt (steps 2 and 3). The learner's text is still made as described here.

A judge marked at least one sentence untrue in 19 of 20 explanations of readings offered, and in all 10 of readings not offered. The causes of all 84 sentences marked have since been traced.

The learner's text is written by the viewer's code (`viewer/src/wording/`) from the analysis document, and the trace by `crates/harmo-cli/src/explain/trace/`, from events recorded in a second run of the search. Since 24 December most steps that keep or leave out a reading return a reason with the decision. The traces were still often untrue, for five reasons:

1. **The reason names a rule, not what the rule read.** The rule for a minor key's raised sixth finds two notes, E rising to F, and answers only "yes". The trace then attaches the chord that the interpretation happened to hold and says that the chord did it.
2. **Only keeping and leaving out were covered.** How a key comes into play, is settled or is confirmed changes what an interpretation holds without leaving anything out. Those changes were still reported at the side, by calls beside the code that makes them.
3. **Facts from all interpretations are put in one heap.** The trace looks up "the latest sign of F major" among everything any interpretation heard, so it may tell an event that the reading explained has no part in. At 50 places, 107 of the 248 signs of a key that it told differ from what the reading's own interpretations heard; 29 are in none of them.
4. **A name can stand for two things.** `VII7` in D minor names two chords, and a reading can be refused at several points. The refusal told may be another one's.
5. **The learner's text was left as it was.** It reads a history chosen for the telling, cadences and confirmations that are worked out only for the telling, and the reading held at the end of the piece, which nothing ranks. Some sentences are fixed text computed from nothing. In 9 of 19 explanations, "the listener has held X" names a key that the search didn't hold as established there; no judge noticed.

The branch `true-reasons` corrects most of the cases found, case by case. It also shows that following the reading's own interpretations works. But the events are still told at the side, and a new sentence can go wrong in the same ways.

## The design

### 1. A decision carries what it was made from

A test returns its answer with its **grounds**, never a bare yes or no. Grounds are of two kinds, which are different types in the code:

- **Heard:** a note, with its place. It can only be made by looking the note up in the score.
- **Held:** something the interpretation believed by then, such as the chord it hears or the key it is in. It is a link to the earlier step that decided that.

A step that changes what an interpretation holds returns the new state with the reason for the change. The fields of the state are private to the module that makes these changes, so other code can't change a key without giving a reason.

The two kinds decide the wording. Only a note that is *heard* may be said to sound. A chord that is *held* "is heard as", followed by those of its notes that sound.

### 2. The account is worked out again by the same code, not recorded

The search is a chain of steps: the interpretations after one slice of music follow from those before it and the notes. The interpretations are already stored. To explain a moment, the engine calls **the same step** on the stored interpretations and reads the reasons it returns, including those for what it left out. If the step doesn't give exactly the interpretations stored, the program reports an error instead of an explanation.

A trial did this for the keys of five pieces, 282,345 interpretations. The replay gave the stored keys for all of them, once the few decisions that the search takes for all interpretations at once were given to it.

So the search keeps no extra reasons, and there is no second recording to fall behind. For each slice it has to store what it now throws away: which keys were settled or given up for all interpretations at once, and how many of those stored carry other answers to an open question.

Keeping the reasons during the search instead would be cheap for keys (1–2% more time). But it would say nothing of the readings left out, which are far more, nor by which of several ways a reason came.

### 3. An explanation follows one way to one reading

The **account** of a reading is the chain of steps from the offer back to where its chord began and its key came into play. It is found by following links, never by searching for an event with the same name.

Several ways nearly always lead to the same reading, since the engine combines interpretations that come to hear the music alike. In the trial, 467 of 512 readings had ways that differ in where or how the key came. So the account needs a rule for what to tell:

- **It tells the notes, not the chord that one way happened to hold.** At the latest event, the ways of 130 readings differed in the chord, but in 123 of those they had read the same notes.
- **It tells the latest event since which the key has been in play,** and the trace says whether the key was in play before it on other ways. It doesn't say on how many: counting them means following every way back to the start of the piece, which took minutes and gigabytes in long pieces.
- **"Not yet", "no" and "only" are said of all ways.** "Not yet confirmed" needs a fact that covers every way to the reading. One way without a cadence isn't enough.

A reading that isn't offered has an account too: its ways end in steps that left it out. A name that stands for several chords is told as several. Each is told to have failed at its own last step.

### 4. The order is added up from the list that is told

What speaks against a reading is a list of items, each with its notes and amount. The total can only be made by adding up that list. `true-reasons` already does this. The list is made once, when the readings are put in order, and kept with the offer; now it is worked out again for the text.

### 5. A sentence is made only from a fact

Every kind of fact has one form of words for learners and one for developers, written beside the rule in the engine. The compiler asks for both, or for a statement that learners aren't told. A `Sentence` can be made in no other way, and the notes it names are those of the fact, which the viewer highlights.

The analysis document carries the forms once, and for each sentence the number of its form with the notes, places and names to put in. The viewer only fills them in, and its own code for wording explanations goes. So does the need for Node.js in `harmo explain`.

Words that compare are facts as well. "Later" needs an event that has been compared with the moment and comes after it. "First" needs a place in the list offered. The hearing at the end of the piece has no type that an explanation accepts.

### 6. Each sentence can be checked by a machine

A sentence carries its claims in a form a program can read: this note sounds here, this event comes later, these amounts make this total. A test checks the claims in every explanation of every reading offered in `tune` against the score and the offers, with code that shares nothing with the engine's rules.

The grounds are tested too. A rule could still find two notes and report two others. So a test gives each rule only the notes it reported, and checks that it decides the same.

## Explanations and traces are one mechanism

Yes, they can be. Both answer "by which steps did the engine come to this?", and the account is the answer.

| | Explanation for learners | Trace |
|---|---|---|
| Account | the same | the same |
| Steps told | those that tell the readings apart, and how the key came | all |
| Words | plain, about the music | names rules, sources and interpretations |
| Readings not offered | not told | told up to the step that left them out |

Only the choice of steps and the words differ. Neither telling can add a fact that the other lacks.

## One explanation, from the decision to the sentence

Beethoven, op. 18 no. 5, finale, m. 225. G♯ rises to A in one voice, and on the A the notes F♯, C♯, A and E sound. At m. 226 the engine offers, among others, `vii°` in A major.

1. **The decision.** B minor is the key held. A rule finds that G♯ rises to A. G♯ is the raised sixth of B minor and also the leading tone of A major, so A major comes into play beside B minor.
2. **What is printed now.** The rule answers only "yes". The trace attaches a chord that one interpretation held: "At the second half of beat 2 in m. 225 …, **the C♯ minor triad** uses the minor key's raised sixth as the leading tone of the key on its lowered seventh". C♯, E and G♯ never sound together there. The decision has a good reason, and the sentence gives another.
3. **With the design.** The rule returns the two notes it found and a link to the step that made B minor the key held. The engine makes the new state from that answer, so it can't have the one without the other.
4. **The account.** `vii°` in A leads back, through the interpretations that give it, to the step that brought in A major. That step holds the two notes.
5. **The sentences.** For learners: "In m. 225 G♯ rises to A. G♯ is the raised sixth of B minor, but it is also the leading tone of A major, so the music can now be heard in A major too." In the trace: "m. 225, second half of beat 2: A major comes into play beside B minor, as G♯4 rises to A4 (KPA pp. 55, 300). Some ways to this reading had A major in play before."

No chord is in the rule's answer, so no sentence can name one.

## What it guarantees and what it doesn't

**Guaranteed by how the code is built:**

- Each sentence reports something that a step decided on a way to the reading explained, or left out on a way to one not offered.
- A note said to sound does sound, at the place given.
- The amounts told make up the total that put the readings in order.
- Nothing is told from the hearing at the end of the piece, from another reading, or from a computation made only for the telling.
- When a rule changes, its explanation changes with it. A rule without words doesn't compile.

**Not guaranteed:**

- **That the hearing is right.** The engine lets a chord bring in a key when only some of its notes sound. Told truthfully, the latest event behind 186 of 312 readings names a chord with a silent note, whichever way is told; for 117 it is the root or third. These are faults of the engine, to be mended in its rules. The explanations will show them, and they can be counted.
- **That the words fit the fact.** The compiler can't read English. "Within two beats" was said of a rule that stops just short of two beats. There are far fewer forms than sentences, so each can be judged once, on examples, when it is written.
- **That the most useful thing is told.** Which steps a learner is told is a choice.

## The check against the untrue sentences

| | Sentences | Still possible? |
|---|---|---|
| Told from another interpretation, the end of the piece, a separate computation or nothing; wrong place, name or refusal; amounts that don't add up | 62 | No |
| The engine holds a chord or cadence that the notes barely support | 15 | The false wording, no. The true sentence would still say something odd: "F sounds alone, heard as part of G♯–B–D–F" |
| The fact was right and the words were loose: "fits best", "the chord heard here", "one step from the tonic", "within two beats" | 6 | Yes, if a form is badly written |
| The judge was mistaken | 1 | It was true, and stays |
| **All** | **84** | |

Of 13 further cases found since, 5 would be impossible. In the other 8 the notes would be placed correctly, but the engine's own hearing is doubtful; three of them are cadences that it offers where the notes don't make one.

This is a check on paper: it applies the design's rules to the cause found for each sentence.

## What building the keys showed

`KeysNow::hear` returns what a slice did to the keys as a list of changes, each with its grounds, and the keys after the slice are made from those changes and nothing else (`memory/key/play/one.rs`). The search drops the list. `KeyAccounts` (`engine/key/account.rs`) calls the same function again on the keys stored, and follows each way back to the latest event ([below](#explaining-every-moment-of-a-piece)). `Layers::keys_heard` holds what the search decides for all interpretations at once. `harmo probe-key-accounts` checks all of it on whole pieces:

- **The steps called again give the stored keys** for every interpretation of every piece in `tune`. Where one doesn't, the trace is an error.
- **Each sign of a key is tested on its grounds alone:** the rule hears only the notes it reported and must decide the same. The test found two faults while the step was being built. The rule for a six-four had read its bass without reporting it. And a sign heard at the slice where another key was confirmed was told beside the key held before that; a change now says itself beside which key it was made.
- **It costs the search 1–3% more time,** and about 120 bytes a slice. A trace of one moment takes about as long as before.
- **What is still untrue is the wording.** Two samples judged blind gave 14 untrue sentences in 203, nearly all from two loose forms, such as a chord placed only where it began, though its notes came later. A third gave 10 in 85: four chord names that the engine holds against the notes, and six from three other loose forms. Each form was mended once for all pieces. The last mended ones haven't been judged again.
- **Whether a past went on with its chord or began one isn't stored.** It is taken to go on where the chord is the same.

## What hearing a slice again showed

The search now hears each slice by one function, `Search::hear` (`engine/search/slice.rs`), and stores what it keeps. `HeardAgain::at` (`engine/search/again.rs`) calls the same function on what is stored, and gives everything proposed at the slice with every reason to keep it or leave it out. It compares what the slice leads to with all that the search stored: each interpretation, its chord, its keys, its reasons, the pasts merged into it, and what all interpretations heard at once. Any difference is an error. `harmo probe-slices-again` checks whole pieces:

- **The design holds for chords and refusals.** All 375,615 slices of `tune`, heard again from the last to the first, gave the 77.5 million interpretations stored. They also dropped the same 343 million interpretations for the same reasons, and decided the same of all 97 million new readings proposed, as a record made during the search shows.
- **One more thing had to be stored:** what every interpretation has heard of the keys as it stands after each slice (`Layers::keys_heard`), about 270 bytes a slice with what was stored before.
- **A slice takes about as long to hear again as in the search,** 3 ms on average and at most 0.2 s, so an account of one reading, which needs a few slices, is cheap. Hearing every slice of a piece again costs one more search.
- **A slice decides more than can be kept:** up to 3 million times whether a new reading opens after an interpretation, which takes up to 70 MB. So an explanation takes from a slice only what it needs ([below](#explaining-every-moment-of-a-piece)).

## What the chords' reasons name

Each rule that rules a chord out, keeps a reading from opening, suggests a chord or bears out a reading offered returns what it found: `RuledBy`, `KeptOut`, `OutOfOpening`, `OutOfPlay`, `SuggestedBy`, `Offered`, `LeftOut` and `NotOffered`. `harmo probe-chord-grounds` gives each rule only the notes it reported and checks that it decides the same. It found these reasons incomplete, and they have since been completed:

- **A pedal point** was reported without the note of its line where it began. The triad that made it a chord tone may sound later than that note.
- **A note that would be a pedal point if it were the bass** was reported without the bass below it.
- **A bass heard before the moment** was reported without the lowest note at the moment, which is outside the chord and so gives way to it.
- **A chord still heard over the bass that led it** was reported without the place where that bass lay lowest.
- **A chord suggested by a resolution** was reported without the other pitch that makes the slice more than a single line.

**More of the reasons have been completed since:**

- **A sign of a key** is reported with the notes it was found by. Where no sign points to a key, the reason is what the search for one missed: the note of the chord that is silent, or that the chord is none of the signs. Both are kept by the search for each new reading (`OpensAfter::signs`), and the account reads them there. The search takes about 2–3% longer than when it returned the sign alone and the account made the tests a second time.
- **A key that a chord can't enter** (`KeptOut::NotAdmitted`) is told with the notes of the chord outside its scale.
- **A key that isn't in force** (`LeftOut::KeyNotInPlay`) is told with the tonics of the keys that are, on every way the chord goes on, and the stretch over which they were looked for. The rule compares tonics only, so the mode isn't named.
- **A reading that costs too much** (`NotOffered::TooCostly`) is told with the cheapest reading and all that each of the two costs, item by item, with the notes. What it leaves unexplained over a stretch is told with that stretch, and with the chord that does best there and what that one leaves, so that a reader can count the notes again. A note of the beat that counts as the member it moves to is named with it (`LeftOver`). Where the cheapest reading's key isn't counted against it, the reason is told (`KeyCost::waived`). Its distance from the tonic is told with what makes it: whether its chord holds the leading tone, is applied to another chord or has a note outside the key (`Distance`). The amounts add up to the difference that decided. What counts on the beat comes from the list that puts the readings in order, but the two totals differ: the order prices a note that steps on, the notes round the moment and the key otherwise ([listener-state.md](listener-state.md), "The readings too costly to offer"). So the order's amounts can't stand in the reason.
- **A key left behind** (`NotOffered::LeftBehind`) is told with the cadence after which it was left, and the dominant and tonic that then followed in the cadence's key. They are found again from what was remembered after each slice, only where they are told. The dominant of the cadence is the one that most interpretations hold.

- **A chord named in another key before it ends** has an end of its own (`End::NamedAs`), with the readings that it is then given as. It isn't the same as a chord heard over another bass (`End::GivenAs`).
- **An interpretation dropped by its opening key** (`OutOfOpening`) is told with that key, since its chord may be named in another.
- **The notes that identify a chord offered** are those heard since the last place where it begins on a way to the reading, where they all sound from there on (`End::Offered`). Where they don't, the trace says that in some interpretations the chord begins only after the first of them.

**Some rules compare a note with all others,** such as "the lowest bass the chord has had" or "every note since goes on to one of the chord". Their reasons name the note chosen, not all the notes it was compared with. The comments at each type say which, and the test lets the rule hear them.

**The search keeps no notes for what suggested a chord or for a change of chord in play.** `ChordRules::suggested_by` and `engine::chord::change::stated` ask the same rules again.

## What telling the chords showed

`ChordAccounts` (`crates/harmo/src/account.rs`) follows a chord in a key along every way to it: each slice where it began and why, and how it ended. It is offered, left out by the offering, lost at a slice of the search, given only as another reading, or never begun. The trace puts the account into words (`crates/harmo-cli/src/reasons/`), and `harmo table` uses the same words.

- **The way a reading ended is said of all ways,** so another reading's refusal can't be told. Where more than three reasons ended it at one step, the trace says how many more there are, and where.
- **The trace now costs next to nothing.** A second search and its record took between a seventh and a quarter of the time of `harmo explain --trace`. What remains is nearly all the learner's text.
- **The notes named are those in the score.** At 183 random places, a program that shares no code with harmo checked about 7,500 statements in the traces against the MusicXML. It found one untrue form, which said that a member doesn't sound where the rule asks only about one place. No statement was untrue once that was mended. The check can't tell whether a chord is well named, or whether a reason is the one a musician would want.
- **Some reasons still name less than the rule read.** A key less likely than another is told with that key, but not with the notes that make it so. Where a sign is missing because the chord is none of the signs, the trace lists them all without saying how near the chord comes to each.

## What judging the trace showed

Blind judges read 699 statements at 24 moments and marked 33 as untrue and 53 as unclear. Nearly all came from three causes, which have been corrected where the reasons are made:

- **A fact was missing from the reason.** The words then said less than the rule had decided, and a reader took them for something else.
    - A chord that begins because the notes rule out the one before now names that chord and what rules it out (`Beginning::in_place_of`). It is read from what the slice heard again dropped.
    - A note that "has not sounded" is told with the stretch in which it was looked for: from the first slice where the chord began, and for a chord dropped by the search, up to a half note ahead (`stated::heard_ahead_to`). The same function sets the limit for the rule.
    - A common chord named in the key that follows is told with the chord by which the music turns to that key (`common_chord::turns_by`). It is found along the futures by the memo that found the key.
    - A key settled by the opening tonic is told with the sign that settled another key beside it, and a key left behind with the slice up to which it was looked for.
    - Notes that a minor key's scale holds only as its raised sixth or seventh degree are named wherever the scale or the chord is said to fit.
- **The account followed the wrong one of two things.** A local key may be possible in both modes at once. The account followed both back to their latest event, so a reading in G minor could be told by the sign that brought in G major. It now follows only the mode that the interpretation holds, and says at which chord that mode took over from the other (`KeyStanding::turned`).
- **The words claimed more than the reason held.**
    - The key in force is told as the key, and the reading's mode as another that its chords may be named in.
    - What another interpretation heard is told as such.
    - A step that ends in another voice is told so.
    - Where interpretations hold a key in different ways, each way is told.

**A second sample** of 1,008 statements at 24 other moments, judged after these corrections, had 17 marked as untrue and 144 as unclear. The untrue ones came from reasons that lacked a fact, and have been corrected as told above and in what the chords' reasons name. Nearly all the unclear ones were forms of words, which taught four things:

- **One sentence for each step.** Each fact was right, but a sentence held four or five of them. Most forms are now two or three short sentences.
- **What a rule looks for, not what the engine calls it.** "Before it returns", "in force", "ahead of a sign" and "steps from the tonic" meant nothing to a reader. The trace now says that the chord before has not come back when the bass moves on, that the music may be in a key, which note points to it, and that a chord lacks the leading tone.
- **Only what bears on the reading.** Voices that move to notes outside the chord suggested were told as a reason for it.
- **Why a reading in a key may stand at all.** Where the key is held in none of some interpretations, the trace says why each of them still names the chord in it.

**A third sample** of 1,478 statements had 14 marked as untrue, besides one form that was repeated 20 times in one piece, and 50 as unclear. Three lessons came from it:

- **An event on some ways only must be told so.** The account tells the latest event by which a key came in. Where the key stood already on other ways, the trace now says first that only some interpretations came to it so.
- **The order and the refusal go by different sums.** `least_cost` prices every reading alike to put the list in order: the notes round the moment on average, and the chord's distance from the tonic of the key that suits the music best. `cost` decides what is offered, and takes for each reading the stretch, the music for the key and the key's own tonic that suit it best. So the reading that is cheapest to offer need not stand first. The trace says that the list goes by another count.
- **A rule that goes by the spelling must say so.** G♯–B–D♯ isn't taken as A♭–C♭–E♭, so it is named in no key with flats.

**A fourth sample** of 1,383 statements had 16 marked as untrue, five of them since the engine hears wrongly. What the rest showed:

- **A stretch is told up to the place where the music next changes.** "Beat 3 alone" was read as the whole beat, though the stretch ended at its second half.
- **All that counts against both readings is listed,** and the difference told is that of the rounded points, so that a reader can add them up.
- **What a form can't say clearly in two tries is left out.** So the trace no longer says why a chord that was never heard by itself is ruled out, only that it wasn't, and it leaves out which other notes brought a key in at the same place.

The forms corrected since haven't been judged again.

**Some statements are true of the engine and still odd to a musician.** They are faults of its rules, to be mended there:

- A note is taken to resolve to the nearest note a step away that is struck as it stops, in whichever voice.
- The raised sixth counts as a note of the minor scale, so G–B♭–D is a chord common to F minor and D minor.
- One later chord applied to another key's tonic is enough for a common chord to be offered in that key.
- A minor local key turns major at any chord off its tonic once its major third has sounded alone, even as a passing note.
- Where no interpretation names its chord in a key that it holds possible, a reading in any key they name is let through.
- Two notes are taken for an augmented triad, or for a diminished one, though the fifth that would tell it from the plain triad is silent (`sounding::state`). E♭ and G alone so make C minor's E♭ augmented triad, for which F minor is given up.
- An octave doubling of the bass counts as an upper voice that may move by step.
- A note reached and left by leap is taken for a note of the next chord that comes early, but whether the next chord has that note isn't asked.
- An upbeat after a rest that is struck again on the next beat is no kind of nonchord tone, since an anticipation must be reached from another note.
- The notes of an applied chord are looked for up to a half note ahead, though another chord may have begun by then.

## Explaining every moment of a piece

The viewer has to explain every moment of a piece, in one process. Neighbouring moments and readings follow the same ways through the same slices, so what is found once is kept in a small form and used again. One moment is explained in the same way as a whole piece, and several moments can be explained at once.

- **Keys.** `KeyAccounts` finds, for each place of a key in an interpretation, the latest events by which it came to be held, and the slice where its ways stop. Where the key turned to its other mode since is found for each place once too. The answer for several interpretations is put together from theirs: the events of those that stop latest, and whether the key stood so before on another way. Cadences need care. The cadences that one new group confirms are asked about together, and only the latest of them are told, so each answer keeps them apart from its other events. Equal answers and equal events are kept once. In the last movement of Beethoven's op. 18 no. 5 there are about 8,000 different answers and 4,600 events (`engine/key/account/came.rs`).
- **Chords and refusals.** `SlicesAgain` (`engine/search/taken.rs`) hears each slice again once, when it is first needed. It keeps the new readings proposed and the interpretations dropped, with their reasons. It lets go of the decisions whether each new reading opens after each interpretation. For a chord asked about, the search's own step makes them again. `harmo probe-slices-again` checks that they are the same.
- **What answers are joined by.** They are joined by the slice at which each way stopped, which is where the key came in, was settled or was confirmed. A key possible from the start came before any such event. The interpretations that give a reading may be stored at different slices; that makes no difference, so the event told is the latest in the music. That the key stood so before is said only of ways on which it came in earlier than that event.

`harmo probe-accounts` measures it for every reading offered at every moment of a piece, on one thread:

| Piece | Moments | Readings | Search | Accounts | Memory after the search | Most memory |
|---|---|---|---|---|---|---|
| Mozart K. 284 i | 1,579 | 20,105 | 2 s | 9 s | 0.10 GB | 0.22 GB |
| Beethoven op. 18 no. 5 iv | 1,796 | 19,452 | 5 s | 14 s | 0.17 GB | 0.34 GB |
| Mozart K. 284 iii | 2,794 | 40,305 | 7 s | 21 s | 0.27 GB | 0.48 GB |
| Mozart K. 354 | 3,067 | 24,480 | 4 s | 14 s | 0.16 GB | 0.32 GB |
| Mozart K. 576 ii | 928 | 18,439 | 5 s | 38 s | 0.17 GB | 0.52 GB |

A chord that begins after thousands of interpretations costs the most: in K. 576 ii one moment takes up to 0.8 s, in the others up to 0.2 s. With every reading that `harmo table` shows, offered or refused, the first two pieces have 147,067 and 177,743 readings, and their accounts take 32 s and 48 s. They add 0.13 GB and 0.19 GB to the search, whose own memory is larger there because it records its decisions to list the readings refused.

## What it costs

- **Time in the search:** to be measured at each step. Finding notes instead of answering "yes" is little work, and keeping all key events took 1–2% more time in the trial.
- **Time to explain:** replaying the keys of a whole piece took 0.2–1.7 s, where the search took 0.5–2.5 s. Chords and refusals add about 0.1 s for one moment. `harmo explain` runs the search once and hears again only the slices it needs. Every moment of a long piece takes two to seven times as long as its search, on one thread ([above](#explaining-every-moment-of-a-piece)).
- **Memory:** a few bytes for each slice in the search, and 0.1–0.4 GB while every moment of a long piece is explained.
- **The analysis document:** readings offered are 82–86% of it now (22 MB for 306 bars), half of that the data on the order. The forms should make it no larger; this has to be measured before the wording moves.
- **Code:** every rule that decides something has to return its grounds. That is the bulk of the work, and it touches most of `rules/` and `memory/key/play.rs`.

**It would replace:**

| Code | Lines |
|---|---|
| The viewer's wording of explanations, with its Node.js program | about 2,200, and 1,200 of tests |
| The trace's own wording and choice of events (`explain/trace/steps.rs`) | 2,344 |
| The recording during the search (`listener/trace.rs`, `trace/record.rs`) | 968 |
| The history told, what it remembered, and the changes of hearing (`offers/told.rs`, `output/remembered.rs`, `output/revision.rs`) | 669, and parts of `memory/key.rs` |

The new forms and accounts take some of this back, how much isn't known. The search's other observers (`watch`, `fires` and the censuses) could later read the same steps.

## Building it in steps

Each step is a branch of its own, leaves every reading and its order unchanged, and is judged by the untrue sentences in a fresh blind sample.

1. **Merge `true-reasons` first,** once its readings and order have been compared on all of `tune`. It mends most cases found, and its list of amounts is kept.
2. **Keys.** The rules for keys return their grounds, the search stores the decisions taken for all interpretations, and the trace tells keys from the replay. The machine check of the notes said to sound starts here. This step tests the whole idea where most faults of the trace are. If the replay doesn't match or costs too much, stop here.
3. **Chords and refusals.** Done: the trace tells everything from the account (`harmo::account`). The recording and the second search are gone.
4. **The learner's key and cadences** come from the account, and the history made for the telling goes.
5. **The order's list** is kept with the offer instead of being worked out again.
6. **The wording** moves beside the rules, and the viewer fills in the forms.

Mending the engine's hearing is separate work: first of all the applied chords that bring in a key with neither root nor third sounding.
