//! Stacking overlapping blocks in rows, and finding a character's absences. Pure.

use super::model::{Block, ROWS};

/// Puts each block in the first of [`ROWS`] rows free at its start; when none is, in the
/// row that frees first.
pub fn stack(blocks: &mut [Block]) {
    let mut ends = [f64::NEG_INFINITY; ROWS];
    for block in blocks {
        let free = ends.iter().position(|end| *end <= block.start);
        let row = free.unwrap_or_else(|| {
            let soonest = ends.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1));
            soonest.map_or(0, |(row, _)| row)
        });
        block.row = row;
        if let Some(end) = ends.get_mut(row) {
            *end = end.max(block.end);
        }
    }
}

/// The absences between `mine` (in story order): from the block reaching furthest so far
/// to the next block starting after it.
pub fn gaps(blocks: &[Block], mine: &[usize]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut reach: Option<(f64, usize)> = None;
    for &n in mine {
        let Some(block) = blocks.get(n) else { continue };
        if let Some((end, from)) = reach
            && block.start > end
        {
            found.push((from, n));
        }
        if reach.is_none_or(|(end, _)| block.end > end) {
            reach = Some((block.end, n));
        }
    }
    found
}
