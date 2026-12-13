use matrux_pieces::PieceShape;
use matrux_spatial::{Board, Geometry};

use crate::{GeometryPlacementError, can_place_geometry_piece};

/// An active piece whose movement is defined by a geometry.
pub struct GeometryActivePiece<G>
where
    G: Geometry,
{
    shape: PieceShape<G::Offset>,
    position: G::Position,
    geometry: std::marker::PhantomData<fn() -> G>,
}

impl<G> GeometryActivePiece<G>
where
    G: Geometry,
{
    /// Creates an active piece after validating its initial placement.
    pub fn new<B>(
        board: &B,
        shape: PieceShape<G::Offset>,
        position: G::Position,
    ) -> Result<Self, GeometryPlacementError<G::Position, B::Error>>
    where
        B: Board<Position = G::Position>,
    {
        can_place_geometry_piece::<G, B>(board, &shape, position)?;

        Ok(Self {
            shape,
            position,
            geometry: std::marker::PhantomData,
        })
    }

    /// Returns the piece's shape.
    pub fn shape(&self) -> &PieceShape<G::Offset> {
        &self.shape
    }

    /// Returns the piece's current position.
    pub fn position(&self) -> G::Position {
        self.position
    }

    /// Attempts to move the piece by a geometry-specific offset.
    ///
    /// The position is only updated if the destination is valid.
    pub fn try_move_by<B>(
        &mut self,
        board: &B,
        offset: G::Offset,
    ) -> Result<(), GeometryPlacementError<G::Position, B::Error>>
    where
        B: Board<Position = G::Position>,
    {
        let destination = G::translate(self.position, offset)
            .ok_or(GeometryPlacementError::CoordinateOverflow)?;

        can_place_geometry_piece::<G, B>(board, &self.shape, destination)?;

        self.position = destination;

        Ok(())
    }
}
