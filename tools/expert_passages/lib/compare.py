"""Tells which passages one run reaches and another does not."""

from lib.totals import passage_status

ORDER = ["no name", "missed", "partly", "reached"]


def compare(before, after):
    """Returns the lines that say what changed from one run to another."""
    if before["set"] != after["set"]:
        raise ValueError(f"one run is of the {before['set']} set, the other of the {after['set']} set")
    lines = ["Compared with the other run", *_shares(before, after)]
    if "passages" not in before or "passages" not in after:
        return "\n".join(lines)
    then, now = (_statuses(run) for run in (before, after))
    both = sorted(then.keys() & now.keys())
    changed = [(name, then[name], now[name]) for name in both if then[name] != now[name]]
    gained = [change for change in changed if ORDER.index(change[2]) > ORDER.index(change[1])]
    lost = [change for change in changed if change not in gained]
    for title, changes in (("Gained", gained), ("Lost", lost)):
        lines += [
            f"  {title}: {len(changes)}",
            *(f"    {name}: {old}, now {new}" for name, old, new in changes),
        ]
    alone = len(then.keys() ^ now.keys())
    return "\n".join([*lines, *([f"  In one of the runs only: {alone}"] if alone else [])])


def _shares(before, after):
    def counts(run):
        found = run["totals"]["all"]
        return (
            found["passages"]["reached"],
            found["passages"]["all"],
            found["moments"]["first"],
            found["moments"]["all"],
        )

    old, new = counts(before), counts(after)
    return [
        f"  passages reached: {old[0]} of {old[1]}, now {new[0]} of {new[1]}",
        f"  moments first:    {old[2]} of {old[3]}, now {new[2]} of {new[3]}",
    ]


def _statuses(run):
    return {passage["id"]: passage_status(passage) for passage in run["passages"] if "error" not in passage}
