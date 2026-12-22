//! A grid of stored (x, y) positions, moved by the eight orientations as the spec describes them.

/// One position: the stored (x, y) that shows here.
pub(super) type Cell = (usize, usize);

/// A grid of cells, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Grid {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl Grid {
    /// The stored grid: each cell holds its own (x, y).
    pub(super) fn stored(width: usize, height: usize) -> Self {
        let cells = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .collect();
        Self {
            width,
            height,
            cells,
        }
    }

    /// A grid from cells listed row by row.
    pub(super) fn from_cells(width: usize, height: usize, cells: Vec<Cell>) -> Self {
        Self {
            width,
            height,
            cells,
        }
    }

    /// Width in cells.
    pub(super) const fn width(&self) -> usize {
        self.width
    }

    /// Height in cells.
    pub(super) const fn height(&self) -> usize {
        self.height
    }

    /// The cell at (x, y).
    pub(super) fn at(&self, x: usize, y: usize) -> Cell {
        self.cells[y * self.width + x]
    }

    /// Each display cell (x, y) takes the cell that `pick` names, in a grid of the given size.
    fn map(&self, width: usize, height: usize, pick: impl Fn(usize, usize) -> Cell + Copy) -> Self {
        let cells = (0..height)
            .flat_map(|y| (0..width).map(move |x| pick(x, y)))
            .map(|(x, y)| self.at(x, y))
            .collect();
        Self {
            width,
            height,
            cells,
        }
    }

    /// Mirrored left to right.
    pub(super) fn flip_h(&self) -> Self {
        let right = self.width - 1;
        self.map(self.width, self.height, |x, y| (right - x, y))
    }

    /// Mirrored top to bottom.
    pub(super) fn flip_v(&self) -> Self {
        let bottom = self.height - 1;
        self.map(self.width, self.height, |x, y| (x, bottom - y))
    }

    /// Turned half a revolution.
    pub(super) fn rot_180(&self) -> Self {
        self.flip_h().flip_v()
    }

    /// Reflected across the main diagonal: width and height swap.
    pub(super) fn transpose(&self) -> Self {
        self.map(self.height, self.width, |x, y| (y, x))
    }

    /// Turned a quarter revolution clockwise: width and height swap.
    pub(super) fn rot_cw(&self) -> Self {
        let bottom = self.height - 1;
        self.map(self.height, self.width, |x, y| (y, bottom - x))
    }

    /// Turned a quarter revolution counter-clockwise: width and height swap.
    pub(super) fn rot_ccw(&self) -> Self {
        let right = self.width - 1;
        self.map(self.height, self.width, |x, y| (right - y, x))
    }
}
