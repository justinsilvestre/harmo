//! The order in which the search takes the histories proposed at a slice, merges them
//! and stores their pasts (`Config::listener_order`, a test hook, no setting). The order carries no preference and decides nothing
//! (docs/design/listener-state.md, "What the model leaves unranked"): the tests run the search with the order
//! reversed or shuffled and find the same states held and the same readings offered.

/// An order of the histories at a slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// The order proposed.
    #[default]
    Proposed,
    /// The order proposed, reversed.
    Reversed,
    /// The order proposed, shuffled by the seed given and the slice.
    Shuffled(u64),
}

impl Order {
    /// Puts the items in this order, at the slice given.
    pub fn apply<T>(self, items: &mut [T], slice: usize) {
        match self {
            Order::Proposed => {}
            Order::Reversed => items.reverse(),
            Order::Shuffled(seed) => {
                let mut state =
                    seed ^ (slice as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ items.len() as u64;
                for i in (1..items.len()).rev() {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    items.swap(i, (state % (i as u64 + 1)) as usize);
                }
            }
        }
    }
}
