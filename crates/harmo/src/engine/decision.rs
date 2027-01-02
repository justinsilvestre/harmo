//! Decisions that carry their reasons. A step that lets readings go on or leaves them out gives, for each, a reason
//! either way (`Decided::each`), and hands on what it kept as a `Kept`, which nothing else can make. So a step that
//! takes a `Kept` can't be given a list from which something was left out without a reason, and the trace
//! (`account`) can only repeat the reasons the decisions gave.

/// Why a step kept a reading or left it out.
pub trait Reason {
    /// The name of the rule that decided, the same wherever it decides.
    fn rule(&self) -> &'static str;
}

/// The items a step kept, in the order it was given them, each with the reason.
#[derive(Clone, Debug)]
pub struct Kept<T, K> {
    items: Vec<(T, K)>,
}

impl<T, K> Kept<T, K> {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &(T, K)> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn as_slice(&self) -> &[(T, K)] {
        &self.items
    }

    /// The items as a slice, whose order may change but none of which can leave.
    pub fn as_mut_slice(&mut self) -> &mut [(T, K)] {
        &mut self.items
    }

    pub fn into_items(self) -> Vec<(T, K)> {
        self.items
    }

    /// Decides each item again: one that `decide` keeps is kept for the reason before and the reason it gives. Where it
    /// would keep nothing, the step is set aside, and keeps every item for the reason `set_aside`, if one is given.
    pub fn then<L: Clone, D>(
        self,
        mut decide: impl FnMut(&T) -> Result<L, D>,
        set_aside: Option<L>,
    ) -> Decided<T, (K, L), D> {
        let decisions: Vec<Result<L, D>> = self.items.iter().map(|(item, _)| decide(item)).collect();
        let set_aside = set_aside.filter(|_| !decisions.iter().any(Result::is_ok));
        let mut kept = Vec::with_capacity(decisions.len());
        let mut left_out = Vec::new();
        for ((item, before), decision) in self.items.into_iter().zip(decisions) {
            match (decision, &set_aside) {
                (Ok(why), _) => kept.push((item, (before, why))),
                (Err(_), Some(why)) => kept.push((item, (before, why.clone()))),
                (Err(why), None) => left_out.push((item, why)),
            }
        }
        Decided { kept: Kept { items: kept }, left_out }
    }

    /// Lets in another item, with the reason.
    pub fn add(&mut self, item: T, why: K) {
        self.items.push((item, why));
    }

    /// Adds to each item's reason the reasons that earlier steps gave for it, as `f` does.
    pub fn with_reasons<L>(self, f: impl Fn(&T, K) -> L) -> Kept<T, L> {
        let with = |(item, why)| {
            let why = f(&item, why);
            (item, why)
        };
        Kept { items: self.items.into_iter().map(with).collect() }
    }

    /// Replaces each item with what `f` makes of it, which is kept for the same reason.
    pub fn map<U>(self, mut f: impl FnMut(T) -> U) -> Kept<U, K> {
        Kept { items: self.items.into_iter().map(|(item, why)| (f(item), why)).collect() }
    }

    /// Gives back the room that the items don't take.
    pub fn shrink_to_fit(&mut self) {
        self.items.shrink_to_fit();
    }

    /// The items for which `f` gives something, each kept for its own reason. For items that take part in a decision only to
    /// compare the others with, not for leaving any out: that needs a reason (`then`).
    pub fn filter_map<U>(self, mut f: impl FnMut(T) -> Option<U>) -> Kept<U, K> {
        Kept { items: self.items.into_iter().filter_map(|(item, why)| Some((f(item)?, why))).collect() }
    }
}

/// What a step decided for each of its items.
#[derive(Clone, Debug)]
pub struct Decided<T, K, D> {
    pub kept: Kept<T, K>,
    /// The items left out, in the order given, each with the reason.
    pub left_out: Vec<(T, D)>,
}

impl<T, K, D> Decided<T, K, D> {
    /// Decides each item: `Ok` keeps it and `Err` leaves it out.
    pub fn each(items: impl IntoIterator<Item = T>, mut decide: impl FnMut(&T) -> Result<K, D>) -> Self {
        let items = items.into_iter();
        let count = items.size_hint().0;
        let mut kept = Vec::with_capacity(count);
        let mut left_out = Vec::new();
        for item in items {
            match decide(&item) {
                Ok(why) => kept.push((item, why)),
                Err(why) => {
                    if left_out.is_empty() {
                        left_out.reserve_exact(count - kept.len().min(count));
                    }
                    left_out.push((item, why));
                }
            }
        }
        Decided { kept: Kept { items: kept }, left_out }
    }

    /// Where the step would keep nothing, keeps those of the items left out for which `keep` gives a reason.
    pub fn or_else_keep(self, mut keep: impl FnMut(&T, &D) -> Option<K>) -> Self {
        if !self.kept.is_empty() {
            return self;
        }
        let (mut kept, mut left_out) = (Vec::new(), Vec::new());
        for (item, why) in self.left_out {
            match keep(&item, &why) {
                Some(instead) => kept.push((item, instead)),
                None => left_out.push((item, why)),
            }
        }
        Decided { kept: Kept { items: kept }, left_out }
    }
}

/// Gives `why` where a test fails. Each test of a step reports through this, so that the tests can switch off the one
/// rule that a trace names and see whether the reading then goes on.
pub fn fails<D: Reason>(failed: bool, why: impl FnOnce() -> D) -> Result<(), D> {
    if !failed {
        return Ok(());
    }
    let why = why();
    #[cfg(test)]
    if switch::is_off(why.rule()) {
        return Ok(());
    }
    Err(why)
}

/// Gives `why` where a test found one.
pub fn stops<D: Reason>(why: Option<D>) -> Result<(), D> {
    why.map_or(Ok(()), |why| fails(true, || why))
}

/// Why a step lets something in, for a test that must find one.
pub trait Passed {
    /// Stands for the reason where a unit test has switched off the test that found none.
    #[cfg(test)]
    const SWITCHED_OFF: Self;
}

/// Gives the reason found for letting something in, or `why` it is kept out where none was found.
pub fn found<K: Passed, D: Reason>(found: Option<K>, why: impl FnOnce() -> D) -> Result<K, D> {
    if let Some(let_in) = found {
        return Ok(let_in);
    }
    let why = why();
    #[cfg(test)]
    if switch::is_off(why.rule()) {
        return Ok(K::SWITCHED_OFF);
    }
    Err(why)
}

/// Gives what a test found, as `found` does, where the test itself says why it found nothing.
pub fn found_or<K: Passed, D: Reason>(tested: Result<K, D>) -> Result<K, D> {
    tested.or_else(|why| found(None, || why))
}

/// Switches one rule off, for the unit tests of this crate only.
#[cfg(test)]
pub mod switch {
    use std::cell::Cell;

    thread_local! {
        static OFF: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    pub fn is_off(rule: &'static str) -> bool {
        OFF.get() == Some(rule)
    }

    /// Runs `f` on this thread with the rule named switched off.
    pub fn without<T>(rule: &'static str, f: impl FnOnce() -> T) -> T {
        struct Restore(Option<&'static str>);
        impl Drop for Restore {
            fn drop(&mut self) {
                OFF.set(self.0);
            }
        }
        let _restore = Restore(OFF.replace(Some(rule)));
        f()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Odd;

    impl Reason for Odd {
        fn rule(&self) -> &'static str {
            "odd"
        }
    }

    fn evens(items: &[i32]) -> Decided<i32, (), Odd> {
        Decided::each(items.iter().copied(), |n| fails(n % 2 == 1, || Odd))
    }

    #[test]
    fn a_step_keeps_the_items_that_pass() {
        assert_eq!(evens(&[1, 2, 3, 4]).kept.into_items(), [(2, ()), (4, ())]);
    }

    #[test]
    fn a_step_gives_a_reason_for_each_item_it_leaves_out() {
        assert_eq!(evens(&[1, 2, 3]).left_out, [(1, Odd), (3, Odd)]);
    }

    #[test]
    fn a_later_step_adds_its_reason_to_the_one_before() {
        let above_two = evens(&[2, 4]).kept.then(|&n| fails(n <= 2, || Odd), None);
        assert_eq!((above_two.kept.into_items(), above_two.left_out), (vec![(4, ((), ()))], vec![(2, Odd)]));
    }

    #[test]
    fn a_later_step_that_would_keep_nothing_is_set_aside() {
        let above_four = evens(&[2, 4]).kept.then(|_| Err::<i32, _>(Odd), Some(7));
        assert_eq!(above_four.kept.into_items(), [(2, ((), 7)), (4, ((), 7))]);
    }

    #[test]
    fn a_step_that_would_keep_nothing_may_keep_some() {
        let decided = evens(&[1, 3, 5]).or_else_keep(|&n, _| (n > 1).then_some(()));
        assert_eq!(decided.kept.into_items(), [(3, ()), (5, ())]);
    }

    #[test]
    fn a_rule_switched_off_leaves_nothing_out() {
        assert!(switch::without("odd", || evens(&[1, 3])).left_out.is_empty());
    }
}
