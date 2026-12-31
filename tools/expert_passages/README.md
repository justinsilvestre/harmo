# Passages that experts have analyzed

A set of passages about which an author has said in print how they hear them and why: which key, which chord, and where something heard earlier is heard anew. The tool runs harmo on each and tells whether harmo comes to the author's reading, and as far as its rules show it, whether for similar reasons.

- **`passages/`** and **`scores/`**: the open set, one file for each passage, written as [FORMAT.md](FORMAT.md) says.
- **`aside.pack`**: the part kept aside, which nobody who works on the engine has seen.
- **`patterns.yaml`**: the patterns that the passages show.
- **`reasons_in_harmo.yaml`**: which of harmo's rules say the same as each kind of reason that authors give, and how far they agree.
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

Any version of harmo will do that has `table --json` and `notes`. The scores of the corpus must be in `data/`. Results, and the analyses kept to save time, go to `target/expert_passages/`.

## What the figures mean

- **First:** harmo ranks the author's reading first, alone or with others, for more than half of the time that the reading holds. **Lower:** harmo offers it at another rank. **Not offered:** harmo doesn't offer it, and the report says which step and rule stopped it. **No name:** the author's figure, such as V⁹ or a common-tone chord, isn't in harmo's vocabulary, so harmo can't reach it. Where its notes can be worked out, the report says where a chord with those notes and that bass stands in the same key.
- **Sharing the rank:** harmo may rank several readings first, having nothing to tell them apart. These count as first, and the report says how many of the firsts are such ties.
- **A passage is reached** when the author's reading is first at every one of its moments, and **partly** when at some. A passage whose moments all have no name is counted as **no name**.
- **When it is read:** once harmo has heard the whole piece, and again two bars after each moment.
- **Chord alone** leaves out the inversion and the seventh, but keeps the key. **Key alone** looks only at the key.
- **What harmo ranks first instead** is told for each moment that it misses, with how near it comes: the same chord in the same key but for inversion or seventh, the same chord in another key, the same key with another chord, or neither. Moments where the author names only a key are left out of that count.
- **Also accepted** are the other readings that the author allows. Where the author hears a chord as decorating another, the main chord is looked for, and the other one is counted as the **decorating chord**.
- **The chord that goes on beneath:** harmo may say, beside its readings, that the chord it ranks first decorates another, whether it only does so or also has work of its own. Where the author hears it so too, this counts as *the author's* if harmo names the same main chord in the same key, whatever its inversion and seventh. The figures above don't count it. The report gives beside them how many moments and passages harmo comes to with it, and how often harmo says it of a chord that the author names without a word of decorating (cadential six-fours apart). That needn't be a mistake, since authors don't say everything they hear.
- **The home key that goes on beneath:** harmo may also say, beside its readings, that the key it ranks first is heard within a home key, and what the chord is from there. It may name two, the home key around the visited one and the main key of the music; the one nearer to the author counts. The report counts how often this is *as the author* (the same home key and the same chord named from it, or the home key alone where only a key is asked), in the author's key but with another chord, of a key where the author names only the one visited, or of another key. It does so apart for the moments where the author's reading is first and where it isn't. The figures above don't count it.
- **Reconsiderations:** harmo *moved as the author* if it ranked the author's first hearing first before the turn, and the new one within two bars (8 quarter notes) of it. Where the author only says that the music was uncertain at first, only the move to the new hearing is judged.
- **In brackets** stands a 95% interval, found by drawing the pieces again at random. With few pieces it is wide, and a difference within it may be chance.
- **Not sure:** moments where the collector had to guess at what the author means. They are counted apart.

An author's reading is one good hearing, not the only one. A passage missed is a place to look at, not proof of a fault.

## How far the scores can be trusted

Scores written from the printed examples are checked against at least one independent source: the notes read once more from the page by someone who sees neither our score nor the name of the piece, a published digital score, or the noteheads taken from the PDF where the book's examples are stored there as drawings and not as pictures. A program compares them note by note, and each difference that could affect the harmony is settled at the page. The book's print decides, since that is what the author analyzed. An evident misprint is not followed.

A passage with `score_unconfirmed` has notes that no such source confirms. `report.py --confirmed` gives the figures without these passages. A published score whose licence keeps it out of the repository may still be used to compare with.

## Whether the reasons are the same

The table of reasons goes by the names of harmo's rules, so it is **only a rough sign**. A rule counts only where it sets the author's reading apart from its rivals, or names a note that the author points to. Much of what harmo weighs shows in its explanation but in no rule's name, and there the table says that it cannot tell. To find out, let someone read:

```sh
uv run tools/expert_passages/reasons.py --sheet --count 20      # pages with the notes, the author's reasons and harmo's
uv run tools/expert_passages/reasons.py --read ANSWERS.yaml     # put the reader's answers into the run
```

A new run with the same binary replaces the old one, so the answers must then be read in again.

## Who may open the part kept aside

**Nobody who works on the engine, person or agent.** Once its passages are known, they can no longer show whether harmo does well on music that nobody had in mind. Run it with `--set aside`, which prints totals only and leaves out every group with fewer than 5 passages.

An **auditor**, who checks the set or the tool and doesn't change the engine, may use `--set aside --reveal`. It asks for the reason, and writes it with the date to `aside-opened.log`, which is kept in git. Nothing revealed is saved unless `--out` is given.

## How the set was divided

A **pattern** is a kind of situation in the notes and what decides how it is heard, such as a new key that begins at a chord common to both keys, just before the new dominant. `patterns.yaml` describes each one, and every passage names its own. Two passages show the same pattern where someone who had understood one from its author's explanation could reach the other author's reading by the same reasoning.

**The rule:** a passage is kept aside only where an open one shows the same pattern. The only example of a pattern stays open, since it is all we have to learn the pattern from.

1. `split.py` first divided the passages by piece. Those on the benchmark's test pieces went aside, and so did half of those on pieces not worked on before. The rest stayed open, marked `seen_before: true`.
2. `open_only_examples.py` then opened every passage without an open one of the same pattern. Some of them are on pieces of the benchmark's test split and are marked `test_piece: true`. Study only the passage there, not the rest of the piece.
3. `add.py` adds passages collected later by the same rule: a passage goes aside where an open one shows its pattern and its piece is new to us.

**Where a pattern has only one passage,** the set can't tell by itself whether harmo has learned the pattern or was fitted to the example. Change the passage: put it in another key or texture, and the reading should stay; take away what the author says decides, and the reading should go. Or find other places in the corpus where the new rule acts, and have them judged blind.
