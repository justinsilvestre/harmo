# Passages that experts have analyzed

A set of passages that authors have analyzed in print, with their reasons: which key, which chord, and where they change their reading of something heard earlier. The tool runs harmo on each and reports whether harmo arrives at the author's reading and, as far as this can be seen from its rules, whether its reasons are similar.

- **`passages/`** and **`scores/`**: the open set, one file for each passage, written as [FORMAT.md](FORMAT.md) says.
- **`aside.pack`**: the part kept aside, which nobody who works on the engine has seen.
- **`patterns.yaml`**: the patterns that the passages are examples of.
- **`reasons_in_harmo.yaml`**: which of harmo's rules correspond to each kind of reason that authors give, and how closely.
- **`lib/conventions.py`**: the ways of writing that count as the same reading, all in one list.

## How to run it

```sh
uv run tools/expert_passages/run.py                       # run harmo on the open set, save the result, print the report
uv run tools/expert_passages/run.py --harmo OTHER_BINARY  # the same with another version of harmo
uv run tools/expert_passages/report.py --places           # the latest report again, with every moment
uv run tools/expert_passages/report.py --confirmed        # without the passages whose score isn't confirmed
uv run tools/expert_passages/report.py RUN.json --compare OTHER_RUN.json   # the passages gained and lost
uv run tools/expert_passages/run.py --set aside           # only the totals of the part kept aside
uv run tools/expert_passages/check.py                     # check the files against FORMAT.md
uv run tools/expert_passages/test.py                      # the tool's own tests
```

Any version of harmo that has `table --json` and `notes` will work. The scores of the corpus must be in `data/`. Results, and the analyses kept to save time, go to `target/expert_passages/`.

## What the figures mean

- **First:** harmo ranks the author's reading first, alone or with others, for more than half of the time that the reading holds. **Lower:** harmo offers it at another rank. **Not offered:** harmo doesn't offer it, and the report says which step and rule stopped it. **No name:** the author's figure, such as V⁹ or a common-tone chord, isn't one that harmo can give, so harmo can't offer that reading. Where its notes can be worked out, the report says at which rank harmo has a chord with those notes and that bass in the same key.
- **Sharing the rank:** harmo may rank several readings first when they come out equal in every comparison. These count as first, and the report says how many of the firsts are such ties.
- **A passage is reached** when the author's reading is first at every one of its moments, and **partly** when at some. A passage whose moments all have no name is counted as **no name**.
- **When the readings are taken:** once harmo has heard the whole piece, and again two bars after each moment.
- **Chord alone** leaves out the inversion and the seventh, but keeps the key. **Key alone** looks only at the key.
- **What harmo ranks first instead** is given for each moment where it misses the author's reading, with how close it is: the same chord in the same key but for inversion or seventh, the same chord in another key, the same key with another chord, or neither. Moments where the author names only a key are left out of that count.
- **Also accepted** are the other readings that the author allows. Where the author hears a chord as decorating another, the tool looks for the main chord, and counts the other one as the **decorating chord**.
- **The chord that goes on beneath:** harmo may say, beside its readings, that the chord it ranks first decorates another, whether it only does so or also has a function of its own. Where the author hears it so too, this counts as *the author's* if harmo names the same main chord in the same key, whatever its inversion and seventh. It isn't counted in the figures above. The report gives separately how many moments and passages are reached if it is counted, and how often harmo says it of a chord that the author names without saying that it decorates another (leaving out cadential six-fours). That needn't be a mistake, since authors don't say everything they hear.
- **The home key that goes on beneath:** harmo may also say, beside its readings, that the key it ranks first is heard within a home key, and what the chord is from there. It may name two, the home key around the visited one and the main key of the music; the one closer to the author's reading counts. The report counts how often this is *as the author* (the same home key and the same chord named from it, or the home key alone where only a key is asked), in the author's key but with another chord, of a key where the author names only the one visited, or of another key. It does so separately for the moments where the author's reading is first and where it isn't. This isn't counted in the figures above.
- **Reconsiderations:** harmo *moved as the author* if it ranked the author's first reading first before the point where the author changes it, and the new one within two bars (8 quarter notes) of that point. Where the author only says that the music was uncertain at first, only the change to the new reading is judged.
- **In brackets** is a 95% interval, found by drawing the pieces again at random. With few pieces it is wide, and a difference within it may be due to chance.
- **Not sure:** moments where the collector had to guess at what the author means. They are counted separately.

An author's reading is one good reading, not the only one. Where harmo misses it, look into why; harmo isn't necessarily wrong there.

## How far the scores can be trusted

Scores written from the printed examples are checked against at least one independent source: the notes read once more from the page by someone who sees neither our score nor the name of the piece, a published digital score, or the noteheads taken from the PDF where the book's examples are stored there as drawings and not as pictures. A program compares them note by note, and each difference that could affect the harmony is settled by looking at the page. We follow the printed book, since that is what the author analyzed. An evident misprint is not followed.

A passage with `score_unconfirmed` has notes that no such source confirms. `report.py --confirmed` gives the figures without these passages. A published score whose licence keeps it out of the repository may still be used to compare with.

## Whether the reasons are the same

The table of reasons is based on the names of harmo's rules, so it is **only a rough guide**. A rule counts only where it makes a difference between the author's reading and its rivals, or where it reports a note that the author points to. Many of harmo's reasons appear in its explanation but not in the name of any rule, and there the table says that it cannot tell. To find out, have someone read the explanations:

```sh
uv run tools/expert_passages/reasons.py --sheet --count 20      # pages with the notes, the author's reasons and harmo's
uv run tools/expert_passages/reasons.py --read ANSWERS.yaml     # put the reader's answers into the run
```

A new run with the same binary replaces the old one, so you must then read the answers in again.

## Who may open the part kept aside

**Nobody who works on the engine, person or agent.** Once its passages are known, they can no longer show whether harmo does well on music that nobody had in mind. Run it with `--set aside`, which prints totals only and leaves out every group with fewer than 5 passages.

An **auditor**, who checks the set or the tool and doesn't change the engine, may use `--set aside --reveal`. It asks for the reason, and writes it with the date to `aside-opened.log`, which is kept in git. Nothing revealed is saved unless `--out` is given.

## How the set was divided

A **pattern** is a kind of situation in the notes, together with the reason why it is heard in a certain way, such as a new key that begins at a chord common to both keys, just before the new dominant. `patterns.yaml` describes each one, and every passage names its own. Two passages have the same pattern if someone who had understood one from its author's explanation could reach the other author's reading by the same reasoning.

**The rule:** a passage is kept aside only if there is an open one with the same pattern. The only example of a pattern stays open, since it is all we have to learn the pattern from.

1. `split.py` first divided the passages by piece. Those on the benchmark's test pieces were kept aside, and so were half of those on pieces not worked on before. The rest stayed open, marked `seen_before: true`.
2. `open_only_examples.py` then opened every passage without an open one of the same pattern. Some of them are on pieces of the benchmark's test split and are marked `test_piece: true`. Study only the passage there, not the rest of the piece.
3. `add.py` adds passages collected later by the same rule: a passage is kept aside if there is an open one with its pattern and its piece is new to us.

**Where a pattern has only one passage,** we can't tell from the set alone whether harmo handles the pattern in general or was only fitted to the example. To find out, change the passage. If you put it in another key or texture, the reading should stay the same. If you take away what the author gives as the reason, the reading should change. Or find other places in the corpus where the new rule applies, and have them judged blind.
