# Design: explanations that come from the decisions themselves

The trace is built in this way (steps 2 and 3 below): what it says about keys, chords and readings left out is taken from the account of each reading, and nothing is recorded during the search. The rest is a proposal. It covers the explanation for learners (`harmo explain` and the viewer) and the trace for developers (`harmo explain --trace`).

## Summary

- **What is wrong.** The engine makes a decision, and other code afterwards works out what to say about it. That code collects facts from every interpretation the engine followed, matches them by the name of a key or a chord, and sometimes computes them a second time by another method.
- **What changes.** Each step of the engine returns its decision together with the notes and the earlier decisions it was based on. To explain an offered reading, we follow it back through the steps that led to it and put each step into words. No other code may write a sentence about the music or the engine.
- **The same method is used for both.** The learner's explanation and the trace are two versions of the same account.
- **What is guaranteed.** A sentence can only report something that was decided in a step, for the reading being explained, with the notes used in that step.
- **What isn't guaranteed.** The engine's own reading may be wrong. Where it holds a chord that the notes barely support, the explanation says "is heard as" and names the notes that sound, so the reader can see the fault.

## How explanations were made before

The trace has since been rebuilt (steps 2 and 3). The learner's text is still made as described here.

A judge marked at least one sentence untrue in 19 of 20 explanations of readings offered, and in all 10 of readings not offered. The causes of all 84 sentences marked have since been traced.

The learner's text is written by the viewer's code (`viewer/src/wording/`) from the analysis document, and the trace by `crates/harmo-cli/src/explain/trace/`, from events recorded in a second run of the search. Since 24 December most steps that keep or leave out a reading return a reason with the decision. The traces were still often untrue, for five reasons:

1. **The reason contains the rule's name, but not the notes that it found.** The rule for a minor key's raised sixth finds two notes, E rising to F, but returns only "yes". The trace then adds the chord that the interpretation happened to hold and gives that chord as the cause.
2. **Only keeping and leaving out were covered.** When a key comes into play, is settled or is confirmed, what an interpretation holds changes, but nothing is left out. Those changes were still reported separately, by calls next to the code that makes them.
3. **Facts from all interpretations are mixed together.** The trace looks up "the latest sign of F major" among everything heard in any interpretation, so it may report an event that has nothing to do with the reading explained. At 50 places, 107 of the 248 signs of a key that it reported differ from what was heard in the reading's own interpretations; 29 are in none of them.
4. **A name can mean two things.** `VII7` in D minor names two chords, and a reading can be refused at several points. The refusal reported may belong to another chord or another point.
5. **The learner's text was not changed.** It is based on a history chosen for the explanation, on cadences and confirmations that are worked out only for the explanation, and on the reading held at the end of the piece, which isn't ranked at all. Some sentences are fixed text and not based on any computation. In 9 of 19 explanations, "the listener has held X" names a key that the search didn't hold as established there; no judge noticed.

The branch `true-reasons` corrects most of the cases found, case by case. It also shows that following the reading's own interpretations works. But the events are still reported separately, and a new sentence can go wrong in the same ways.

## The design

### 1. A decision is returned with what it was based on

A test returns its answer with its **grounds**, never only yes or no. Grounds are of two kinds, which are different types in the code:

- **Heard:** a note, with its place. It can only be made by looking the note up in the score.
- **Held:** something the interpretation already held, such as its chord or its key. It is a link to the earlier step in which that was decided.

A step that changes what an interpretation holds returns the new state with the reason for the change. The fields of the state are private to the module that makes these changes, so other code can't change a key without giving a reason.

The wording depends on the kind. Only a note that is *heard* may be said to sound. A chord that is *held* "is heard as", followed by those of its notes that sound.

### 2. The account is worked out again by the same code, not recorded

The search is a chain of steps: the interpretations after one slice of music follow from those before it and the notes. The interpretations are already stored. To explain a moment, the engine calls **the same step** on the stored interpretations and reads the reasons it returns, including those for what it left out. If the step doesn't give exactly the interpretations stored, the program reports an error instead of an explanation.

A trial did this for the keys of five pieces, 282,345 interpretations. Calling the steps again gave the stored keys for all of them, once we also supplied the few decisions that the search makes for all interpretations at once.

So the search keeps no extra reasons, and there is no second record that could differ from the search. For each slice the search has to store some things that it now throws away: which keys were settled or given up for all interpretations at once, and how many of those stored are other answers to an open question.

Keeping the reasons during the search instead would be cheap for keys (1–2% more time). But then we would have no reasons for the readings left out, which are far more, and we wouldn't know by which of several ways a reason came.

### 3. An explanation follows one way to one reading

The **account** of a reading is the chain of steps from the offer back to where its chord began and its key came into play. It is found by following links, never by searching for an event with the same name.

Nearly always, several ways lead to the same reading, since the engine combines interpretations once they hold the same readings. In the trial, 467 of 512 readings had ways that differ in where or how the key came in. So we need a rule for what the account contains:

- **The account gives the notes, not the chord that was held on one of the ways.** At the latest event, the ways of 130 readings differed in the chord, but for 123 of those the event was based on the same notes.
- **It gives the latest event since which the key has been in play,** and the trace says whether the key was in play before it on other ways. It doesn't say on how many. To count them, we would have to follow every way back to the start of the piece, which took minutes and gigabytes in long pieces.
- **"Not yet", "no" and "only" are used only for what is true of all ways.** To say "not yet confirmed", there must be a fact that covers every way to the reading. One way without a cadence isn't enough.

A reading that isn't offered has an account too: its ways end in steps where it was left out. If a name can mean several chords, each is explained separately, with the last step that it reached.

### 4. The order is computed from the same list that the explanation gives

The points against a reading are a list of items, each with its notes and amount. The total can only be computed by adding up that list. `true-reasons` already does this. The list is to be made once, when the readings are put in order, and kept with the offer. At present it is worked out again for the text.

### 5. A sentence is made only from a fact

Every kind of fact has one form of words for learners and one for developers, written next to the rule in the engine. The code doesn't compile without both, or a statement that the fact isn't shown to learners. A `Sentence` can be made in no other way, and the notes it names are those of the fact, which the viewer highlights.

The analysis document contains each form once, and for each sentence the number of its form with the notes, places and names to put in. The viewer only fills them in, and its own code for wording explanations is removed. `harmo explain` then no longer needs Node.js.

Words that compare must also be based on facts. "Later" can be used only for an event that has been compared with the moment and comes after it. "First" can be used only for a place in the list offered. The reading held at the end of the piece has no type that can be used in an explanation.

### 6. Each sentence can be checked by a machine

Each sentence is stored with its claims in a form that a program can read: this note sounds here, this event comes later, these amounts make this total. A test checks the claims in every explanation of every reading offered in `tune` against the score and the offers, with code that is entirely separate from the engine's rules.

The grounds are tested too. A rule could still find two notes and report two others. So in a test, each rule is run on only the notes it reported, and the decision must be the same.

## Explanations and traces come from the same account

Both are meant to show by which steps the engine arrived at a reading, and the account contains these steps.

| | Explanation for learners | Trace |
|---|---|---|
| Account | the same | the same |
| Steps given | those in which the readings differ, and how the key came in | all |
| Words | plain, about the music | with rules, sources and interpretations |
| Readings not offered | not mentioned | explained up to the step where they were left out |

Only the choice of steps and the words differ. Every fact in either of them comes from the account.

## One explanation, from the decision to the sentence

Beethoven, op. 18 no. 5, finale, m. 225. G♯ rises to A in one voice, and on the A the notes F♯, C♯, A and E sound. At m. 226 the engine offers, among others, `vii°` in A major.

1. **The decision.** B minor is the key held. A rule finds that G♯ rises to A. G♯ is the raised sixth of B minor and also the leading tone of A major, so A major comes into play beside B minor.
2. **What is printed now.** The rule returns only "yes". The trace adds a chord that one interpretation held: "At the second half of beat 2 in m. 225 …, **the C♯ minor triad** uses the minor key's raised sixth as the leading tone of the key on its lowered seventh". C♯, E and G♯ never sound together there. The decision has a good reason, but the sentence gives a different one.
3. **With the design.** The rule returns the two notes it found and a link to the step in which B minor became the key held. The engine makes the new state from that answer, so there is never a new state without its reason.
4. **The account.** `vii°` in A is followed back, through the interpretations that contain it, to the step in which A major came in. The two notes are stored with that step.
5. **The sentences.** For learners: "In m. 225 G♯ rises to A. G♯ is the raised sixth of B minor, but it is also the leading tone of A major, so the music can now be heard in A major too." In the trace: "m. 225, second half of beat 2: A major comes into play beside B minor, as G♯4 rises to A4 (KPA pp. 55, 300). Some ways to this reading had A major in play before."

The rule's answer contains no chord, so no sentence can name one.

## What is guaranteed and what isn't

**Guaranteed by how the code is built:**

- Each sentence reports something that was decided in a step on a way to the reading explained, or left out in a step on a way to one not offered.
- A note said to sound does sound, at the place given.
- The amounts given add up to the total by which the readings are ordered.
- Nothing is taken from the reading held at the end of the piece, from another reading, or from a computation made only for the explanation.
- When a rule changes, its explanation changes with it. A rule without words doesn't compile.

**Not guaranteed:**

- **That the reading is right.** In the engine, a chord can bring in a key when only some of its notes sound. For 186 of 312 readings, a true account of the latest event names a chord with a silent note, whichever way is followed; for 117 it is the root or third. These are faults of the engine, to be corrected in its rules. They will be visible in the explanations, and they can be counted.
- **That the words fit the fact.** The compiler can't check the English. For example, "within two beats" was used for a rule whose limit is just under two beats. There are far fewer forms than sentences, so each can be judged once, on examples, when it is written.
- **That the most useful thing is said.** We have to choose which steps to show a learner.

## The check against the untrue sentences

| | Sentences | Still possible? |
|---|---|---|
| Based on another interpretation, the end of the piece, a separate computation or nothing; wrong place, name or refusal; amounts that don't add up | 62 | No |
| The engine holds a chord or cadence that the notes barely support | 15 | The false wording, no. The true sentence would still be odd: "F sounds alone, heard as part of G♯–B–D–F" |
| The fact was right and the words were loose: "fits best", "the chord heard here", "one step from the tonic", "within two beats" | 6 | Yes, if a form is badly written |
| The judge was mistaken | 1 | The sentence was true, and stays |
| **All** | **84** | |

Of 13 further cases found since, 5 would be impossible. In the other 8 the notes would be placed correctly, but the engine's own reading is doubtful; three of them are cadences that it offers where the notes don't make one.

We did this check without building anything, by applying the design's rules to the cause found for each sentence.

## What we learned from building the keys

`KeysNow::hear` returns the changes in the keys at a slice as a list, each with its grounds, and the keys after the slice are made from those changes and nothing else (`memory/key/play/one.rs`). The search doesn't keep the list. `KeyAccounts` (`engine/key/account.rs`) calls the same function again on the keys stored, and follows each way back to the latest event ([below](#explaining-every-moment-of-a-piece)). `Layers::keys_heard` contains the decisions that the search makes for all interpretations at once. `harmo probe-key-accounts` checks all of it on whole pieces:

- **The steps called again give the stored keys** for every interpretation of every piece in `tune`. Where one doesn't, the trace reports an error.
- **Each sign of a key is tested on its grounds alone:** the rule is run on only the notes it reported, and the decision must be the same. With this test we found two faults while building the step. The rule for a six-four had used its bass without reporting it. And where a sign was heard at the same slice at which another key was confirmed, the trace said that the key held before that was held beside it. Each change is now stored with the key held beside it when it was made.
- **The search takes 1–3% more time,** and about 120 bytes a slice. A trace of one moment takes about as long as before.
- **Some of the wording is still untrue.** In two samples judged blind, 14 of 203 sentences were untrue, nearly all from two inexact forms, such as one that gave only the place where a chord began, though its notes came later. In a third sample, 10 of 85 were untrue: four were chord names that the engine holds although the notes don't fit them, and six came from three other inexact forms. Correcting a form corrects it for all pieces. The forms corrected last haven't been judged again.
- **It isn't stored whether a past went on with its chord or began one.** We assume that it went on where the chord is the same.

## What we learned from hearing a slice again

The search now handles each slice in one function, `Search::hear` (`engine/search/slice.rs`), and stores what it keeps. `HeardAgain::at` (`engine/search/again.rs`) calls the same function on what is stored, and gives everything proposed at the slice with every reason to keep it or leave it out. It compares the result with all that the search stored: each interpretation, its chord, its keys, its reasons, the pasts merged into it, and what was heard for all interpretations at once. Any difference is an error. `harmo probe-slices-again` checks whole pieces:

- **The design also works for chords and refusals.** We ran the step again for all 375,615 slices of `tune`, from the last to the first, and got the 77.5 million interpretations stored. We compared the rest with a record made during the search: the same 343 million interpretations were dropped for the same reasons, and the decisions on all 97 million new readings proposed were the same.
- **One more thing had to be stored:** what has been heard of the keys in all interpretations after each slice (`Layers::keys_heard`), about 270 bytes a slice with what was stored before.
- **A slice takes about as long to hear again as in the search,** 3 ms on average and at most 0.2 s, so an account of one reading, which needs a few slices, is cheap. Hearing every slice of a piece again costs one more search.
- **There are too many decisions at a slice to keep them all:** up to 3 million on whether a new reading opens after an interpretation, which take up to 70 MB. So for an explanation we keep only what is needed from a slice ([below](#explaining-every-moment-of-a-piece)).

## What the reasons for chords contain

Each rule by which a chord is ruled out or suggested, a reading is kept from opening, or a reading offered is found to fit the notes returns what it found: `RuledBy`, `KeptOut`, `OutOfOpening`, `OutOfPlay`, `SuggestedBy`, `Offered`, `LeftOut` and `NotOffered`. `harmo probe-chord-grounds` runs each rule on only the notes it reported and checks that the decision is the same. With it we found that these reasons were incomplete, and we have since completed them:

- **A pedal point** was reported without the note of its line where it began. The triad that made it a chord tone may sound later than that note.
- **A note that would be a pedal point if it were the bass** was reported without the bass below it.
- **A bass heard before the moment** was reported without the lowest note at the moment, which is outside the chord, so that the remembered bass counts instead of it.
- **A chord still heard over the bass that led it** was reported without the place where that bass was the lowest note.
- **A chord suggested by a resolution** was reported without the other pitch that makes the slice more than a single line.

**More of the reasons have been completed since:**

- **A sign of a key** is reported with the notes in which it was found. Where there is no sign of a key, the reason says what was missing: the note of the chord that is silent, or that the chord is none of the signs. Both are kept by the search for each new reading (`OpensAfter::signs`), and the account takes them from there. The search takes about 2–3% longer than when it returned only the sign and the tests were made a second time for the account.
- **A key that a chord can't enter** (`KeptOut::NotAdmitted`) is reported with the notes of the chord outside its scale.
- **A key that isn't in force** (`LeftOut::KeyNotInPlay`) is reported with the tonics of the keys that are, on every way the chord goes on, and the stretch over which they were looked for. The rule compares tonics only, so the mode isn't named.
- **A reading that costs too much** (`NotOffered::TooCostly`) is reported with the cheapest reading and everything that adds to the cost of each of the two, item by item, with the notes. For the notes it leaves unexplained over a stretch, the reason gives that stretch, the chord that does best there and the notes which that chord leaves unexplained, so that a reader can count the notes again. A note of the beat that counts as the member it moves to is named with it (`LeftOver`). Where the cheapest reading's key isn't counted against it, the reason for that is given (`KeyCost::waived`). The distance from the tonic is given with what it is based on: whether the chord contains the leading tone, is applied to another chord or has a note outside the key (`Distance`). The amounts add up to the difference on which the decision was based. The items on the beat come from the list by which the readings are ordered, but the two totals differ: for the order, a note that moves on by step, the notes around the moment and the key are counted in another way ([listener-state.md](listener-state.md), "The readings too costly to offer"). So the amounts used for the order can't be given in this reason.
- **A key left behind** (`NotOffered::LeftBehind`) is reported with the cadence after which it was left, and the dominant and tonic that then followed in the cadence's key. They are found again from what was remembered after each slice, only where they are reported. The dominant of the cadence is the one that most interpretations hold.

- **A chord named in another key before it ends** has a separate kind of end (`End::NamedAs`), with the readings that it is then given as. It isn't the same as a chord heard over another bass (`End::GivenAs`).
- **An interpretation dropped because of its opening key** (`OutOfOpening`) is reported with that key, since its chord may be named in another.
- **The notes that identify a chord offered** are those heard since the last place where it begins on a way to the reading, where they all sound from there on (`End::Offered`). Where they don't, the trace says that in some interpretations the chord begins only after the first of them.

**In some rules a note is compared with all others,** such as "the lowest bass the chord has had" or "every note since goes on to one of the chord". The reason then names the note chosen, not all the notes it was compared with. The comments at each type say which notes these are, and in the test the rule is given them as well.

**The search keeps no notes for what suggested a chord or for a change of chord in play.** `ChordRules::suggested_by` and `engine::chord::change::stated` run the same rules again to find them.

## What we learned from explaining the chords

`ChordAccounts` (`crates/harmo/src/account.rs`) follows a chord in a key along every way to it: each slice where it began and why, and how it ended. It is offered, left out when the readings to offer were chosen, dropped at a slice of the search, given only as another reading, or never begun. The trace puts the account into words (`crates/harmo-cli/src/reasons/`), and `harmo table` uses the same words.

- **How a reading ended is reported for all ways to it,** so the trace can't give another reading's refusal. Where there are more than three reasons at one step, the trace says how many more there are, and where.
- **The trace now takes almost no time.** Before, a second search and its record took between a seventh and a quarter of the time of `harmo explain --trace`. Nearly all the remaining time is for the learner's text.
- **The notes named are those in the score.** At 183 random places, a program that shares no code with harmo checked about 7,500 statements in the traces against the MusicXML. It found one untrue form, which said that a member doesn't sound, although the rule had checked only one place. Once that was corrected, no statement was untrue. This check doesn't show whether a chord is well named, or whether a reason is the one a musician would want.
- **Some reasons still leave out part of what the rule used.** A key less likely than another is reported with that other key, but not with the notes that make it less likely. Where a sign is missing because the chord is none of the signs, the trace lists them all without saying how close the chord comes to each.

## What we learned from having the trace judged

Blind judges read 699 statements at 24 moments and marked 33 as untrue and 53 as unclear. Nearly all came from three causes, which have been corrected where the reasons are made:

- **A fact was missing from the reason.** The sentence then said less than the rule had decided, and a reader misunderstood it.
    - Where a chord begins because the notes rule out the one before, the trace now names that chord and what rules it out (`Beginning::in_place_of`). This is taken from the interpretations dropped when the slice is heard again.
    - A note that "has not sounded" is reported with the stretch in which it was looked for: from the first slice where the chord began, and for a chord dropped by the search, up to a half note ahead (`stated::heard_ahead_to`). The same function sets the limit for the rule.
    - A common chord named in the key that follows is reported with the chord by which the music turns to that key (`common_chord::turns_by`). It is found in the later continuations of the interpretation, with the memo that was used to find the key.
    - A key settled by the opening tonic is reported with the sign that settled another key beside it, and a key left behind with the slice up to which it was looked for.
    - Notes that a minor key's scale contains only as its raised sixth or seventh degree are named wherever the scale or the chord is said to fit.
- **The account followed the wrong one of two things.** A local key may be possible in both modes at once. The account followed both back to their latest event, so a reading in G minor could be explained by the sign that brought in G major. It now follows only the mode that the interpretation holds, and says at which chord that mode replaced the other (`KeyStanding::turned`).
- **The sentence claimed more than the reason contained.** These things are now said:
    - which key is in force, and that the reading's mode is another in which its chords may be named;
    - that something was heard in another interpretation;
    - that a step ends in another voice;
    - each way in which interpretations hold a key, where there are several.

**A second sample** of 1,008 statements at 24 other moments, judged after these corrections, had 17 marked as untrue and 144 as unclear. The untrue ones came from reasons that lacked a fact, and have been corrected as described above and in the section on the reasons for chords. In nearly all the unclear ones the problem was the wording. We learned four things from them:

- **One sentence for each step.** Each fact was right, but a sentence held four or five of them. Most forms are now two or three short sentences.
- **Say what a rule looks for, and don't use the engine's names for it.** "Before it returns", "in force", "ahead of a sign" and "steps from the tonic" meant nothing to a reader. The trace now says that the chord before has not come back when the bass moves on, that the music may be in a key, which note points to it, and that a chord lacks the leading tone.
- **Give only what matters for the reading.** Voices that move to notes outside the chord suggested were given as a reason for it.
- **Say why a reading in a key is possible at all.** Where some interpretations don't hold the key, the trace says why each of them still names the chord in it.

**A third sample** of 1,478 statements had 14 marked as untrue, besides one form that was repeated 20 times in one piece, and 50 as unclear. We learned three things from it:

- **If an event happened only on some ways, the trace must say so.** The account gives the latest event by which a key came in. Where the key was already in play on other ways, the trace now says first that only some interpretations reached it by this event.
- **The order and the refusal are based on different sums.** `least_cost` is used to order the list. It is computed in the same way for every reading: from the notes around the moment on average, and the chord's distance from the tonic of the key that fits the music best. `cost` is used to choose what is offered. For each reading it is computed from the stretch, the music for the key and the key's own tonic that suit that reading best. So the reading with the lowest `cost` need not be first in the list. The trace says that the list is ordered by another count.
- **Where a rule depends on the spelling, the trace must say so.** G♯–B–D♯ isn't taken as A♭–C♭–E♭, so it is named in no key with flats.

**A fourth sample** of 1,383 statements had 16 marked as untrue, five of them because the engine's reading was wrong. After the others, we made these changes:

- **A stretch is given up to the place where the music next changes.** "Beat 3 alone" was read as the whole beat, though the stretch ended at its second half.
- **Everything that counts against both readings is listed,** and the difference given is that of the rounded points, so that a reader can add them up.
- **If we couldn't word something clearly in two tries, we left it out.** So the trace no longer says why a chord that was never heard by itself is ruled out, only that it wasn't, and it leaves out which other notes brought a key in at the same place.

The forms corrected since haven't been judged again.

**Some statements describe the engine correctly but seem odd to a musician.** The faults are in its rules and have to be corrected there:

- A note is taken to resolve to the nearest note a step away that is struck as it stops, in whichever voice.
- The raised sixth counts as a note of the minor scale, so G–B♭–D is a chord common to F minor and D minor.
- One later chord applied to another key's tonic is enough for a common chord to be offered in that key.
- A minor local key turns major at any chord off its tonic once its major third has sounded alone, even as a passing note.
- Where no interpretation names its chord in a key that it holds possible, a reading in any key they name is let through.
- Two notes are taken for an augmented triad, or for a diminished one, though the fifth by which it differs from the plain triad is silent (`sounding::state`). So E♭ and G alone count as C minor's E♭ augmented triad, and F minor is given up because of it.
- An octave doubling of the bass counts as an upper voice that may move by step.
- A note reached and left by leap is taken for a note of the next chord that comes early, but there is no check that the next chord contains that note.
- An upbeat after a rest that is struck again on the next beat is no kind of nonchord tone, since an anticipation must be reached from another note.
- The notes of an applied chord are looked for up to a half note ahead, though another chord may have begun by then.

## Explaining every moment of a piece

The viewer has to explain every moment of a piece, in one process. Neighbouring moments and readings have the same ways through the same slices, so what is found once is kept in a small form and used again. One moment is explained in the same way as a whole piece, and several moments can be explained at once.

- **Keys.** `KeyAccounts` finds, for each place of a key in an interpretation, the latest events by which it came to be held, and the slice where its ways stop. If the key has changed to its other mode since, the place of that change is also found once for each. The answer for several interpretations is combined from the answers for each: the events of those that stop latest, and whether the key was already held in this way before on another way. Cadences are handled separately. The cadences confirmed by one new group are looked up together, and only the latest of them are reported, so in each answer they are kept apart from the other events. Equal answers and equal events are kept once. In the last movement of Beethoven's op. 18 no. 5 there are about 8,000 different answers and 4,600 events (`engine/key/account/came.rs`).
- **Chords and refusals.** `SlicesAgain` (`engine/search/taken.rs`) hears each slice again once, when it is first needed. It keeps the new readings proposed and the interpretations dropped, with their reasons. It doesn't keep the decisions on whether each new reading opens after each interpretation. When a chord is asked about, the search's own step is called again to make them. `harmo probe-slices-again` checks that they are the same.
- **How answers are combined.** They are combined by the slice at which each way stopped, which is where the key came in, was settled or was confirmed. A key possible from the start came before any such event. The interpretations that contain a reading may be stored at different slices. That makes no difference, so the event reported is the latest in the music. The trace says that the key was already held before only for ways on which it came in earlier than that event.

`harmo probe-accounts` measures it for every reading offered at every moment of a piece, on one thread:

| Piece | Moments | Readings | Search | Accounts | Memory after the search | Most memory |
|---|---|---|---|---|---|---|
| Mozart K. 284 i | 1,579 | 20,105 | 2 s | 9 s | 0.10 GB | 0.22 GB |
| Beethoven op. 18 no. 5 iv | 1,796 | 19,452 | 5 s | 14 s | 0.17 GB | 0.34 GB |
| Mozart K. 284 iii | 2,794 | 40,305 | 7 s | 21 s | 0.27 GB | 0.48 GB |
| Mozart K. 354 | 3,067 | 24,480 | 4 s | 14 s | 0.16 GB | 0.32 GB |
| Mozart K. 576 ii | 928 | 18,439 | 5 s | 38 s | 0.17 GB | 0.52 GB |

A chord that begins after thousands of interpretations takes the most time: in K. 576 ii one moment takes up to 0.8 s, in the others up to 0.2 s. With every reading that `harmo table` shows, offered or refused, the first two pieces have 147,067 and 177,743 readings, and their accounts take 32 s and 48 s. They add 0.13 GB and 0.19 GB to the search, whose own memory is larger there because it records its decisions to list the readings refused.

## What it costs

- **Time in the search:** to be measured at each step. It takes little extra work to return the notes instead of "yes", and keeping all key events took 1–2% more time in the trial.
- **Time to explain:** working out the keys of a whole piece again took 0.2–1.7 s, where the search took 0.5–2.5 s. Chords and refusals add about 0.1 s for one moment. `harmo explain` runs the search once and hears again only the slices it needs. Every moment of a long piece takes two to seven times as long as its search, on one thread ([above](#explaining-every-moment-of-a-piece)).
- **Memory:** a few bytes for each slice in the search, and 0.1–0.4 GB while every moment of a long piece is explained.
- **The analysis document:** readings offered are 82–86% of it now (22 MB for 306 bars), half of that the data on the order. The forms should not make it larger; this has to be measured before the wording is moved.
- **Code:** every rule in which something is decided has to return its grounds. That is most of the work, and most of `rules/` and `memory/key/play.rs` has to be changed for it.

**This code would be replaced:**

| Code | Lines |
|---|---|
| The viewer's wording of explanations, with its Node.js program | about 2,200, and 1,200 of tests |
| The trace's own wording and choice of events (`explain/trace/steps.rs`) | 2,344 |
| The recording during the search (`listener/trace.rs`, `trace/record.rs`) | 968 |
| The history used for the explanation, what it remembered, and the changes of reading (`offers/told.rs`, `output/remembered.rs`, `output/revision.rs`) | 669, and parts of `memory/key.rs` |

The new forms and accounts also need some code; we don't know how much. The search's other observers (`watch`, `fires` and the censuses) could later read the same steps.

## Building it in steps

Each step is made on a separate branch and leaves every reading and its order unchanged. It is judged by the number of untrue sentences in a new blind sample.

1. **Merge `true-reasons` first,** once its readings and order have been compared on all of `tune`. It corrects most cases found, and its list of amounts is kept.
2. **Keys.** The rules for keys return their grounds, the search stores the decisions made for all interpretations, and the trace explains keys by calling the steps again. The machine check of the notes said to sound begins here. With this step we test the whole idea where most faults of the trace are. If the results don't match or it takes too much time, stop here.
3. **Chords and refusals.** Done: everything in the trace comes from the account (`harmo::account`). The recording and the second search are gone.
4. **The learner's key and cadences** come from the account, and the history made for the explanation is removed.
5. **The order's list** is kept with the offer instead of being worked out again.
6. **The wording** is moved next to the rules, and the viewer fills in the forms.

Correcting the engine's readings is separate work. The first thing to correct is the applied chords that bring in a key although neither their root nor their third sounds.
