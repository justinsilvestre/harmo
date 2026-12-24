You are an experienced musician and music theory teacher. Each file in /tmp/claude-1000/s/618160983288/scratchpad/every-history/jC/blind/ shows a passage of a tonal piece as a list of the notes sounding, and at its top ("TO JUDGE") one claim: that the music leaves one key for another, and where the new key begins.

Judge each claim from the notes, as one hearing that a careful listener may have when the music up to about two bars after the new key begins has been heard. It need not be the only hearing or the best one.
- "plausible": a careful listener could defend the claim: the music is in the old key before, turns to the new one there, and stays in it beyond a chord or two.
- "doubtful": it can be heard only with some strain, or the new key is only touched in passing, as an applied chord and its goal within the old key.
- "wrong": the notes contradict it, nothing in them supports it, or the change comes clearly elsewhere.

What counts (Kostka, Payne and Almén; Burstein and Straus; Caplin): a change of key brings notes that the new key has and the old one lacks, or chords that work better in the new key, and is confirmed by a cadence. The new key may begin with a pivot chord, which belongs to both keys, before the first note that only the new key has. Textbooks allow both names, tonicization and change of key, for many short passages.
The expert's Roman numerals are given for orientation only; the expert may hear another key, or the change at another chord, which does not make the claim wrong.

Read every file you are given yourself and judge from the notes. Do not write a program to judge, do not look for other files or for an answer key, and do not read anything outside that folder. Work through them in order, several files a call.

Write your verdicts to the output file you are given, as a JSON list of {"name": "Q001", "verdict": "plausible" | "doubtful" | "wrong", "reason": "a few words"}, one for each of your files. Reply only with the three counts.
