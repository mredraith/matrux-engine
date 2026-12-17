// Matrux Engine - Spatial Foundation
//
// This module provides the initial rectangular board implementation.
// It deliberately contains no gameplay, rendering, or piece-specific logic.

mod board;
mod geometry;

pub use board::Board;
pub use geometry::Geometry;

mod rectangular;

pub use rectangular::{RectangularGeometry, RectangularOffset, RectangularRotation};

/// A position in a two-dimensional rectangular coordinate system.
///
/// The origin (0, 0) is the top-left corner.
/// X increases to the right; Y increases downward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

impl Position {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// The dimensions of a rectangular board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardSize {
    width: usize,
    height: usize,
}

impl BoardSize {
    /// Creates a board size.
    ///
    /// Both dimensions must be greater than zero, fit the coordinate range
    /// supported by `Position`, and have a cell count that fits in `usize`.
    pub fn new(width: usize, height: usize) -> Result<Self, BoardError> {
        if width == 0 || height == 0 {
            return Err(BoardError::ZeroDimension);
        }

        let max_dimension = i32::MAX as usize + 1;

        if width > max_dimension || height > max_dimension {
            return Err(BoardError::DimensionExceedsCoordinateRange);
        }

        width
            .checked_mul(height)
            .ok_or(BoardError::CellCountOverflow)?;

        Ok(Self { width, height })
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }
}

/// Represents the state of one board cell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cell {
    occupied: bool,
    tag: Option<String>,
}

impl Cell {
    pub const fn is_occupied(&self) -> bool {
        self.occupied
    }

    /// Returns the optional opaque identifier associated with this cell.
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }
}

/// Errors that can occur when creating or accessing a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardError {
    ZeroDimension,
    OutOfBounds { position: Position, size: BoardSize },
    DimensionExceedsCoordinateRange,
    CellCountOverflow,
    AllocationFailed,
}

impl std::fmt::Display for BoardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoardError::ZeroDimension => {
                write!(f, "Board dimensions must be greater than zero")
            }
            BoardError::OutOfBounds { position, size } => {
                write!(
                    f,
                    "Position ({}, {}) is outside the board ({} x {})",
                    position.x,
                    position.y,
                    size.width(),
                    size.height()
                )
            }
            BoardError::DimensionExceedsCoordinateRange => {
                write!(f, "Board dimensions exceed the supported coordinate range")
            }
            BoardError::CellCountOverflow => {
                write!(f, "Board cell count exceeds the supported allocation size")
            }
            BoardError::AllocationFailed => {
                write!(f, "Unable to allocate memory for the board")
            }
        }
    }
}

impl std::error::Error for BoardError {}

/// A rectangular board containing individually addressable cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RectangularBoard {
    size: BoardSize,
    cells: Vec<Cell>,
}

impl RectangularBoard {
    /// Creates an empty rectangular board.
    ///
    /// Returns an error if the cell count cannot be represented or
    /// the required memory cannot be reserved.
    pub fn new(size: BoardSize) -> Result<Self, BoardError> {
        let cell_count = size
            .width
            .checked_mul(size.height)
            .ok_or(BoardError::CellCountOverflow)?;

        let mut cells = Vec::new();

        cells
            .try_reserve_exact(cell_count)
            .map_err(|_| BoardError::AllocationFailed)?;

        cells.resize(cell_count, Cell::default());

        Ok(Self { size, cells })
    }

    pub const fn size(&self) -> BoardSize {
        self.size
    }

    /// Returns the total number of cells.
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Returns whether every cell on the board is empty.
    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(|cell| !cell.is_occupied())
    }

    /// Returns whether a position is inside the board.
    pub fn contains(&self, position: Position) -> bool {
        position.x >= 0
            && position.y >= 0
            && (position.x as usize) < self.size.width
            && (position.y as usize) < self.size.height
    }

    /// Clears every completely occupied row.
    ///
    /// Returns the indices of cleared rows in ascending order.
    /// Rows above cleared rows shift downward, and new empty rows
    /// are created at the top of the board.
    pub fn clear_full_rows(&mut self) -> Vec<usize> {
        let width = self.size.width;
        let height = self.size.height;

        let cleared_rows: Vec<usize> = (0..height)
            .filter(|&y| {
                let start = y * width;
                let end = start + width;

                self.cells[start..end].iter().all(Cell::is_occupied)
            })
            .collect();

        if cleared_rows.is_empty() {
            return cleared_rows;
        }

        let mut destination_y = height;

        for source_y in (0..height).rev() {
            if cleared_rows.binary_search(&source_y).is_ok() {
                continue;
            }

            destination_y -= 1;

            let source_start = source_y * width;
            let destination_start = destination_y * width;

            if source_y != destination_y {
                for offset in 0..width {
                    let cell = self.cells[source_start + offset].clone();
                    self.cells[destination_start + offset] = cell;
                }
            }
        }

        // Empty the rows at the top that were vacated by cleared rows.
        self.cells[..destination_y * width].fill(Cell::default());

        cleared_rows
    }

    /// Returns the cell at a position.
    pub fn cell(&self, position: Position) -> Result<&Cell, BoardError> {
        let index = self.index_of(position)?;
        Ok(&self.cells[index])
    }

    /// Returns whether a position is occupied.
    pub fn is_occupied(&self, position: Position) -> Result<bool, BoardError> {
        Ok(self.cell(position)?.is_occupied())
    }

    /// Marks a cell as occupied without associating an identifier.
    pub fn occupy(&mut self, position: Position) -> Result<(), BoardError> {
        let index = self.index_of(position)?;
        self.cells[index].occupied = true;
        self.cells[index].tag = None;
        Ok(())
    }

    pub fn occupy_with_tag(
        &mut self,
        position: Position,
        tag: impl Into<String>,
    ) -> Result<(), BoardError> {
        let index = self.index_of(position)?;
        self.cells[index].occupied = true;
        self.cells[index].tag = Some(tag.into());
        Ok(())
    }

    /// Marks a cell as empty and removes its associated identifier.
    pub fn clear_cell(&mut self, position: Position) -> Result<(), BoardError> {
        let index = self.index_of(position)?;
        self.cells[index] = Cell::default();
        Ok(())
    }

    /// Converts a valid position into an index in the cell array.
    fn index_of(&self, position: Position) -> Result<usize, BoardError> {
        if !self.contains(position) {
            return Err(BoardError::OutOfBounds {
                position,
                size: self.size,
            });
        }

        Ok(position.y as usize * self.size.width + position.x as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_board() -> RectangularBoard {
        let size = BoardSize::new(10, 20).unwrap();
        RectangularBoard::new(size).unwrap()
    }

    #[test]
    fn creates_board_with_correct_dimensions() {
        let board = test_board();

        assert_eq!(board.size().width(), 10);
        assert_eq!(board.size().height(), 20);
        assert_eq!(board.cell_count(), 200);
    }

    #[test]
    fn new_board_cells_are_empty() {
        let board = test_board();

        assert!(!board.is_occupied(Position::new(0, 0)).unwrap());
        assert!(!board.is_occupied(Position::new(9, 19)).unwrap());
    }

    #[test]
    fn can_occupy_a_cell() {
        let mut board = test_board();
        let position = Position::new(4, 7);

        board.occupy(position).unwrap();

        assert!(board.is_occupied(position).unwrap());
    }

    #[test]
    fn can_clear_an_occupied_cell() {
        let mut board = test_board();
        let position = Position::new(4, 7);

        board.occupy(position).unwrap();
        board.clear_cell(position).unwrap();

        assert!(!board.is_occupied(position).unwrap());
    }

    #[test]
    fn detects_positions_inside_and_outside_board() {
        let board = test_board();

        assert!(board.contains(Position::new(0, 0)));
        assert!(board.contains(Position::new(9, 19)));

        assert!(!board.contains(Position::new(-1, 0)));
        assert!(!board.contains(Position::new(0, -1)));
        assert!(!board.contains(Position::new(10, 0)));
        assert!(!board.contains(Position::new(0, 20)));
    }

    #[test]
    fn rejects_out_of_bounds_access() {
        let board = test_board();

        assert!(board.is_occupied(Position::new(-1, 0)).is_err());
        assert!(board.is_occupied(Position::new(10, 0)).is_err());
    }

    #[test]
    fn rejects_zero_sized_boards() {
        assert_eq!(BoardSize::new(0, 20), Err(BoardError::ZeroDimension));

        assert_eq!(BoardSize::new(10, 0), Err(BoardError::ZeroDimension));
    }

    #[test]
    fn occupying_one_cell_does_not_affect_another() {
        let mut board = test_board();

        board.occupy(Position::new(2, 3)).unwrap();

        assert!(board.is_occupied(Position::new(2, 3)).unwrap());
        assert!(!board.is_occupied(Position::new(3, 3)).unwrap());
    }

    #[test]
    fn clears_a_single_full_row() {
        let mut board = test_board();

        for x in 0..10 {
            board.occupy(Position::new(x, 19)).unwrap();
        }

        let cleared = board.clear_full_rows();

        assert_eq!(cleared, vec![19]);

        for x in 0..10 {
            assert!(!board.is_occupied(Position::new(x, 19)).unwrap());
        }
    }

    #[test]
    fn detects_and_clears_multiple_full_rows() {
        let mut board = test_board();

        for x in 0..10 {
            board.occupy(Position::new(x, 17)).unwrap();
            board.occupy(Position::new(x, 19)).unwrap();
        }

        let cleared = board.clear_full_rows();

        assert_eq!(cleared, vec![17, 19]);
    }

    #[test]
    fn shifts_rows_down_after_clearing() {
        let mut board = test_board();

        board.occupy(Position::new(3, 16)).unwrap();

        for x in 0..10 {
            board.occupy(Position::new(x, 19)).unwrap();
        }

        let cleared = board.clear_full_rows();

        assert_eq!(cleared, vec![19]);
        assert!(board.is_occupied(Position::new(3, 17)).unwrap());
        assert!(!board.is_occupied(Position::new(3, 16)).unwrap());
    }

    #[test]
    fn preserves_board_when_no_rows_are_full() {
        let mut board = test_board();

        board.occupy(Position::new(3, 16)).unwrap();
        board.occupy(Position::new(5, 18)).unwrap();

        let cleared = board.clear_full_rows();

        assert!(cleared.is_empty());
        assert!(board.is_occupied(Position::new(3, 16)).unwrap());
        assert!(board.is_occupied(Position::new(5, 18)).unwrap());
    }

    #[test]
    fn clears_every_row_when_entire_board_is_full() {
        let mut board = test_board();

        for y in 0..20 {
            for x in 0..10 {
                board.occupy(Position::new(x, y)).unwrap();
            }
        }

        let cleared = board.clear_full_rows();

        assert_eq!(cleared, (0..20).collect::<Vec<usize>>());

        for y in 0..20 {
            for x in 0..10 {
                assert!(!board.is_occupied(Position::new(x, y)).unwrap());
            }
        }
    }

    #[test]
    fn detects_when_board_is_empty() {
        let mut board = test_board();

        assert!(board.is_empty());

        board.occupy(Position::new(3, 5)).unwrap();

        assert!(!board.is_empty());

        board.clear_cell(Position::new(3, 5)).unwrap();

        assert!(board.is_empty());
    }

    #[test]
    fn rejects_dimensions_outside_coordinate_range() {
        let too_wide = i32::MAX as usize + 2;

        assert_eq!(
            BoardSize::new(too_wide, 1),
            Err(BoardError::DimensionExceedsCoordinateRange)
        );

        assert_eq!(
            BoardSize::new(1, too_wide),
            Err(BoardError::DimensionExceedsCoordinateRange)
        );
    }

    #[test]
    fn rejects_cell_count_overflow() {
        // This case exercises checked multiplication on platforms where
        // usize is 32 bits. On 64-bit platforms, the coordinate-range
        // validation already limits the maximum possible product.
        if usize::BITS == 32 {
            let max_dimension = i32::MAX as usize + 1;

            assert_eq!(
                BoardSize::new(max_dimension, max_dimension),
                Err(BoardError::CellCountOverflow)
            );
        }
    }

    #[test]
    fn tagged_occupancy_preserves_identifier() {
        let mut board = test_board();
        let position = Position::new(4, 7);

        board.occupy_with_tag(position, "T").unwrap();

        let cell = board.cell(position).unwrap();

        assert!(cell.is_occupied());
        assert_eq!(cell.tag(), Some("T"));
    }

    #[test]
    fn clearing_cell_removes_identifier() {
        let mut board = test_board();
        let position = Position::new(4, 7);

        board.occupy_with_tag(position, "T").unwrap();
        board.clear_cell(position).unwrap();

        let cell = board.cell(position).unwrap();

        assert!(!cell.is_occupied());
        assert_eq!(cell.tag(), None);
    }

    #[test]
    fn row_clearing_preserves_identifiers_when_shifting_cells() {
        let mut board = test_board();

        board.occupy_with_tag(Position::new(3, 16), "T").unwrap();

        for x in 0..10 {
            board.occupy(Position::new(x, 19)).unwrap();
        }

        let cleared = board.clear_full_rows();

        assert_eq!(cleared, vec![19]);
        assert_eq!(board.cell(Position::new(3, 17)).unwrap().tag(), Some("T"));
    }
}
