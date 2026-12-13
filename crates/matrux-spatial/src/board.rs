/// Describes the basic occupancy operations of a discrete board.
///
/// Storage layout and geometry-specific operations are intentionally
/// excluded from this trait.
pub trait Board {
    /// The position type used by this board.
    type Position: Copy + Eq;

    /// Errors produced by board operations.
    type Error;

    /// Returns whether a position belongs to this board.
    fn contains(&self, position: Self::Position) -> bool;

    /// Returns whether a position is occupied.
    fn is_occupied(&self, position: Self::Position) -> Result<bool, Self::Error>;

    /// Marks a position as occupied.
    fn occupy(&mut self, position: Self::Position) -> Result<(), Self::Error>;

    /// Marks a position as empty.
    fn clear_cell(&mut self, position: Self::Position) -> Result<(), Self::Error>;
}
