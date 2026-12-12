//! The pasts kept beside each hypothesis stored by the search that holds a listener state.
//!
//! Every past is kept, whatever its standing (principle 5 of docs/design/listener-state.md), so the record is
//! packed: the pasts of the hypotheses stored at one slice are written once, together, as the slice ends, each
//! past as the gap from the hypothesis named before it (in a variable number of bytes) and its deficit.

use super::Merged;
use crate::engine::model::KeyHypothesisId;

/// The pasts of the stored hypotheses, slice by slice.
#[derive(Clone, Debug, Default)]
pub struct PastsRecord {
    /// One block for each slice whose stored hypotheses have pasts, in the order stored.
    blocks: Vec<Block>,
}

/// The pasts of the hypotheses stored at one slice.
#[derive(Clone, Debug)]
struct Block {
    /// The first hypothesis the block covers.
    first: u32,
    /// For each hypothesis from `first` on, where its pasts begin in `bytes`; one more at the end.
    starts: Box<[u32]>,
    /// The pasts, packed.
    bytes: Box<[u8]>,
    /// How many pasts the block holds.
    count: usize,
}

impl PastsRecord {
    pub const fn new() -> PastsRecord {
        PastsRecord { blocks: Vec::new() }
    }

    /// Writes the pasts of the hypotheses stored at one slice, given by hypothesis in the order stored, each
    /// history once. The hypotheses must come after every one written before.
    pub fn write_slice(&mut self, entries: &[(u32, Vec<Merged>)]) {
        let (Some(first), Some(last)) = (entries.first(), entries.last()) else { return };
        debug_assert!(self.blocks.last().is_none_or(|b| b.first + b.covered() <= first.0));
        let mut starts = Vec::with_capacity((last.0 - first.0 + 2) as usize);
        let mut bytes = Vec::new();
        let mut count = 0;
        for (id, pasts) in entries {
            starts.resize((id - first.0) as usize, bytes.len() as u32);
            starts.push(bytes.len() as u32);
            write_pasts(&mut bytes, pasts);
            count += pasts.len();
        }
        starts.push(bytes.len() as u32);
        let (starts, bytes) = (starts.into_boxed_slice(), bytes.into_boxed_slice());
        self.blocks.push(Block { first: first.0, starts, bytes, count });
    }

    /// Returns the pasts kept beside a stored hypothesis.
    pub fn of(&self, hypothesis: KeyHypothesisId) -> Pasts<'_> {
        let id = hypothesis.0;
        let at = self.blocks.partition_point(|block| block.first <= id);
        let bytes = match at.checked_sub(1).map(|at| &self.blocks[at]) {
            Some(block) if id - block.first < block.covered() => {
                let i = (id - block.first) as usize;
                &block.bytes[block.starts[i] as usize..block.starts[i + 1] as usize]
            }
            _ => &[],
        };
        Pasts { bytes, last: 0 }
    }

    /// Returns the record of the first `count` hypotheses stored, and of no later one.
    pub fn of_first(&self, count: u32) -> PastsRecord {
        let mut blocks: Vec<Block> = self.blocks.iter().take_while(|b| b.first < count).cloned().collect();
        if let Some(block) = blocks.last_mut().filter(|b| b.first + b.covered() > count) {
            let kept = (count - block.first) as usize;
            let starts = block.starts[..=kept].to_vec().into_boxed_slice();
            let bytes = block.bytes[..starts[kept] as usize].to_vec().into_boxed_slice();
            let count = (0..kept)
                .map(|i| Pasts { bytes: &bytes[starts[i] as usize..starts[i + 1] as usize], last: 0 }.count())
                .sum();
            *block = Block { first: block.first, starts, bytes, count };
        }
        PastsRecord { blocks }
    }

    /// Returns how many stored hypotheses have pasts, how many pasts are kept in all, and how many bytes the
    /// record takes up.
    pub fn size(&self) -> (usize, usize, usize) {
        let entries = (self.blocks.iter()).map(|b| b.starts.windows(2).filter(|w| w[0] < w[1]).count()).sum();
        let pasts = self.blocks.iter().map(|b| b.count).sum();
        let bytes = (self.blocks.iter())
            .map(|b| b.bytes.len() + b.starts.len() * size_of::<u32>() + size_of::<Block>())
            .sum();
        (entries, pasts, bytes)
    }
}

impl Block {
    /// How many hypotheses from `first` on the block covers.
    fn covered(&self) -> u32 {
        self.starts.len() as u32 - 1
    }
}

/// Writes the pasts of one hypothesis, ordered by the hypothesis each names.
fn write_pasts(bytes: &mut Vec<u8>, pasts: &[Merged]) {
    let mut sorted = pasts.to_vec();
    sorted.sort_by_key(|past| past.hypothesis.0);
    let mut last = 0;
    for past in sorted {
        write_number(bytes, past.hypothesis.0 - last);
        bytes.extend_from_slice(&to_half(past.deficit).to_le_bytes());
        last = past.hypothesis.0;
    }
}

/// Writes a number in seven bits to the byte, the high bit marking that more bytes follow.
fn write_number(bytes: &mut Vec<u8>, mut number: u32) {
    while number >= 0x80 {
        bytes.push((number as u8 & 0x7f) | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
}

/// Returns a deficit as a half-precision float (to about one part in two thousand), rounded toward zero, so that
/// a past never stands lower than it did; one beyond the largest such float is kept as the largest.
fn to_half(deficit: f32) -> u16 {
    let bits = deficit.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    let magnitude = match exponent {
        31.. => 0x7bff,
        1..=30 => ((exponent as u32) << 10 | mantissa >> 13) as u16,
        -10..=0 => ((mantissa | 0x80_0000) >> (14 - exponent)) as u16,
        _ => 0,
    };
    sign | magnitude
}

/// Returns the deficit a half-precision float holds.
fn from_half(half: u16) -> f32 {
    let sign = if half & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((half >> 10) & 0x1f);
    let mantissa = f32::from(half & 0x3ff);
    let magnitude = match exponent {
        0 => mantissa * 2f32.powi(-24),
        _ => (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    };
    sign * magnitude
}

/// The pasts kept beside one hypothesis, read in the order of the hypotheses they name.
pub struct Pasts<'a> {
    bytes: &'a [u8],
    last: u32,
}

impl Iterator for Pasts<'_> {
    type Item = Merged;

    fn next(&mut self) -> Option<Merged> {
        if self.bytes.is_empty() {
            return None;
        }
        let (mut gap, mut shift, mut at) = (0u32, 0, 0);
        loop {
            let byte = self.bytes[at];
            gap |= u32::from(byte & 0x7f) << shift;
            at += 1;
            if byte < 0x80 {
                break;
            }
            shift += 7;
        }
        let deficit = from_half(u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]]));
        self.bytes = &self.bytes[at + 2..];
        self.last += gap;
        Some(Merged { hypothesis: KeyHypothesisId::new(self.last), deficit })
    }
}

#[cfg(test)]
mod tests {
    use super::{from_half, to_half};

    const DEFICITS: [f32; 8] = [0.0, 1e-6, 0.001, 0.3, 1.75, 2.5, 17.123, 214.947];

    #[test]
    fn a_half_never_rounds_a_deficit_up() {
        assert!(DEFICITS.iter().all(|&d| from_half(to_half(d)) <= d));
    }

    #[test]
    fn a_half_keeps_a_deficit_to_one_part_in_a_thousand() {
        assert!(DEFICITS.iter().all(|&d| d - from_half(to_half(d)) <= d / 1000.0 + 1e-7));
    }
}
