use matrux_pieces::PieceShape;
use matrux_spatial::{Board, Geometry};

/// An error encountered while checking whether a geometry-based piece can
/// be placed on a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeometryPlacementError<P, E> {
    /// A piece cell could not be translated into a representable position.
    CoordinateOverflow,

    /// A piece cell lies outside the board.
    OutOfBounds(P),

    /// A piece cell overlaps an occupied board cell.
    Occupied(P),

    /// The board reported an error while checking occupancy.
    Board(E),
}

/// Checks whether a piece can be placed at an origin on a board.
///
/// The piece's offsets are interpreted using `G`, and its resulting positions
/// are checked against `B`.
///
/// This function does not modify the board.
pub fn can_place_geometry_piece<G, B>(
    board: &B,
    shape: &PieceShape<G::Offset>,
    origin: G::Position,
) -> Result<(), GeometryPlacementError<G::Position, B::Error>>
where
    G: Geometry,
    B: Board<Position = G::Position>,
{
    for &offset in shape.cells() {
        let position =
            G::translate(origin, offset).ok_or(GeometryPlacementError::CoordinateOverflow)?;

        if !board.contains(position) {
            return Err(GeometryPlacementError::OutOfBounds(position));
        }

        let occupied = board
            .is_occupied(position)
            .map_err(GeometryPlacementError::Board)?;

        if occupied {
            return Err(GeometryPlacementError::Occupied(position));
        }
    }

    Ok(())
}
