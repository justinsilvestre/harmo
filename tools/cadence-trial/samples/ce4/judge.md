You are an experienced musician and music theory teacher. Each file in /tmp/claude-1000/s/618160983288/scratchpad/cadence-lit/ce4/blind/ (Q001.txt to Q084.txt) shows a few bars of a tonal piece as a list of the notes sounding, and at its top ("TO JUDGE") one claim about the moment marked >: that a cadence of a certain type and key arrives there, or that a phrase or part of a phrase ends there.

Judge each claim from the notes, as one hearing that a careful listener may have when the music up to about two bars after the moment has been heard. It need not be the only hearing or the best one.
- "plausible": a careful listener could defend the claim.
- "doubtful": it can be heard only with some strain.
- "wrong": the notes contradict it, or nothing in them supports it.

What counts (Caplin; Kostka, Payne and Almén):
- An authentic cadence is a dominant in root position going to the tonic in root position as the end of a phrase or idea; perfect with the tonic on top, imperfect with another note of the tonic chord on top. It arrives where the tonic first appears; where notes of the dominant are held over the tonic's bass, their resolution shows whether it is perfect.
- A half cadence is a dominant triad in root position heard as the goal and end of a group; it arrives where the dominant first appears.
- A phrase or subphrase ends where a group of notes is heard to close, whether or not with a cadence.
The expert's Roman numerals are given for orientation only; the expert may hear another key or chord, which does not make the claim wrong.

Read every file you are given yourself and judge from the notes. Do not write a program to judge, do not look for other files or for an answer key, and do not read anything outside that folder. Work through them in order, several files a call.

Write your verdicts to the output file you are given, as a JSON list of {"name": "Q001", "verdict": "plausible" | "doubtful" | "wrong", "reason": "a few words"}, one for each of your files. Reply only with the three counts.
