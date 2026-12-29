"""Keeps a passage aside only where an open one teaches the same, so that no pattern is known only to the part aside."""


def both_ways(twins):
    """Returns the twins of each passage, where one passage names the other or is named by it."""
    found = {name: set(others) for name, others in twins.items()}
    for name, others in twins.items():
        for other in others:
            found.setdefault(other, set()).add(name)
    return found


def to_open(groups, twins, lasts=()):
    """Returns the groups to open, until every passage left aside has an open twin for each thing it teaches.

    `groups` are the passages aside, those on one piece together. `twins` gives, for each passage, a set of twins for each
    thing it teaches. At every step the group goes that helps most passages, those in `lasts` only where others help no
    more."""
    left, opened = list(groups), []
    while without := _without_open_twin(left, twins):

        def help_of(group):
            others = [other for other in left if other is not group]
            return len(without) - len(_without_open_twin(others, twins))

        best = max(left, key=lambda group: (help_of(group), group not in lasts, sorted(group)))
        left.remove(best)
        opened.append(best)
    return opened


def _without_open_twin(groups, twins):
    aside = {name for group in groups for name in group}
    return {name for name in aside if any(not (others - aside) for others in twins[name])}
