# Commands

```sh
uv run tools/prepare_corpus.py            # once: fetch corpora into data/ (about 5 minutes on a fresh checkout)
cargo build --release

./target/release/harmo analyze score.mxl          # readings, with "?" marking the spans for which other readings are offered
./target/release/harmo analyze score.mxl --json   # full document: readings offered, findings, what the listener held after each slice
./target/release/harmo view score.mxl --out page.html   # a page that shows the score with its analysis
./target/release/harmo view data/sources/.../score.mxl --out page.html --expert   # the same, with the piece's expert analyses and where harmo differs
./target/release/harmo explain score.mxl 15.2     # explanation of the first reading offered at m. 15, beat 2
./target/release/harmo table score.mxl 15.2       # every reading considered at m. 15, beat 2, and the step that stopped each
./target/release/harmo inspect k282-3             # a piece's labels beside the readings offered
./target/release/harmo labelfit                   # check every analysis's labels against the notes
./target/release/harmo notes score.mxl 12 14      # the notes of each slice in mm. 12-14, lowest first
./target/release/harmo bench --set tune --set agreement-tune --compare runs/before.json --label my-change
./target/release/harmo judged runs/after.json      # readings that blind judges found wrong and the run still offers
./target/release/harmo doubtful runs/after.json    # why a run offers its doubtful readings, and what is wrong with them
./target/release/harmo compare-runs runs/before.json   # where the readings offered changed, for better or worse
./target/release/harmo differences --set tune --set agreement-tune   # where the readings offered differ from the experts
./target/release/harmo rules                      # every rule, kind of memory, reader rule and offer rule
./target/release/harmo invariance                 # how much changes in another key, cut off halfway, or in notes half as long
./target/release/harmo results                    # regenerate RESULTS.md
```

`--help` or `-h` on any command prints the usage text, which lists each command with its options.

Terms used below. A **slice** is a stretch of the score in which the set of sounding notes does not change. The **listener** is the model that holds interpretations of the music heard so far; see [search.md](search.md) and [engine.md](engine.md). The **readings offered** at a moment are the readings that the listener's states give for it, ranked with the likeliest first ([design](design/listener-state.md#the-order-of-the-readings-offered)). The **main line** has one reading for each moment: the one ranked first among those offered two bars later (`settled_lag`). It isn't the one correct analysis, only the likeliest reading at each place by the comparisons, and its readings at two places may come from different interpretations of the piece ([search.md](search.md)). The **checks** are what we use to decide whether to keep a change ([measures.md](measures.md#keeping-a-change)).

## Options and settings

Commands that search a score or the corpus (`analyze`, `view`, `explain`, `inspect`, `bench`, `differences`, `results`, `sweep`, `practical-sample` and the probes) take the same options for what the search does, what it offers and how the readings offered are scored.

**Rule switches and parameters.** `--params FILE` reads a JSON object whose keys are of three kinds:
- a rule's id, such as `"chord.propose_resolution": 0`: 0 switches the rule off, any other value switches it on;
- `<rule id>.<parameter name>` or `<memory kind id>.<parameter name>`, such as `{"chord.propose_resolution.holds": 1}` or `{"memory.bass.span": 2}`: sets a parameter;
- a setting's name, as listed below, such as `{"safety_stop": 0}`.

Any other key is an error.

`harmo rules` lists every rule with its hooks, summary, citations and parameters (each with default, unit and provenance), the kinds of memory, the rules of the readers that run after the search, the offer rules, the tests by which readings are left out because they cost too much or are in a key left behind, and the sources. Every rule is on by default.

**Settings.** Each setting can be given in `--params` by name or as an option with dashes for underscores: `--offer-lag 4`, `--safety-stop 0`. A run records every setting by name, so that `bench` and `compare-runs` can show where two runs differ. A switch is off at 0 and on at any other value.

| Setting | Default | Meaning |
| --- | --- | --- |
| `texture_analysis` | 0 | Finds the voices that a passage implies before the search ([the listener-state design](design/listener-state.md), "Texture"). No condition uses the result; `explain --code` and `notes --texture` list the notes found. |
| `safety_stop` | 20000 | The most states held after a slice. It only limits the running time: where more remain, the search stops with a report. 0 sets no limit. |
| `offer_lag` | 2 | Quarter notes after a moment at which the states are held from which the readings offered at the time are read. `analyze` and `view` show these readings. They can be given only [once the music that the rules used has been heard](engine.md#when-the-readings-can-be-given), which is later. |
| `settled_lag` | 8 | Quarter notes after a moment at which the states are held from which the readings offered once settled are read. `analyze`, `view` and `explain` show these readings, and the bench's [second check](measures.md#judging-points) judges them. The bench's main figures, judged at the end of the piece, don't depend on it. |
| `timing_tolerance` | 0.5 | How far a label may be shifted, in quarter notes, under the timing equivalence. |
| `detail_limit` | 1 | The longest brief chord, in quarter notes, that counts under the level-of-detail equivalence. |
| `pivot_limit` | 8 | The farthest apart, in quarter notes, that two readings may place one change of key for the chords between them to count under the pivot equivalence. |

**Equivalences.** `--without-equivalence NAME`, repeatable, leaves one equivalence out of the scoring. A run records it as the setting `without_equivalence_NAME`. The names are `exact`, `seventh`, `inversion`, `applied`, `tonicization`, `pivot`, `rootless`, `pedal`, `pedal-chord`, `held-bass`, `bass`, `arpeggio`, `detail`, `six-four`, `dominant` and `timing`. The equivalences are defined in [measures.md](measures.md#practical-verdicts).

**When the readings offered are judged.** `differences`, `compare-runs`, `inspect` and the probes judge them at the end of the piece, as the bench's main figures do. `--two-bars` judges them at `settled_lag` instead, as the [second check](measures.md#judging-points) does. `bench` always gives both.

**Other common options.** `--cadences` also scores cadences, phrase endings and key changes. `--offer-delays` measures how soon each expert reading is first offered (`bench` always does).

**Which pieces.**
- `--set NAME`, repeatable, names the sets to load. A set is a corpus or split named in `data/manifest.json`, or one of the aliases `test` (AugmentedNet's test split), `dev` (its validation split) and `tune` (every piece outside the test split), each with its subsets by corpus, or a fixed subset listed in `crates/harmo-bench/src/sets/`, such as `tune-order100` ([measures.md](measures.md#which-pieces-are-measured)). The default is `test` for `bench` and `tune` for `differences`, `practical-sample` and the probes. `labelfit` has no default.
- `--pieces FILE` keeps only the pieces whose ids the file lists, one to a line.
- `--limit N` keeps the first N pieces. (`compare-runs` uses it for the number of places listed.)
- `--data DIR` names another data directory than `data/`.

## analyze

Prints the main line of a score with the other readings offered beside it, or with `--json` the full analysis document.

```sh
harmo analyze SCORE [--json]
```

`SCORE` is a MusicXML or compressed MusicXML file. It takes the options and settings above.

**Span lines.** Each line gives the measure, the start in quarter notes, the key and Roman numeral of the main line, a `?` where more than one reading is offered for the span's first slice, and up to three other readings offered for the span at the time, from the states `offer_lag` quarter notes after it begins, as `KEY: FIGURE`. After `once settled:` come the readings offered at `settled_lag`, or `none` where only the span's own reading is left. `(at the beat)` marks a reading that is the chord as sounding at the beat; `(named by the notes)` marks a chord or key that fits the notes but has another name in the interpretation that holds it. From Mozart's K. 279/i:

```
m1        0.00  C    I         ? G: IV, e: VI, a: III; once settled: C: I7
            two keys offered, common chord: I in C, or IV in G (since m1)
m1        3.75  C    I6        ? C: V2, C: iii, C: ii6
m2        4.00  C    ii6       ? C: ii65, C: IV, C: viio64
```

Where the readings offered for a span hold more than one key, an indented line says how the two are related and where they begin to differ.

**Events offered.** After the spans come the lists `cadences offered`, `phrase endings offered`, `key changes offered` and `tonicizations offered`, as `bench --cadences` counts them. Each reading offered at a moment is an interpretation of the piece so far and may contain such an event there. There is one line for each event at each moment: measure and time, a `?` where some reading offered there lacks the event, the event, and after `heard by` each reading that contains it, with its place in the offer list, Roman numeral and key. A key change gives the two keys, the pivot chord in each key where there is one (`C: I = F: V`) and where the new key begins. A tonicization gives the key turned toward, its degree in the key around, and where its last chord begins.

### The `--json` document

| Key | Contents |
| --- | --- |
| `offer_settings`, `sources` | The delays `lag` and `settled_lag`; the sources cited. |
| `rules` | The rule catalog (topics `Chord`, `Key`, `Function`, `Cadence`, `Modulation`, `Tonicization`, `Chord beneath another`, `Key beneath another`, `Memory`, `Order`, `Preference`), each rule with summary, citations, `location`, `hooks` and `principles` where it has them. |
| `segments` | The spans of the main line (below). |
| `cadences`, `phrases`, `key_changes`, `tonicizations` | Events (below). |
| `beneath` | The chords that decorate another, which goes on beneath them ([the design](design/chord-beneath.md)), among the readings ranked first two bars on. Each has `slices` (its first, and one past its last), `start`, `end`, `measure`, `reading`, `main` (the chord beneath) and `main_start`, `how` (`passing`, `neighbor`, `incomplete_neighbor`, `over_held_bass`, `cadential_six_four`, or `between_statements`, where the chord has a function of its own from one chord to the next and decorates over a longer span), `resolves` (whether it is a dominant that can just as well be heard as resolving to that chord), the relation in a sentence, `says`, `given_slice` and `given_at`, by which it can be said, and `trace`, the rules that decided it and what they `found`. |
| `keys_beneath` | The stretches in a key that is heard within a home key, which goes on beneath it ([the design](design/key-beneath.md)), among the readings ranked first two bars on. Each has `slices`, `start`, `end`, `measure`, `key` (the one visited), `home`, `degree` (of the visited key in the home key, such as `iii`), `shown_by` (`return`, where the home key comes back, `settling`, where the music opened away from it, or `main_key`, where the key on whose tonic the music opened closes), `chords`, the relation in a sentence, `says`, `beam_slice`, `given_slice` and `given_at`, by which it can be said, and `trace`. A stretch is listed twice where the home key around it isn't the main key. Each chord has `slices`, `reading`, and `from_home`, its numeral in the home key, such as `V7/iii`. |
| `slices` | Each slice's `start`, `end` (quarter notes) and `measure`, and `given_slice`, the last slice that must have been heard before what is read from the states held after this slice can be given: the entries of `moments`, the runs of slices in the `held` lists, and the places named `heard` among the events. A slice index anywhere in the document is a position in this list. |
| `moments` | The main line as it stood after each slice (below). |
| `held_starts` | The readings offered at each place where a segment held at some moment begins and no span of the main line does. |
| `committed_keys` | The key the listener is committed to, as stretches with `slice`, `time`, `measure`, `key`, `leading_key`, `beam_slice`, the slice whose states it is read from, and `given_slice`, the slice that must have been heard before the listener knows of it. It changes only when no state held holds the committed key. |

**`segments`.** Each has `start`, `end`, `measure`, `reading`, `status` (`Interpretive` or `Determined`) and:
- `offered`, and `settled` (the same at `settled_lag`): `beam_slice`, the slice whose states offer the readings; `given_slice`, the last slice that must have been heard before they can be given, and `given_at`, when it ends in quarter notes; `joint`, the whole readings in offer order, each with its `reading`, its `rank` from 1 (readings that come out equal in every comparison share a rank, and their order within it has no meaning), `preferred` where it is [preferred](design/preferred-readings.md) (the `rule` that decided it, and the reason in a few words, `short`, and in a sentence, `says`; a reading without it is possible, which doesn't mean wrong), `order` (what each comparison found in it), the `findings` of the rules that report findings (`rule`, `kind`, `slice`, notes and values) and `remembered` (the key held as the chord arrived, the main keys held since the opening by any interpretation (`opening_keys`), its confirmation, the dominant awaited and the last cadence, all from the reading's likeliest history); and `keys` and `chords`, those offered by layer, each once.
- `key_status`: `open`, `leading_key`, `leading_reading` and `rival` (the first reading offered in another key, with its `rivalry` and where the interpretations begin to differ).

**Events.** Each of the four event keys has `top` (events of the main line, with `trace`, the rules that decided each and what they `found`), `held` (every event that the main line has as it stood after some slice, with its `moments`, runs of slices as first and last index) and `offered` (events that the readings offered at a slice contain, with `heard_by` (each reading offered that contains it, with its `rank` and, where another reading shares that rank, `shares_rank`), `heard`, `status` and `in_top`, which uses later music). Cadences and phrases also have `only_held_at_moment` and `only_in_top`, the events that were revised after later music.

| Key | Main fields of a `top` entry |
| --- | --- |
| `cadences` | `kind` (`PAC`, `IAC`, `HC`, `DC`), `key`, arrival `slice`, `time`, `measure`; `chords` used; `alternatives`; `status`. `is_clear` marks an authentic cadence that fits the notes and arrives on a beat; in the explanations, only these are said to confirm a key. |
| `phrases` | `slice`, `time`, `measure`, and the `cadence` arriving there or `null`. |
| `key_changes` | `from`, `to`, `time`, `measure`, `passage` (`pivot`, `change_of_mode`, `no_common_chord`) and `pivot` (with `label` such as `"C: IV = G: I"`, or `null`). |
| `tonicizations` | `home`, `key`, `degree`, `start`, `last`, `end`, `notation` (`applied_chords` or `brief_key_area`). |

A pivot chord has every note in both keys' scales. A tonicization is a run of applied chords, or a stretch written in another key that is entered from one key, left at once for the same key and not confirmed by a cadence. The conditions are `Credit::Pivot` and `Credit::Tonicization` in `crates/harmo-bench/src/equivalence.rs`. They are applied after the search and have no effect on it.

**`moments`.** One entry for each slice: the main line as it stood after it, listing only the segments from the first one that differs from the entry before. The line then takes, for each slice before, the reading ranked first two bars after it; where two bars have not been heard, the one ranked first two quarter notes after it; and in the last two quarter notes the chord before for as long as it is offered, or else the reading ranked first. To rebuild the reading after slice *i*, go through entries 0 to *i* in order; at each, drop the segments that start at or after the start of the first listed segment, then add the listed ones. The last entry gives the main line.

## view

Writes one HTML page that shows a score with its analysis.

```sh
harmo view SCORE --out PAGE.html [--verovio PATH|URL] [--title TEXT] [--expert] [--bars N]
```

It runs the same analysis as `analyze` and takes the same options and settings.

| Option | Meaning |
| --- | --- |
| `--out FILE` | The page to write. Required. |
| `--title TEXT` | Replaces the title. By default the title is the composer and work from the piece's place in the corpus, else the title in the score file, else its file name. |
| `--bars N` | Writes the page of the first N bars only. |
| `--verovio PATH\|URL` | Where the page loads `verovio-toolkit-wasm.js` from. Written into the page as given, so a path is relative to the page. |
| `--expert` | Adds the piece's expert analyses (below). |

The page contains everything it needs except the program that draws the score: the analysis document as `analyze --json` writes it, the score file, the measure layout, notes and tempo marks, and the viewer's code and styles. The score is drawn in the browser by [Verovio](https://www.verovio.org), which the page loads from a public address (jsDelivr) at the version harmo is tested with. To open a page without a network connection, put a copy of `verovio-toolkit-wasm.js` next to it and pass `--verovio verovio-toolkit-wasm.js`. The tools that write many pages (`tools/view_gallery.py`, `tools/chord_survey/pages.py`, `tools/inspection/pages.py`) need such a copy in their output folder. When Verovio cannot be loaded, the page says so and shows the analysis on a plain time axis.

### The page

- **Map:** key areas (hatched where another key is also offered), tonicizations, cadences and phrase endings for the whole piece.
- **Strip:** the score as one system that scrolls sideways. Repeats are drawn as written, not played out. Chord symbols and analysis labels in the score file are left out.
- **Lanes,** aligned to the notes:
  - **Phrases:** a bracket for each phrase.
  - **Cadences:** a box from the first chord the detector used to the arrival.
  - **Key:** a band for each stretch in one key, with another key hatched beneath it where one is also offered; a box under a pivot chord with its Roman numeral in both keys (`pivot C: IV = G: I`); a dashed `also e` box for any other key in which a shown Roman numeral is written; a white `→ V` box inside the band for a tonicization.
  - **Chords:** the chord of each span as a symbol (`G7`, `C/E`), readings that differ only in key shown once, others stacked in offer order.
  - **Roman numerals:** a stack of readings for each span, in offer order, from the readings offered two bars on. A heavier outline marks a span where other readings are offered.

  A `?` on a box marks a cadence or phrase ending of which other readings are offered. Double-outlined boxes show what the readings offered contain that the reading shown does not (`HC in G`, `end`, `G`, `→ V`).
- **Playhead:** shows what the listener can report as the piece goes on, from `slices`, `moments`, `held_starts`, `committed_keys` and the `held` lists. Click or drag on the score to move it, or use the keys below. The lanes stop a little before the playhead, since a reading is shown only [once the music that it depends on has been heard](engine.md#when-the-readings-can-be-given). At the end they show the final reading.
- **Table** (the button in the top bar, or `r`): the readings considered at the playhead, as [`harmo table`](#table) prints them. Pressing a cell shows its reason in full and marks in the score the notes that the reason mentions. Where a note that a chord needs is silent, the marked notes are those that sound. The table gives the readings once settled, and its heading says by which place the music that they depend on has been heard. With `--expert`, a tag marks the expert's reading and any that past rounds' judges were asked about; pressing it shows their reasons.
- **Inspector:** opens on a selected label (a click, or Enter for the reading at the playhead) and follows the playhead. It names the chord, says which other readings harmo offers, and gives the readings offered, those [preferred](design/preferred-readings.md) before those only possible, key changes and tonicizations the chord belongs to, what each rule found with its sources, and when the listener first heard the event in this way. Where the readings have `findings`, it opens with an explanation (`viewer/src/wording/explanation*.ts`), the same text that `harmo explain` prints.

With the playhead on a slice, the page shows only what was known then: music after the playhead is dimmed, the Key lane shows the committed key, and no label says that it will be revised. The **Whole piece** switch shows the main line in every lane; a chord where another reading was ranked first at the time has a folded corner and a dashed underline.

### Expert analyses

`--expert` adds the expert analyses of a corpus piece. The score must be the file that `data/manifest.json` lists for the piece. Each analysis gets a tinted lane named **Expert** above the Roman numerals (the other lanes are then marked `harmo`), and the page embeds the expert document in the element `harmo-expert`. An expert lane always shows the whole piece. Its rows:
- **Cadences:** a box on each labeled cadence, marked `≠` where no reading offered within a quarter note contains a cadence of that type.
- **Key** and **Roman numerals:** the expert's labels, with tonicizations found by the same rules as harmo's.
- **Differences:** a mark under each stretch where no reading offered two bars after the moment, as the page shows them, is the expert's label. The mark is the best [verdict](measures.md#practical-verdicts) among them against this expert: `≈` written differently (hover to see the [convention](measures.md#written-differently)); `~` defensible (hover to see the [open question](measures.md#defensible)); `≁` against a [tendency](measures.md#tendency); `≠` on a solid ground, unexplained. A stretch without a mark has a reading offered that is right.

Each lane is compared with its own expert, while the checks and `inspect` use the best verdict against any of the piece's experts, so a mark can be stricter than the checks. Marks are not shown while the lanes show what the listener held at the playhead.

### Keys

`?` or **Keys** in the top bar lists these; they work wherever the focus is in the page. A capital letter is the key with Shift.

- `←` `→`: Back or on by one change in the notes
- `B` `b`: Back or on by a beat
- `,` `.`: Back or on by a chord of the main line
- `Shift ←` `Shift →`: Back or on by a bar
- `C` `c`: To the cadence before or after
- `P` `p`: To the phrase ending before or after
- `K` `k`: To the key change before or after
- `T` `t`: To the tonicization before or after
- `O` `o`: To the place before or after where other readings are offered
- `Home` `End`: To the start or end of the piece
- `Space`: Play or pause
- `m`: Sound on or off
- `l`: Bring the playhead to the middle of the view
- `f`: Whole piece on or off
- `r`: The table of the readings considered at the playhead
- `Enter`: Inspect the Roman numeral at the playhead
- `↑` `↓`: With the inspector open, move to other readings at the same place
- `Esc`: Close the inspector

The keys that go to an event stop where the listener first knows of it. Play sounds the notes with a synthesized tone (Web Audio) at the score's tempo marks (90 quarter notes a minute without them), at half, three-quarter or full speed. Repeats are not played out.

### Viewer development

The viewer's code is in `viewer/` (TypeScript). Its bundle, `viewer/dist/`, is committed and compiled into the binary, so building harmo needs no Node. After changing the viewer, rebuild the bundle and then harmo:

```sh
cd viewer
npm ci
npm run check    # lint, type check, unit tests, and the bundle
```

- `npm run test`: unit tests, including a check that the Key lane names the key of every Roman numeral shown over its chord. `npm run key-lane-pieces` (`--harmo PATH`, `--data DIR`) and `npm run moments` rewrite the test documents `keyLanePieces.json` and `explanationMoments.json` in `viewer/src/testing/`.
- `npm run e2e -- page.html...` opens pages in the browser named by `HARMO_BROWSER` (a Chrome or Chromium executable) and checks keys, lane alignment, play speed and, on `--expert` pages, the expert lanes. Write the pages with `--verovio viewer/node_modules/verovio/dist/verovio-toolkit-wasm.js`.
- `npm run e2e:listening -- HARMO_BINARY score.mxl...` checks that the page shows only what was known at the playhead: it compares the page of the whole piece with pages of the piece cut after a quarter, a half and four fifths of its bars at the same slices.

Other tools can embed the viewer: the bundle defines `HarmoViewer.mount(container, { analysis, expert, outline, score, tables, verovioUrl })`, where `analysis` is the `analyze --json` document, `tables` the `table --json` document of the whole piece, and all but the first are optional. `outline.notes` and `outline.tempos` are what Play sounds.

`uv run tools/view_gallery.py HARMO_BINARY DATA_DIR OUT_DIR` writes `--expert` pages for sixteen corpus pieces and an index into `OUT_DIR`, which needs a copy of `verovio-toolkit-wasm.js`.

### Serving the pages of the corpus

`tools/serve-pages/serve.py` (serve-pages) is a small web server (Python 3, standard library only) that serves the page of any piece in `data/manifest.json`:

```sh
python3 tools/serve-pages/serve.py [--host HOST] [--port PORT] [--repo DIR] [--cache DIR]
```

- `--host` (default `0.0.0.0`) and `--port` (default 8080).
- `--repo DIR`: the checkout with `data/`, `target/release/harmo` and `viewer/node_modules`. The default is the main checkout.
- `--cache DIR`: where built pages are kept, compressed, keyed on the piece and the binary's modification time. The default is a folder under `/tmp`; see `serve.py`. The cache is kept under 2 GB.

From a sandbox, publish the port with `sbx ports claude-harmo --publish 8080:8080` and open `http://localhost:8080/`. The index lists every piece with a filter. The first request for a page runs `harmo view SCORE --expert` and shows a page that reloads until the build is done. At most two pages build at once. Pages load Verovio from the server.

## explain

Prints the explanation that the whole-piece inspector shows for a reading at a place.

```sh
harmo explain SCORE MEASURE.BEAT [--reading TEXT]... [--sources] [--code] [--trace]
```

`MEASURE.BEAT` counts beats in quarter notes from 1; `15.2.5` is the half beat after beat 2. The text comes from the viewer's wording code (`viewer/src/explainCli.ts`, bundled into `viewer/dist/harmo-explain.cjs`), which runs with Node.js, so Node must be on the path. It takes the options and settings above.

```sh
harmo explain score.mxl 15.2                              # the first reading listed at m. 15, beat 2
harmo explain score.mxl 15.2 --reading "V43/V in C"       # another reading, offered there or not
harmo explain score.mxl 15.2 --sources --code             # with the rules, citations and code behind each sentence
harmo explain score.mxl 15.2 --reading "V7 in C" --trace  # and how the engine arrived at it
```

| Option | Meaning |
| --- | --- |
| `--reading TEXT` | Explains another reading, written `FIGURE in KEY` or `KEY: FIGURE`. Repeatable: the first is explained, and `--trace` traces each. |
| `--sources` | Adds under each sentence the rules it comes from, with citation numbers, and lists the citations under *References*. |
| `--code` | Adds where each rule is registered in the source, and lists the search's decisions with where each is made. With `--texture-analysis 1` it also lists the notes found in implied voices at the moment. |
| `--trace` | Adds how the engine arrived at the reading, or where it was ruled out (below). |
| `--offer-lag N` | Reads the states held N quarter notes after the slice in place of `settled_lag`. |

The readings compared are those offered from the states `settled_lag` after the slice that holds the moment. To see those the bench's main figures judge, at the end of the piece, give a delay longer than the piece, such as `--offer-lag 100000`. The line under the heading lists them by rank, readings that share a rank together, then those offered from the states at `offer_lag`, each with how long after the moment they can be given. *Which readings are preferred* gives the reason for each that is, and lists the others as also possible. *Why the readings come in this order* gives the result of each comparison and each reading's rank, and says that readings sharing a rank are equally likely by the comparisons. Where the readings offered are in different keys, *What comes later* gives the next authentic cadence in one of those keys that a reading offered contains, and where the main line changes between them.

For a reading that is not offered, *Why this reading is not offered* comes first: at which step it was ruled out and by which rule, in the words of the summary that begins its `--trace`. For a reading left out because of its cost, it gives the difference from the cheapest reading and how that difference is made up.

`--trace` prints the account of each reading ([explanations.md](design/explanations.md)). Nothing is recorded during the search, and the piece isn't searched again: the engine calls the steps that made the decisions again on what the search stored, and prints the reasons they return. If they don't give what the search stored, the command reports an error. The trace contains, in this order:

1. **The readings offered**, grouped by key. Each group begins with how the key was reached, and each reading is given with its place in the order, where its chord began and why it is offered.
2. **For each reading asked about:** where its chord began, in every sequence of readings that leads to it, and because of which notes; how its key was reached; and whether it is offered or at which step it was ruled out, with the notes and the source. A figure that can mean several chords is explained for each of them.

A chord is said to be *heard* where the engine hears it, followed by those of its notes that sound, if not all do. Only notes are said to sound. With `--code`, each source is followed by the decision of the design and the place in the code.

## table

Prints every reading considered at a moment and whether it passed each step: a row for each reading and a column for each step, with the reason in the cell where it stops.

```sh
harmo table SCORE [MEASURE.BEAT] [--reading TEXT]... [--all] [--json]
```

```
Rank  Reading            Chord      Suggested  Let in  Survives  Borne out  Offered  Preferred
1     V7/V in A          B–D#–F#–A  ✓          ✓       ✓         ✓          ✓        fits best
-     ii7 in A (expert)  B–D–F#–A   ✓          ✓       ✓         ✗ D does not sound
-     iv6 in c#          F#–A–C#    ✓          ✓       ✓         ✓          ✗ much less likely than another
```

| Step | Question | What decides |
| --- | --- | --- |
| Suggested | Do the notes suggest its chord? | the rules that propose chords; a chord held from before goes on |
| Let in | Can the music enter its key, and can its chord begin after the one before? | `parents/opens.rs` |
| Survives | Do the notes that follow leave its chord and key standing? | the chord conditions, the opening key and the keys in play, up to the slice at which the readings are offered |
| Borne out | Have the notes that identify its chord sounded? | the pool of the moment (`offers/offer/pool/judge.rs`) and the seventh-chord filter |
| Offered | Is it likely enough beside the likeliest reading, and is its key still heard? | the cost of each reading (`offers/order/cost.rs`) and the keys left behind (`offers/offered/left_behind.rs`) |

**The last column** says why a reading offered is [preferred](design/preferred-readings.md), by the first reason that holds, or that it is only possible. A possible reading may still be right. With `--reading`, the reason is given in full.

The readings are those offered from the states held `settled_lag` quarter notes after the moment, as `explain` shows them, or `--offer-lag` after it. The heading says by which place the music that they depend on has been heard. Those offered come first, in their order, then the experts' readings where the score is a piece of the corpus, then the others, starting with those that passed the most steps. A reading offered as another name of a chord that an interpretation holds, such as V6 beside vii°, shows `·` for the steps that the other reading took. Each reason is the one that the step returned with its decision, and is always worded in the same way, also in `explain --trace` (`crates/harmo-cli/src/reasons/`).

**The chord beneath.** Where the reading ranked first two bars on decorates another chord, the table says underneath which chord goes on beneath it, how this is known, with the pages, and from when it can be said ([the design](design/chord-beneath.md)). `explain` says the same.

**The key beneath.** Where the key of that reading is heard within a home key, the table and `explain` say in the same way which key goes on beneath it, or which two, and what the chord is from there ([the design](design/key-beneath.md)), which is offered as a reading too where the home key comes back.

**Past judgements.** Where blind judges of past rounds were asked about a reading at the moment, the table marks it, `(judged wrong by 2 of 2)`, adds a row for it if it has none, and gives each judge's verdict and reason below. They are read from the folders of the rounds, `tools/practical`, or the folder that `--judgements DIR` names, each time the command runs, so a new round's verdicts show as soon as they are saved. A verdict on a chord or a key is given as such.

| Option | Meaning |
| --- | --- |
| `--reading TEXT` | Adds a reading, whatever step stopped it, written `FIGURE in KEY` or `KEY: FIGURE`, and explains each of its steps in full with the rule and source. Repeatable. |
| `--all` | Adds the readings that stopped at the moment itself, before any interpretation held them. |
| `--json` | Writes the table as JSON, of every moment of the piece where no place is given. |

**The JSON** lists each reading, note, source and reason once, and refers to them by their places in those lists:
- `steps`: `id`, `name` and `asks` (the question).
- `readings`: `key`, `figure`, `chord` and `notes`, the notes of the chord.
- `reasons`: `step`, `stops` (whether it stopped the reading), `rule` (the name of the rule that decided, the same wherever it decides), `short`, `says`, `source`, the `slice` at which it was decided, `notes` (the notes it names) and `silent` (the notes that would have to sound and do not).
- `preferences`: why readings are preferred, each with `rule`, `short` and `says`.
- `judged`: what the judges of past rounds were asked about, with `subject` (`reading`, `chord` or `key`), `named` and `judgements` (`verdict`, `reason` and `by`, the judge's file). In its own `judged`, a row lists those about its reading, chord or key.
- `beneath`: the chords that decorate another, as in the [document of `analyze`](#the---json-document).
- `keys_beneath`: the stretches heard within a home key, likewise.
- `moments`: `slice`, `until` (the slice whose states offer its readings), `given` (the last slice that must have been heard before they can be given), `rows` (`reading`, `rank` where it is offered, `preferred`, its place in `preferences`, where it is preferred, `reasons` in the order of the steps, and `through`, the reading that took the earlier steps), `experts` (their readings), `beneath`, where the chord there decorates another, its place in the list, `keys_beneath`, where the key there is heard within one home key or two, their places in that list, and `others` (how many readings stopped at the moment itself and are left out).

So this file is enough to count readings by the step that let them in, to compare two runs with different `--params`, or to map the reasons over a score. In code, `harmo::considered::considered` returns the same rows with the reasons as the steps gave them.

## inspect

Prints each label of a piece's main analysis with the readings offered where the label begins, the one listed first beside it and the others after.

```sh
harmo inspect PIECE-ID [--analyst NAME] [--data DIR]
```

`PIECE-ID` is an id in `data/manifest.json`, such as `k282-3`. `--analyst NAME` uses another analysis than `main`; `--data DIR` another data directory. A `≠` marks a label that the reading listed first does not match exactly. After `|` comes the best [verdict](measures.md#practical-verdicts) among the readings offered where the label begins, judged at the end of the piece or with `--two-bars` two bars on, against any of the piece's experts: nothing for right, `≈` written differently, `~` defensible, `≁` against a tendency, `≠` unexplained. The viewer's expert lanes compare each label with its own expert alone, so they can be stricter. The readings offered after the first follow. It takes the engine and offer options of `bench`.

## notes

Prints the notes of each slice of a stretch of a score.

```sh
harmo notes SCORE FIRST [LAST] [--texture [--offer-lag QUARTERS]]
```

`FIRST` and `LAST` are measure numbers as the score numbers them, or `start` and `end`; `LAST` defaults to `FIRST`. Each line is one slice: its place (measure and beat), start and length in quarter notes, metric level, and its notes lowest first with their octave, `*` marking a note struck with the slice rather than held from before. `--texture` adds under each slice the notes found in implied voices besides those sounding, and the notes that a turn's end stops, taken `--offer-lag` quarter notes (default 2) after the slice.

## labelfit

Checks the labels of the expert analyses against the notes, independently of the engine.

```sh
harmo labelfit [--set NAME]... [--piece TEXT [--measures A-B]] [--min-gain FRAMES] [--top N] [--json]
```

| Option | Meaning |
| --- | --- |
| `--set NAME` | Sets to check. No default. |
| `--piece TEXT` | Prints the fit of each key span and measure of the matching pieces, with each measure's fit when its labels move by up to two bars. |
| `--measures A-B` | With `--piece`, prints each label in those measures beside the pitch classes that sound, and the pitch classes lowest over all parts and in the last part. |
| `--min-gain FRAMES` | The smallest gain a candidate must have to be listed. |
| `--top N` | Entries listed in each ranking. Default 40. |
| `--json` | JSON output. |

A label's **fit** is the share of the notes' sounding time, summed over voices, that belongs to its chord tones. The report gives the fit by set and these lists, ranked by the number of frames affected times the gain in fit:
- **Moves in time:** runs of labels that fit markedly better a beat or one to eight bars earlier or later.
- **Other keys:** runs of labels whose figures fit markedly better in another key.
- **Meters:** labels placed past the end of their bar.
- **Runs in the other mode:** runs whose chords all belong to the parallel mode of the key they name, which fit cannot detect. A run is listed only when it holds that mode's tonic and another chord and no chord of the named mode comes within it.
- **Runs whose figured bass never sounds lowest:** labels whose figures name a bass that is never the lowest note while the label is in force, while another chord tone is. Labels over a held bass, with fewer than two chord pitch classes sounding, or over a single line are left out.

Many candidates are not errors; check each against the score. To test a correction, write the ground truth into a copy of `data/` with `uv run tools/prepare_corpus.py --data DIR` and pass `--data DIR` to `labelfit` and `bench`.

## bench

Scores the readings offered at each moment against the expert labels by the five verdicts of [measures.md](measures.md#practical-verdicts) (right, written differently, defensible, against a tendency, unexplained), and applies [the checks](measures.md#keeping-a-change) that we use to decide whether to keep a change.

```sh
harmo bench [--set NAME]... [--label TEXT] [--compare RUN.json] [--beside RUN.json] [--limit N] [--cadences] [--detail]
            [--frames FILE.tsv]
```

It takes the options and settings of [Options and settings](#options-and-settings), including the scoring settings (`settled_lag` for the second check, `timing_tolerance`, `detail_limit`, `pivot_limit`) and `--without-equivalence`.

| Option | Meaning |
| --- | --- |
| `--set NAME` | Sets to load. Default `test`. |
| `--label TEXT` | Names the run. It is saved as `runs/TIMESTAMP-LABEL.json` (label `run` by default) and as `runs/latest.json`. |
| `--compare FILE` | The run to compare with. Without it, `runs/latest.json`, which every run overwrites. |
| `--beside FILE` | A reference run, such as one of another engine, whose [order figures](measures.md#order-figures) are printed beside this run's, over the pieces both hold, with no interval or verdict; beside acceptable within the first k ranks, its readings are counted at the numbers of readings that this run's ranks hold ([measures.md](measures.md#beside)). Where it records no ranks, a line says how its lists are read: as ordered by score, each reading in a rank of its own, or as in no order, all the readings of a moment in one rank ([measures.md](measures.md#order-figures)). |
| `--cadences` | Also scores cadences, phrase endings and key changes (below). |
| `--detail` | Prints the full report in place of the summary. |
| `--judged` | Prints after the report what [`harmo judged`](#judged) prints of the run. |
| `--frames FILE.tsv` | Writes one row for each stretch of labelled frames where the labels and readings stay the same, for tallies by the expert's label. |
| `--limit N` | Loads the first N pieces. |

The judging settings are in [Options and settings](#options-and-settings).

### Reading the summary

By default `bench` prints a summary: a main table, with figures for the readings offered at the end of the piece, and the [second check](measures.md#judging-points), with figures for those offered two bars after each moment. Run it with `--compare FILE`, where `FILE` is a run of the engine without the change, made with the same settings. Give `FILE` every time.

- **The heading** gives the run compared with and every setting, rule switch, parameter, set and piece in which the two differ. Where they differ in how readings are scored, or this run has pieces the other lacks, the changes are printed but the verdict is `NO VERDICT`. A run saved before both judging points were recorded holds only one of them: figures at that point are compared, and at the other the summary gives this run's figures alone and says why. Where the run compared with records no ranks, a line says how its lists are treated in the order figures.
- **The main table** has one row per figure and layer (whole, key, chord), numbered as in [the checks](measures.md#keeping-a-change): `1` a good reading is offered; `2` doubtful readings offered per moment; `2b` the same for the keys and chords offered by layer; `nothing offered`, the share of the music with no reading, for information; `3` both experts' views offered where they differ; `4` the experts' shared reading offered where they agree; `no chord stated`, the figure that should not get worse; `order`, for information only; and the [order figures](measures.md#order-figures): by rank, `R1` acceptable within the first k ranks (k = 1, 2, 3 for each layer) with `readings in first k ranks`, and `R2` doubtful readings in the ranks before the first acceptable one; then the summary at equal numbers of readings, `E1` expected acceptable among the first k readings and `E2` expected doubtful readings before the first acceptable one, each the mean over every order of the readings within each rank; and, for information, `first decided by a tie` ([measures.md](measures.md#first-by-chance)): the share of the music where the first rank holds more than one reading (`first rank shared`), and where it holds both an acceptable reading and one that is not, for each layer; and, for information, [where doubtful readings rank among the acceptable ones](measures.md#doubtful-ranks): `doubtful readings by rank` (above, level, below, none acceptable) and `first rank only doubtful` (in all, with an acceptable reading below, none offered), `doubtful above some acceptable`, `acceptable below some doubtful`, the mean `doubtful above an acceptable`, and, where two experts differ and both their readings are offered, the mean `doubtful above the lower expert reading`. `E1` and `E2` get a verdict only where the two runs offer the same readings at every moment; otherwise their verdict column reads `info`. The rank figures get none. `2` and `2b` count only the [moments where both versions offer something](measures.md#shared-moments). Each set has a column with the change and its 95% interval, and one with the verdict:
  - `better`: the interval lies wholly on the better side of zero;
  - `passes`: it includes zero;
  - `rose: judge a sample`: doubtful readings rise, so a sample of what was added has to be judged ([workflow](workflow.md#when-a-change-makes-something-worse));
  - `FAILS`: the interval lies wholly on the worse side, for any other figure.

  Beneath a figure that is better or fails, a row gives its value before and after.
- **The readings preferred** beside all those offered, by the same six figures, for information ([measures.md](measures.md#preferred)). A run saved before they were recorded has none, so only this run's are given.
- **A third expert:** for the pieces of each set named that have two analyses, by collection and together, how often the experts agree, how often a third expert would be expected to give the label they share, and where harmo lists that label, with the change and its interval ([measures.md](measures.md#third-expert)).
- **The collections** of ten pieces or more: each set says that all collections pass, or in which a check fails or doubtful readings rise.
- **The verdict** is `KEPT` when some figure that a change should improve (`1` to `4`, and `4` only on `agreement-tune`) is better in a set named and nothing fails in any set or collection; otherwise `REJECTED`. Where it would be `KEPT` but doubtful readings rise somewhere, it is `NEEDS JUDGING`. A line above it says whether the readings offered are the same as a set at every moment. Where the run compared with does not record what a check needs, the check is named as not made, and the verdict is `NO VERDICT` unless another check fails. Where the readings offered are the same, the change [only reorders](measures.md#reordering): `E1` for k = 1 or 2 better on `tune` keeps it, and `E1` or `E2` worse in a set or collection fails it.
- **The second check** gives, for each set named, each figure of the checks at the end of the piece and while listening (two bars after each moment), the gap between them, and the change while listening, marked `better` or `worse`. It has no effect on the verdict.
- **Beside a reference run** (`--beside FILE`): a table of the order figures and of how often the first place is decided by a tie, in this run and in the other, for each set named, and the number of pieces compared. Beside `R1` and its readings, the other run's column counts its first readings at the number this run's first k ranks hold at each moment.

`KEPT` is only about the figures; the cause and explanation checks must still be made ([measures.md](measures.md#keeping-a-change)). To see why a figure changed, use `bench --detail`, `compare-runs`, `differences --compare FILE`, `explain` and `view --expert`.

### The full report

`--detail` prints, for each set named, `tune` first:
- the figures that a change should improve: the share of the music where some reading offered is acceptable (leaving out moments whose notes state no chord, [measures.md](measures.md#thin-textures)), doubtful readings offered per moment, how often both experts' readings are offered where they differ, and how often a reading offered is right where they agree ([measures.md](measures.md#experts-agree)), with the figures for [a third expert](measures.md#third-expert);
- the offers by layer (`2b`), the share of the music where nothing is offered, the figure that should not get worse, and with a previous run the collections and the verdict, with each smaller collection listed for information;
- the order figures by rank, the summary at equal numbers of readings, how often the first place is decided by a tie, and the run named by `--beside` where one is given;
- for information only: the order of the readings, the best group offered at each moment, and every alternative by group;
- the time taken, and what the search holds after each slice (hypotheses held, distinct keys, hypotheses by how their latest chord is heard), recorded per piece under `search_census`;
- the second check, with the order figures as well;
- for the test pieces, how often the reading listed first is exactly the expert's label, beside AugmentedNet's published figure, at the end of the piece and two bars after each moment, with the key alone, the chord alone and any reading offered. Where several readings share the first rank, the share of them that is exact counts, and the last two columns give how often that happens and how often one of them is exact;
- the listener's figures: `revision window`, changes per bar, `key status at the time`, `committed key at the time`, and `offer delay` (the median delay in quarter notes before the states held offer the expert's own label, which can be [given](engine.md#when-the-readings-can-be-given) only later, and the shares offered within a beat, within a bar and not at all);
- with `--compare`, the change in these and in `stability`, `verdict on the main line`, `offered verdict`, `alternatives per frame` and `by layer`; some need a previous run that saved the matching counts.

`HARMO_EXTRA_DECIMALS=N` prints each change and its interval with N more decimals.

**With `--cadences`** ([measures.md](measures.md#cadences-and-phrase-endings)), for each split and labelled corpus and each cadence type, for cadences of any type and for phrase endings, `bench` prints, first judged at the end of the piece and then two bars after each moment:
- **labels offered:** the share of labels that some reading offered within a quarter note contains;
- **found:** how many are offered;
- **unexplained:** the share of what is offered that has no matching label within a quarter note;
- **order** (information only): of the moments at which some reading offered contains a cadence with a matching label, the share at which an earlier-listed reading contains a cadence without one.

**Key changes, with `--cadences`** ([measures.md](measures.md#key-changes)), for each split and for each collection of ten pieces or more, each figure with its 95% interval and its change from the run compared with: `labels offered`, and how much of it is there `by chance` and `beyond chance`; the share of the changes offered that `no expert` has, and the share that one hears as `tonicized there`; and the mean `range in quarters`.

Each has a 95% interval from resampling the pieces and, with `--compare`, its change. The same figures follow for the [main line](#analyze) as it stood at each moment and at the end, with precision, recall and F1.

**Saved data and environment.**
- Each run saves, for each piece, the readings offered at each labelled frame with their verdicts, at the end of the piece (`judged.at_end.lists`) and two bars after each moment (`judged.two_bars.lists`), in runs of consecutive frames with the same list. A frame is a thirty-second note, so frame × 0.125 is the time in quarter notes. Where several labels are options of one reading not yet settled, `options` gives, for each run, the reading each label belongs to. `--frames` writes those of the end of the piece.
- `HARMO_SHARED_MISSES=1` prints to standard error, for each frame where two experts give the same whole reading and no reading offered is right or written differently, a tab-separated line, `SHAREDMISS` for the readings offered at the end of the piece and `SHAREDMISS_TWO_BARS` for those two bars after each moment (piece, frame, place, the shared reading, whether a reading offered keeps its key and its chord, whether the notes state no chord). `VIEWMISS` marks a frame where two experts differ and the reading of one isn't offered (piece, frame, place, that reading, the other expert's, whether the other's is offered). `tools/inspection/shared_misses.py` sorts them by kind, and says which misses were offered two bars on and lost by the end.
- `HARMO_OFFER_SOURCES=DIR` writes, for each piece, which step of the offering added each reading offered, and whether it passes the tests of the notes, at the end of the piece and, in the folder `DIR/two-bars`, two bars after each moment. With `HARMO_OFFER_CLASSES` also set, each line gives the reading's classes.

### How the readings offered are chosen

The readings offered at a moment are taken from the listener's states held at its slice. A reading is offered if a state held at the report point goes back to it and the notes heard by then fit it, and each open question is answered both ways ([search.md](search.md); decisions 1, 24 and 31 of [the listener-state design](design/listener-state.md)). There is no limit on their number, but those that cost more than the cheapest one by more than a change of key are left out ([design](design/listener-state.md#the-readings-too-costly-to-offer)), and so are those in a key that the music has left behind ([design](design/listener-state.md#a-key-left-behind)). One offer rule, `offer.common_chord_before_sign`, adds a name in the new key for a chord that was named in the key held, where a sign of the new key comes later in the interpretation. The same readings are offered in `bench`, in the documents of `analyze` and `view`, and in `explain`.

## judged

Lists the readings that blind judges of past rounds found wrong and a saved run still offers, by how they differ from the main expert's label.

```sh
harmo judged [RUN.json] [--two-bars] [--piece TEXT] [--kind TEXT] [--limit N] [--json] [--judgements DIR]
```

`RUN` is `runs/latest.json` unless given. It first counts the readings, chords and keys judged, by whether every judge, some or none found them wrong, and whether the run offers them at the moment judged. Then come those that every judge found wrong and the run still offers, in groups by kind of difference, the largest first, each with a judge's reason and the `harmo table` command that shows how it came to be offered. A chord or key counts as offered where some reading offered has it.

Use the list to find what the readings of a group have in common, not to fix them one by one: a verdict is one judge's, on one moment, and a change is kept only by [the checks](measures.md#keeping-a-change).

| Option | Meaning |
| --- | --- |
| `--two-bars` | Takes the readings offered two bars after each moment in place of those at the end of the piece. |
| `--piece TEXT`, `--kind TEXT` | Keeps the pieces whose ids, or the groups whose names, contain the text. |
| `--limit N` | Readings listed in each group (default 5). |
| `--json` | One JSON object for each reading judged: its piece, place, name, verdicts with reasons, `found`, `kind` and the reading `offered`, or `null`. |

The verdicts are read from the folders of `tools/practical` by `harmo_bench::judgements`: a file whose entries name a piece describes places, one whose entries give a verdict without a piece contains a judge's verdicts, and a verdict belongs to the place of its name in the nearest folder above it. Verdicts on cadences and phrase endings are left out.

## doubtful

Shows why a saved run offers its doubtful readings: how many of them passed each step by each rule, and what is wrong with their keys and chords. It changes nothing and makes no new judgments.

```sh
harmo doubtful [RUN.json] [--set NAME]... [--piece TEXT] [--two-bars] [--limit N] [--json] [--judgements DIR]
```

`RUN` is `runs/latest.json` unless given. The verdicts are the run's, so the total is the bench's own figure `2`. The reasons are those that the engine's steps give as it searches each piece again, by the names that [`harmo table --json`](#table) gives their rules, so the engine must offer the same readings as the run, and the command says so where it does not. All of `tune` takes about five minutes on 12 threads and 6 GB of memory.

**By step and rule.** For each rule by which readings passed a step: the doubtful readings a moment and their share of all of them; the acceptable readings a moment that passed by the same rule; `the only`, those of them that are the only acceptable reading offered at their moment, which would be lost if the rule were stricter; how many of the doubtful ones past judges were asked about, and the share that every judge called wrong. The step Survives is left out, since a reading passes it when nothing has ruled it out, and not by a rule.

**By rank.** For all doubtful readings and for each fault and case, the share ranked above every acceptable reading of their moment, level with the first acceptable one, below it, and at moments where nothing acceptable is offered ([measures.md](measures.md#doubtful-ranks)). Frames whose notes state no chord are left out of these shares.

**By what is wrong.** A reading's key, its chord or both can be doubtful, so a reading can be counted twice; `alone` counts those with one of the two faults only. Each fault is named by the first of these that holds.

| Fault of the key | How it is recognized |
| --- | --- |
| named in a key to come | it is there by `offer.common_chord_before_sign`, which names a chord again in a key that some interpretation turns to within two bars; the cases tell whether any interpretation's own reading in that key is offered by then. Or it is there by `offer.leads_to_dominant`, which names a chord in the key to whose dominant it leads, or by `offer.leads_to_chord`, which names a dominant in the key of the chord to which it goes |
| another name for its chord | it answers another open question, such as a tonicized key named as a modulation |
| the other mode | its key has the expert's tonic |
| an old key is kept | an expert has heard the key since it came into play in the interpretation that has held it longest, and has left it; the cases tell whether the expert's key is in play beside it |
| the opening key is not settled | no sign has settled the opening reading |
| a key that no expert has heard | it is the key held, and none of the experts has heard it since it came into play |
| a new key is let in | it is a local tonic, or not in play, and no expert has heard it since it came in; the cases tell whether the chord that brought it in was acceptable |

| Fault of the chord | How it is recognized |
| --- | --- |
| never sounds whole | the notes that identify it (its root, third and any seventh) do not all sound in the moment's beat, nor at once anywhere in its span |
| goes on after it has ended, begins too early | the same chord is acceptable earlier, or only later, in its span |
| another chord stated in full | the notes sounding hold a whole triad with a note outside it |
| a note taken as a nonchord tone | another reading offered at the moment leaves fewer of the notes sounding outside its chord |
| a seventh added or left out | it is the expert's triad with a seventh, or the reverse |
| a brief chord | it holds the notes that the expert's chord leaves outside |
| fits as well as the expert's | none of these |

Then come examples of each fault, one from a piece: those that every judge called wrong first, then the longest, each with the `harmo table` command that shows its steps. A reading listed under a fault is not always wrong. The share of a fault's readings that judges called wrong is a better sign of that, but the places judged were chosen in other rounds for other questions, so they are not a random sample.

| Option | Meaning |
| --- | --- |
| `--set NAME` | The sets whose pieces are counted (default `tune`). |
| `--piece TEXT` | Keeps the pieces whose ids contain the text. |
| `--two-bars` | Takes the readings offered two bars after each moment in place of those at the end of the piece. |
| `--limit N` | Examples printed of each fault (default 2). |
| `--json` | One JSON object for each reading offered, acceptable or not, and each stretch of the music within a slice: its verdicts, the rules it passed by, where its key and its chord came from (`key`, `chord`), what judges said, and its faults. |

## compare-runs

Pairs two bench runs piece by piece and frame by frame and finds where the readings offered, or their verdicts, differ.

```sh
harmo compare-runs BEFORE.json [AFTER.json] [--piece TEXT] [--effect NAME] [--limit N] [--json]
```

`AFTER` is `runs/latest.json` unless given. It compares the readings offered at the end of the piece, or with `--two-bars` those offered two bars after each moment. Both runs must hold the readings offered at that point; where one does not, the command says so and stops.

| Option | Meaning |
| --- | --- |
| `--piece TEXT` | Keeps the pieces whose ids contain the text. |
| `--effect NAME` | Lists only the places with that effect (below), named with dashes: `best-worse`, `acceptable-alternative-lost`, and so on, or `both-views-lost` or `both-views-gained` for places where both experts' readings are offered on one side only. The summary still counts every place. |
| `--limit N` | Places listed per group (default 10). |
| `--json` | One JSON object per place (or `--limit N` per group), then the summary. |

Each differing frame is given all the effects that apply to it, in the terms of the [checks](measures.md#keeping-a-change): the best verdict offered better or worse (for the whole label, the key alone and the chord alone); an unexplained alternative removed or added; an acceptable alternative gained or lost; and the order fixed or broken. A frame is **helped** if every effect is good, **hurt** if every effect is bad, **mixed** if some of each, and **neutral** if none applies.

Consecutive differing frames of a piece with the same lists before and after form a **place**. Each place also has a **kind of difference**, as `label_relation` names it: the layer (`key`, `chord` or `key and chord`) and how, such as `key: relative` or `chord: another inversion`, or `same readings, reordered` or `same readings, other verdicts`.

It prints how many labelled frames were compared and differ, and which settings differ between the runs; the share of frames in each group, with the number of places, over all pieces, for each set of the after run and for each kind of difference; and for each group its largest places: the piece, where the place begins (MEASURE.BEAT) and its length in quarter notes, its kinds, the lists before and after with verdict letters on the whole label, key and chord (`r` right, `w` written differently, `d` defensible, `u` unexplained), its effects, each expert's reading where a second expert disagrees and whether it is offered before and after, and a `harmo explain SCORE MEASURE.BEAT` command that opens it.

## sweep

Benches each point of a grid of settings and saves the results, best first.

```sh
harmo sweep SWEEP.json [--limit N]
```

It prints each point as it is done and the ten best at the end, and saves all to `runs/sweep-TIMESTAMP.json`. The file is a JSON object with:
- `sets`: the sets to load;
- `objective_set` and `objective`: the set and the figure by which points are ranked. The only objective is `acceptable offered`, the share of the music where a reading offered at the end of the piece is acceptable;
- `base`: the rule switches, parameters and settings shared by every point, keyed as in `--params`;
- `grid`: the values to try for each key;
- `one_at_a_time`: varies one key at a time from the base instead of trying every combination.

A point ranked first still needs `bench --compare` and the checks.

## invariance

Checks the engine without any expert: it changes a piece in a way that should make no difference to what a listener hears, and compares the readings offered for every slice, from the states `offer_lag` after it, with those of the piece as written.

```sh
harmo invariance [--set NAME]... [--check transpose|cut|halve]... [--pieces FILE] [--limit N] [--out FILE.json]
```

- **`transpose`** moves the piece a minor third, up or down, whichever brings its notes nearer to C major. A difference means that a rule depends on which key the music is in. Pieces that reach the sharpest or flattest key the engine has can differ, since the keys beyond it are missing: Reger's modulations 76 and 77, which end in A♯ and E♯ major, are two.
- **`cut`** takes away the second half of the bars. A difference means that a rule used later music. Only the moments whose readings can be given by the cut are compared, as in the [prefix-invariance test](engine.md#keeping-the-readers-after-the-search-causal), which checks every report on fewer pieces.
- **`halve`** writes the piece in notes half as long, with its metre (4/4 becomes 4/8) and the listener's delays halved too. A difference means that a rule uses a duration in quarter notes. The engine has such rules, so this check does not pass.

For each check it prints the share of the music offered other readings, the share offered the same ones in another order, how many readings a moment only one version offers, and the ten pieces that change most, with the first difference in each. `--out` saves the figures of every piece. The set is `tune-order100` unless `--set` names others. `cargo test` runs the first two checks on a fixture, and on ten real pieces with `HARMO_EVIDENCE_TESTS` set.

## results

Runs the bench on `test`, `agreement`, `tune` and `agreement-tune`, and writes `RESULTS.md`.

```sh
harmo results [--out FILE] [--limit N]
```

`--out FILE` writes another file. It takes the other options of `bench`.

## practical-sample

Prints, as JSON, moments for judges of the practical verdicts ([measures.md](measures.md#practical-verdicts)).

```sh
harmo practical-sample [--set NAME]... [--count N] [--seed N] [--trials | --alternatives [--only RULE]] | --at PLACES.json
```

By default it draws `--count` frames (default 16) from each verdict group other than right, for the main line, at most one from a piece in each group. Each has its piece, time, measure, the experts' labels, the label ranked first, its group and the group's share of the music. The draw depends only on the seed (default 1), the piece and the frame.

| Option | Meaning |
| --- | --- |
| `--alternatives` | Draws from the readings offered after the first, by category, and gives the alternative as the label. |
| `--trials` | Draws, for each refinement of the rules that was tried, from the readings offered whose category it changes, and gives the reading drawn as the label. |
| `--only RULE` | Draws only from places that the named rule put in their group. |
| `--at PLACES.json` | Prints the verdict at the moments in the file, a list of `{name, piece, time}`, instead. |
| `--offer-lag N` | The delay of the readings used by `--alternatives` and `--trials` (default 2; pass 100000 for the end of the piece, which the checks use). |

The scripts in `tools/practical/` turn the sample into what a judge reads and score the verdicts; `packets.py --no-engine` leaves out the engine's view.

## Probes

None of the probes is part of the benchmark. Each loads `tune` unless `--set` names other sets, and takes the options and settings of `bench`. Output is JSON lines unless stated.

| Probe | Options | Output |
| --- | --- | --- |
| `probe-layer-offers` | | For each slice that covers a labelled frame: the place, the experts' labels, the first reading offered, and each key and chord offered by layer, with its verdict and the relation that the verdict is based on. |
| `probe-accounts` | `--refused`, `--gigabytes N` | Explains every reading offered at every moment of whole pieces, one piece after another, and gives the time and memory it took beside those of the search, as a line of JSON for each piece. `--refused` also explains the readings that `harmo table` shows as refused. It stops explaining a piece once the process holds N gigabytes (default 12), and says how many moments it explained. `told` is a number computed from all the accounts, the same in two runs whose accounts are the same. |
| `probe-added-keys` | | Each key offered that the readings offered without `offer.common_chord_before_sign` do not hold, over runs of frames with the same key, rule and verdict: how it was added (`pivot_alone`, `pivot_beside`, `parallel`, `tonicized`), its verdict and the experts' readings. |
| `probe-cadences` | `--lone` | Every labeled cadence or phrase ending, and every cadence offered that matches no label, as `bench --cadences` scores them: the cadence detected, the rank of the reading that contains it, every cadence offered within the tolerance, the chords around the label, and where no reading has a cadence of the label's type, the condition that left out a perfect or imperfect one, or else what the detector finds on the first reading (`rejected`). `--lone` lists instead the cadences and phrase endings of the final reading and of the reading ranked first at the time, with the texture around each. |
| `probe-chord-grounds` | | Runs each rule for chords and for offers on only the notes that it reported as its reason, at every fifth slice of whole pieces, and checks that the decision is the same. For a reason that something is missing, adds it and checks that the reason no longer holds. For a reading that costs too much, checks that the items named add up to the difference. Prints how many reasons of each kind were checked and how many failed, as a line of JSON for each piece. |
| `probe-drops` | `--targets FILE` (required) | For each moment in the file, what the search did with the wanted reading from the moment to when the readings are scored, and whether it is among the readings that those offered are taken from. Each line of the file is `PIECE<TAB>FRAME<TAB>READING`, the reading written as in a run's `lists` (such as `D: I6\|- D M 1`), with an optional fourth field `key` to match any reading in that key. |
| `probe-key-accounts` | | Calls each step of the search again on whole pieces and checks that it gives the keys that the search kept, checks each event reported about a reading's key against the notes, and gives the time taken, as a line of JSON for each piece. |
| `probe-key-play` | `--sample N` | Counts the labelled frames where the main expert's key is out of play in the listener's states, by reason, within 8 quarter notes of the expert's change of key or later in the area. `--sample N` lists N such places. |
| `probe-key-signs` | `--sample N`, `--seed N` | Counts the main expert's changes of key where the notes have no sign of the new key at the place the expert gives, and the frames where the expert's key is out of play, by reason. `--sample N` lists N random places (`--seed`, default 1). |
| `probe-nonchord-tones` | `--sample N`, `--seed N`, `--test figure\|listener` | Counts the labelled frames where a note outside an expert's chord is not explained as decoration of it (below). |
| `probe-slices-again` | | Runs the search's step for every slice of whole pieces again on what the search stored. Checks that the result is what the search kept, with the reasons, and what it dropped, and that the part of each slice kept for an explanation gives the same decisions, and gives the time taken, as a line of JSON for each piece. |
| `probe-texture` | `--per-piece`, `--sample N`, `--offer-lag N` | Compares the texture analysis (`score::texture`, [the listener-state design](design/listener-state.md), "Texture") with the main expert's chords: how often the expert's triad is whole in the notes sounding and in the notes the texture adds, how often a triad outside the chord is whole, and how often the lowest note is the expert's bass, each with a 95% interval. `--per-piece` gives each piece's shares; `--sample N` lists up to N places per piece where the comparison goes against the texture analysis. `--offer-lag` defaults to 2. |

**`probe-nonchord-tones`.** In the test by kind, a note outside the chord contradicts it unless it is a nonchord tone of a kind that the sources describe. The frames are divided by how the note's line approaches and leaves it and by voice. In the test by figure, the chord is checked as its segment goes on. The probe also counts the frames where the expert's chord would not be let in where its label begins, and the frames where it is ruled out by the listener's chord conditions. `--sample N` prints N contradicted places drawn at random, tab-separated: piece, MEASURE.BEAT, the expert's label, the note, how it is approached and left, and its neighbors in its line. `--test figure` or `--test listener` draws from that test.

## differences

Lists where the readings offered differ from the experts' labels, sorted by kind of difference, with how much of the music each kind covers. It describes the differences and does not say what causes them.

```sh
harmo differences [--set NAME]... [--ranked-first] [--compare FILE] [--json] [--places N] [--limit N]
```

It judges the readings offered as `bench` does, so its totals equal the bench's for the same run. The first table gives the best reading offered at both [judging points](measures.md#judging-points). The rest is judged at the end of the piece, or with `--two-bars` two bars after each moment. `--compare` needs a run judged at the same point; runs saved before the end was one were judged two bars on. The default set is `tune`.

| Option | Meaning |
| --- | --- |
| `--ranked-first` | Lists instead the differences of the main line (below). |
| `--compare FILE` | Prints, for each set that is not a subset of another, the change from an earlier `differences` run by kind, over the pieces in both: unexplained and acceptable alternatives per moment, acceptable less twice unexplained (the two-to-one rule of [measures.md](measures.md#keeping-a-change)), and the share of moments misordered, each with a 95% interval. |
| `--json` | Writes everything as JSON. |
| `--places N` | Up to 24. For each kind where the experts agree, prints N places drawn at random as `PIECE MEASURE.BEAT FRAMES: expert / first reading offered`, ready for `harmo explain`. |
| `--limit N` | Loads the first N pieces. |

Each run saves the alternatives of each piece by kind to `runs/differences-TIMESTAMP.json` and `runs/differences-latest.json`.

**The default report.** For each set and its subsets:
- **The best reading offered:** the share of frames where the best reading offered is right, written differently, defensible or unexplained. Frames where none is acceptable are assigned, by the first reading offered there, to the error kinds of `--ranked-first`, with the common pairs of labels and the longest examples.
- **The alternatives by kind:** each reading offered after the first, sorted by how it differs from the first (in the key, the chord or both, and how: tonicization against modulation, an applied chord against none, relative or parallel key, another inversion, another root, with or without the seventh, another quality). For each kind it gives the alternatives per moment that are unexplained and acceptable, those right, written differently and defensible, those whose key alone and chord alone are unexplained, and the share of moments **misordered** (an unexplained reading listed ahead of an acceptable one). Small kinds are merged into "other"; the kinds add up to the bench's totals.

`--json` gives `best_offered` and `alternatives` for each set.

**`--ranked-first`.** Assigns every frame that the main line gets wrong to one kind, ranked by frames lost, for each set and its subsets:
- **Where the experts agree, or there is one:** key errors by relation (relative, dominant, subdominant, parallel, tonicization against modulation, other), each sustained or brief; then, in the right key, a root a third, fifth or step away, a function (applied or not), a seventh added or missing, or an inversion. Labels the engine cannot produce are counted separately, by reason. A right label shifted by up to a quarter note counts as timing.
- **Where they disagree:** frames are classified by what the experts differ on (cadential six-four as I64 or V, tonicization against modulation, seventh against triad, and so on). Each class is scored on the layer where its experts differ (key, chord or the joint list): how often the main line matches either expert, how often both readings are offered, and why a missing reading is missing (`unproducible`, `held` but not offered, or `never` held).
- **Missed chords:** chords the main expert has that the main line does not (its root does not change within a sixteenth note of the expert's change of root). This is a tag across the error kinds, not a kind. The report gives their number, frames, lengths, how the frames spread over the kinds, and how often the expert's chord is among the chords offered by layer two quarter notes later, by key correctness and by the metric level of the onset.
- **Report-only splits**, each under its own `--json` key: `surface` (whether the notes under the label spell its chord, `crates/harmo-bench/src/surface/fit.rs`), `key_split` (key errors by kind, such as pivot placement or parallel mode), `lines` (stretches in which every sounding note has one spelled pitch class) and `key_onsets` (how soon a note of the new key sounds after each change of key, and whether the new key is offered and taken).
- **Corrections later:** the shares of frames right in both the reading ranked first at the time and the main line, corrected later, made wrong later and wrong in both, with the error kinds of the made-wrong and corrected frames (`flows` in `--json`).
- Chord changes per bar, and the largest wrong spans where the analysts agree.

## rules

`harmo rules` prints the rule catalog described under [Options and settings](#options-and-settings). It takes no options.
