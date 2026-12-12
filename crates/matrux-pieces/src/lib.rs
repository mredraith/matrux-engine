
use matrux_spatial::Position;
use std::collections::HashSet;

/// Describes the geometry of a piece using positions relative
/// to the piece's own origin.
///
/// These positions are not board coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceShape {
    cells: Vec<Position>,
}

impl PieceShape {
    /// Creates a piece shape.
    ///
    /// Shapes must contain at least one cell and cannot contain
    /// duplicate positions.
    pub fn new(cells: Vec<Position>) -> Result<Self, PieceError> {
        if cells.is_empty() {
            return Err(PieceError::EmptyShape);
        }

        let mut unique = HashSet::new();

        for &position in &cells {
            if !unique.insert(position) {
                return Err(PieceError::DuplicateCell(position));
            }
        }

        Ok(Self { cells })
    }

    /// Returns the positions that make up this shape.
    pub fn cells(&self) -> &[Position] {
        &self.cells
    }

    /// Returns the number of occupied cells.
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Returns the minimum and maximum coordinates.
    pub fn bounds(&self) -> (Position, Position) {
        let mut min_x = self.cells[0].x;
        let mut min_y = self.cells[0].y;
        let mut max_x = self.cells[0].x;
        let mut max_y = self.cells[0].y;

        for position in &self.cells {
            min_x = min_x.min(position.x);
            min_y = min_y.min(position.y);
            max_x = max_x.max(position.x);
            max_y = max_y.max(position.y);
        }

        (
            Position::new(min_x, min_y),
            Position::new(max_x, max_y),
        )
    }
}

/// A reusable definition of a piece.
///
/// This contains gameplay geometry and identity, not textures,
/// colors, animations, or rendering information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceDefinition {
    id: String,
    name: String,
    shape: PieceShape,
}

impl PieceDefinition {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        shape: PieceShape,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            shape,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn shape(&self) -> &PieceShape {
        &self.shape
    }
}

/// Errors encountered when defining piece geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceError {
    EmptyShape,
    DuplicateCell(Position),
}

impl std::fmt::Display for PieceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PieceError::EmptyShape => {
                write!(f, "A piece shape must contain at least one cell")
            }
            PieceError::DuplicateCell(position) => {
                write!(
                    f,
                    "Piece shape contains duplicate cell at ({}, {})",
                    position.x,
                    position.y
                )
            }
        }
    }
}

impl std::error::Error for PieceError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn t_shape() -> PieceShape {
        PieceShape::new(vec![
            Position::new(1, 0),
            Position::new(0, 1),
            Position::new(1, 1),
            Position::new(2, 1),
        ])
        .unwrap()
    }

    #[test]
    fn creates_a_t_shape() {
        let shape = t_shape();

        assert_eq!(shape.cell_count(), 4);
    }

    #[test]
    fn preserves_local_coordinates() {
        let shape = t_shape();

        assert!(shape.cells().contains(&Position::new(1, 0)));
        assert!(shape.cells().contains(&Position::new(0, 1)));
        assert!(shape.cells().contains(&Position::new(1, 1)));
        assert!(shape.cells().contains(&Position::new(2, 1)));
    }

    #[test]
    fn rejects_empty_shapes() {
        assert_eq!(
            PieceShape::new(vec![]),
            Err(PieceError::EmptyShape)
        );
    }

    #[test]
    fn rejects_duplicate_cells() {
        let result = PieceShape::new(vec![
            Position::new(0, 0),
            Position::new(0, 0),
        ]);

        assert_eq!(
            result,
            Err(PieceError::DuplicateCell(Position::new(0, 0)))
        );
    }

    #[test]
    fn calculates_shape_bounds() {
        let shape = t_shape();

        assert_eq!(
            shape.bounds(),
            (Position::new(0, 0), Position::new(2, 1))
        );
    }

    #[test]
    fn supports_negative_local_coordinates() {
        let shape = PieceShape::new(vec![
            Position::new(-1, 0),
            Position::new(0, 0),
            Position::new(0, 1),
        ])
        .unwrap();

        assert_eq!(
            shape.bounds(),
            (Position::new(-1, 0), Position::new(0, 1))
        );
    }

    #[test]
    fn creates_piece_definition() {
        let definition = PieceDefinition::new(
            "t_piece",
            "T Piece",
            t_shape(),
        );

        assert_eq!(definition.id(), "t_piece");
        assert_eq!(definition.name(), "T Piece");
        assert_eq!(definition.shape().cell_count(), 4);
    }

    #[test]
    fn supports_shapes_with_different_cell_counts() {
        let single_cell = PieceShape::new(vec![
            Position::new(0, 0),
        ])
        .unwrap();

        let large_shape = PieceShape::new(vec![
            Position::new(0, 0),
            Position::new(1, 0),
            Position::new(2, 0),
            Position::new(0, 1),
            Position::new(1, 1),
            Position::new(2, 1),
        ])
        .unwrap();

        assert_eq!(single_cell.cell_count(), 1);
        assert_eq!(large_shape.cell_count(), 6);
    }
}
