# Improving the engine

The engine is improved by repeating four steps. The engine and the ways of measuring it both change as the work goes on, so this page describes only the method. [commands.md](commands.md) and [measures.md](measures.md) describe the present tools and measures.

1. **Find where the analysis falls short.** Use the measures to find where the engine differs most from the experts, or behaves least like a listener. Compare its results with the goal of the work, not only with the engine's previous version.
2. **Find the cause.** Read those places beside the expert analyses and work out what causes the difference. The cause can be anywhere: in a rule, in the search, in what the model can represent, in how readings are offered, or in the expert labels themselves. Errors in the labels are corrected in the corpus, not in the engine.
   - **Find the step where the reasoning goes wrong.** Follow the engine's reasoning about the expert's reading (`harmo table SCORE M.B` names the step at which it was ruled out, and `harmo explain SCORE M.B --reading "…" --trace` shows the reasoning up to there). Separately, without seeing the trace, reconstruct from the sources the reasoning an analyst would follow, citing pages, and have it checked. Then compare the two. A step is skipped only with the agreement of whoever directs the work.
   - **Look at the places, not only the figures.** Form hypotheses by reading the places as a musician and as a listener would, including some places chosen at random. Then test the hypotheses with the measures. The viewer (`harmo view --expert`) shows the engine's analysis under the score beside the experts'.
3. **Change the engine.** As long as fixing common kinds of error clearly improves the results, start with those that account for the largest part of the errors across the whole set. When it no longer does, choose a few passages at random and study each one until you know why the engine reads it differently from the experts. Correct the step that went wrong, check that the engine now reads the passage well, and then measure the change on all the music. Make one change at a time, each on its own branch, so that its effect can be measured. Test an idea in a quick way before building it: the output of an earlier run is often enough to estimate whether it would help. A rule that only removes readings rarely passes the checks by itself, so combine it with a change that brings back the good readings that are lost. Cite the source of each rule with pages. The code that applies the rule must also report the result and the reason, so that `harmo explain` can show them.
4. **Evaluate the change.** Compare a run of the branch with a saved run of main, by the measures it aims to improve and by the [current checks](measures.md#keeping-a-change), and judge it on a [sample of the places where it acts](measures.md#samples-of-a-change). If the change makes something worse, follow [the rule below](#when-a-change-makes-something-worse). When a check no longer suits the kind of change being made, revise the check and say so openly. Only accepted changes go into main. Record rejected trials as commits whose message begins "Rejected:", because we also learn something about the model from a negative result.

**When there is little progress,** improve the tools until you can see from the places why the engine goes wrong, and review the method: look at the gain per round and the places still missed, and decide what to work on next.

Use `tune` to find faults and to tune the engine. Use `test` only to report results, by regenerating RESULTS.md with `harmo results`.

## When a change makes something worse

If a change makes something worse, fix the cause first, unless it's a separate fault that we understand and have put on our list to fix.

- **A separate fault** is one in another part of the engine, where the change itself is correct. Report it with examples, and fix it before building anything that depends on it. If that doesn't undo the loss, reconsider the change.
- **If the cause can't be found or fixed** but the gain is large, the project's owner decides whether to keep the change.
