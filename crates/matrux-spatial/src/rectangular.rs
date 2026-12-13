use crate::{Board, Geometry, Position, RectangularBoard};

/// The rectangular coordinate system.
pub struct RectangularGeometry;

/// A relative displacement in rectangular coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RectangularOffset {
    pub x: i32,
    pub y: i32,
}

impl RectangularOffset {
    /// Creates a rectangular offset.
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Quarter-turn rotations in a rectangular coordinate system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectangularRotation {
    Clockwise,
    CounterClockwise,
    HalfTurn,
}

impl Geometry for RectangularGeometry {
    type Position = Position;
    type Offset = RectangularOffset;
    type Rotation = RectangularRotation;

    fn translate(position: Position, offset: RectangularOffset) -> Option<Position> {
        Some(Position::new(
            position.x.checked_add(offset.x)?,
            position.y.checked_add(offset.y)?,
        ))
    }

    fn transform_offset(
        offset: RectangularOffset,
        rotation: RectangularRotation,
    ) -> Option<RectangularOffset> {
        match rotation {
            RectangularRotation::Clockwise => {
                Some(RectangularOffset::new(offset.y.checked_neg()?, offset.x))
            }
            RectangularRotation::CounterClockwise => {
                Some(RectangularOffset::new(offset.y, offset.x.checked_neg()?))
            }
            RectangularRotation::HalfTurn => Some(RectangularOffset::new(
                offset.x.checked_neg()?,
                offset.y.checked_neg()?,
            )),
        }
    }
}

impl Board for RectangularBoard {
    type Position = Position;
    type Error = crate::BoardError;

    fn contains(&self, position: Position) -> bool {
        RectangularBoard::contains(self, position)
    }

    fn is_occupied(&self, position: Position) -> Result<bool, Self::Error> {
        RectangularBoard::is_occupied(self, position)
    }

    fn occupy(&mut self, position: Position) -> Result<(), Self::Error> {
        RectangularBoard::occupy(self, position)
    }

    fn clear_cell(&mut self, position: Position) -> Result<(), Self::Error> {
        RectangularBoard::clear_cell(self, position)
    }
}
