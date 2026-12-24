# Improving the engine

The engine is improved by repeating four steps. The engine and the ways of measuring it both change as the work goes on, so this describes only the method. [commands.md](commands.md) and [measures.md](measures.md) describe the tools and measures as they stand.

1. **Find where the analysis falls short.** Use the measures to find where the engine differs most from the experts, or behaves least like a listener. Measure against the goal the work is aiming for, not only against the engine's previous version.
2. **Find the cause.** Read those places beside the expert analyses and work out what causes the difference. The cause can lie anywhere: in a rule, in the search, in what the model can represent, in how readings are offered, or in the expert labels themselves. Errors in the labels are corrected in the corpus, not in the engine.
   - **Find the step where the reasoning goes wrong.** Trace the engine's reasoning to the expert's reading (`harmo explain SCORE M.B --reading "…" --trace`). Separately, without seeing the trace, reconstruct from the sources the reasoning an analyst would follow, citing pages, and have it checked. Then compare the two. A step is skipped only with the agreement of whoever directs the work.
   - **Look at the places, not only the figures.** Hypotheses come from what the places show, read as a musician and as a listener, including some places chosen at random; the measures then test them. The viewer (`harmo view --expert`) shows the engine's analysis under the score beside the experts'.
3. **Change the engine.** Fix first the causes behind the largest share of the shortfall across the whole set. Make one change at a time, each on its own branch, so that its effect can be measured. Test an idea cheaply before building it: the output of an earlier run is often enough to estimate whether it would help. A rule that only removes readings rarely passes alone, so pair it with a change that recovers the good readings it loses. Each rule cites its source with pages and reports what it decided from the same code that decides, so that `harmo explain` shows it.
4. **Evaluate the change.** Compare a run of the branch with a saved run of main, by the measures it aims to improve and by the [current checks](measures.md#keeping-a-change), and judge it on a [sample of the places where it acts](measures.md#samples-of-a-change). We don't set a number for how much gain makes up for a loss, because a number can't say why something got worse.
   - **The rule:** if a change makes something worse, we fix the cause first, unless it's a separate fault that we understand and have put on our list to fix.
   - **Finding the cause:** look at the places that got worse, and trace the step responsible. If the cause lies in the change, or can't be found, the change isn't merged until that is put right.
   - **A separate fault:** sometimes the change does its own job correctly, and things get worse only because of a fault in another part of the engine. Then the change may be merged first. Report the fault, with examples, to whoever directs the work, who keeps the list. It is fixed before anything that depends on it is built. If fixing it doesn't undo the loss, the change is reconsidered.
   - **Cases that don't fit,** such as a large gain with a loss whose cause can't be found or fixed, go to whoever directs the work.

   When a check stops suiting the kind of change being made, revise it openly. Main holds the changes that have been accepted. Record rejected trials as commits whose message begins "Rejected:", since a negative result is also a finding about the model.

**When progress stalls,** improve the tools until the places show why the engine goes wrong, and review the method: from the gain per round and the places still missed, decide where to aim next.

Find faults and tune on `tune`. Use `test` only to report results, by regenerating RESULTS.md with `harmo results`.
