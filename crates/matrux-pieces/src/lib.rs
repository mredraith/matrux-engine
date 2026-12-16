use matrux_spatial::Geometry;
use matrux_spatial::Position;

mod piece_catalog;
pub use piece_catalog::{PieceCatalog, PieceCatalogError};

mod srs;
pub use srs::standard_srs_rotation_system;

/// The direction in which a piece rotates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RotationDirection {
    Clockwise,
    CounterClockwise,
}
/// The four quarter-turn orientations of a piece.
///
/// Orientation0 represents the piece's initial orientation.
/// The names describe rotation state, not a required visual direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceOrientation {
    Orientation0,
    Orientation90,
    Orientation180,
    Orientation270,
}

impl PieceOrientation {
    pub fn rotated(self, direction: RotationDirection) -> Self {
        match (self, direction) {
            (Self::Orientation0, RotationDirection::Clockwise) => Self::Orientation90,
            (Self::Orientation90, RotationDirection::Clockwise) => Self::Orientation180,
            (Self::Orientation180, RotationDirection::Clockwise) => Self::Orientation270,
            (Self::Orientation270, RotationDirection::Clockwise) => Self::Orientation0,

            (Self::Orientation0, RotationDirection::CounterClockwise) => Self::Orientation270,
            (Self::Orientation270, RotationDirection::CounterClockwise) => Self::Orientation180,
            (Self::Orientation180, RotationDirection::CounterClockwise) => Self::Orientation90,
            (Self::Orientation90, RotationDirection::CounterClockwise) => Self::Orientation0,
        }
    }
}

/// A rotation pivot expressed in half-cell coordinate units.
///
/// For example, (1, 1) is the center of cell (0, 0),
/// while (2, 2) is the intersection between four cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationPivot {
    pub x: i32,
    pub y: i32,
}

impl RotationPivot {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Identifies a rotation from a specific starting orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RotationTransition {
    from: PieceOrientation,
    direction: RotationDirection,
}

impl RotationTransition {
    pub fn new(from: PieceOrientation, direction: RotationDirection) -> Self {
        Self { from, direction }
    }

    pub fn from(&self) -> PieceOrientation {
        self.from
    }

    pub fn direction(&self) -> RotationDirection {
        self.direction
    }

    pub fn destination(&self) -> PieceOrientation {
        self.from.rotated(self.direction)
    }
}

/// Defines the pivot and ordered kick offsets for one transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationRule {
    transition: RotationTransition,
    pivot: RotationPivot,
    kicks: Vec<Position>,
}

impl RotationRule {
    pub fn new(transition: RotationTransition, pivot: RotationPivot, kicks: Vec<Position>) -> Self {
        Self {
            transition,
            pivot,
            kicks,
        }
    }

    pub fn transition(&self) -> RotationTransition {
        self.transition
    }

    pub fn pivot(&self) -> RotationPivot {
        self.pivot
    }

    pub fn kicks(&self) -> &[Position] {
        &self.kicks
    }
}

/// A collection of transition-specific rotation rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationSystem {
    rules: Vec<RotationRule>,
}

impl RotationSystem {
    pub fn new(rules: Vec<RotationRule>) -> Result<Self, RotationSystemError> {
        for (index, rule) in rules.iter().enumerate() {
            if rules[..index]
                .iter()
                .any(|existing| existing.transition == rule.transition)
            {
                return Err(RotationSystemError::DuplicateTransition(rule.transition));
            }
        }

        Ok(Self { rules })
    }

    pub fn rule(&self, transition: RotationTransition) -> Option<&RotationRule> {
        self.rules.iter().find(|rule| rule.transition == transition)
    }

    pub fn rules(&self) -> &[RotationRule] {
        &self.rules
    }
}

/// Errors encountered while constructing a rotation system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationSystemError {
    DuplicateTransition(RotationTransition),
}

impl std::fmt::Display for RotationSystemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateTransition(transition) => {
                write!(f, "Duplicate rotation transition: {transition:?}")
            }
        }
    }
}

impl std::error::Error for RotationSystemError {}

/// Errors that can occur while rotating a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationError {
    CoordinateOverflow,
    InvalidGridAlignment,
    MissingTransition(RotationTransition),
}

impl std::fmt::Display for RotationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CoordinateOverflow => write!(f, "Rotation coordinate overflow"),
            Self::InvalidGridAlignment => {
                write!(f, "Rotation produced coordinates not aligned to the grid")
            }
            Self::MissingTransition(transition) => {
                write!(f, "Missing rotation transition: {transition:?}")
            }
        }
    }
}

impl std::error::Error for RotationError {}

/// Describes a piece using local offsets relative to its own origin.
///
/// These offsets are not board coordinates. The coordinate type is supplied
/// by the geometry being used. Position remains the default for compatibility
/// with the existing rectangular gameplay API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceShape<O = Position> {
    cells: Vec<O>,
}

impl<O> PieceShape<O>
where
    O: Copy + Eq,
{
    /// Creates a piece shape.
    ///
    /// Shapes must contain at least one cell and cannot contain
    /// duplicate offsets.
    pub fn new(cells: Vec<O>) -> Result<Self, PieceError<O>> {
        if cells.is_empty() {
            return Err(PieceError::EmptyShape);
        }

        for (index, &offset) in cells.iter().enumerate() {
            if cells[..index].contains(&offset) {
                return Err(PieceError::DuplicateCell(offset));
            }
        }

        Ok(Self { cells })
    }

    /// Returns the local offsets that make up this shape.
    pub fn cells(&self) -> &[O] {
        &self.cells
    }

    /// Returns the number of occupied cells.
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Returns a transformed copy using the supplied geometry.
    ///
    /// The original shape is not modified.
    pub fn transformed<G>(&self, rotation: G::Rotation) -> Result<Self, PieceTransformError>
    where
        G: Geometry<Offset = O>,
    {
        let mut transformed_cells = Vec::with_capacity(self.cells.len());

        for &offset in &self.cells {
            let transformed = G::transform_offset(offset, rotation)
                .ok_or(PieceTransformError::CoordinateTransformFailed)?;

            transformed_cells.push(transformed);
        }

        Self::new(transformed_cells).map_err(|_| PieceTransformError::InvalidShape)
    }
}

/// Rectangular operations retained for compatibility with existing gameplay.
impl PieceShape<Position> {
    /// Returns the minimum and maximum rectangular coordinates.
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

        (Position::new(min_x, min_y), Position::new(max_x, max_y))
    }

    /// Returns a rotated copy of this shape.
    ///
    /// Cell coordinates are transformed around the supplied pivot.
    /// The original shape is not modified.
    pub fn rotated(
        &self,
        pivot: RotationPivot,
        direction: RotationDirection,
    ) -> Result<Self, RotationError> {
        let mut rotated_cells = Vec::with_capacity(self.cells.len());

        for cell in &self.cells {
            let center_x = cell
                .x
                .checked_mul(2)
                .and_then(|value| value.checked_add(1))
                .ok_or(RotationError::CoordinateOverflow)?;

            let center_y = cell
                .y
                .checked_mul(2)
                .and_then(|value| value.checked_add(1))
                .ok_or(RotationError::CoordinateOverflow)?;

            let relative_x = center_x
                .checked_sub(pivot.x)
                .ok_or(RotationError::CoordinateOverflow)?;

            let relative_y = center_y
                .checked_sub(pivot.y)
                .ok_or(RotationError::CoordinateOverflow)?;

            // Coordinates use positive Y downward.
            let (new_x, new_y) = match direction {
                RotationDirection::Clockwise => (
                    pivot.x.checked_sub(relative_y),
                    pivot.y.checked_add(relative_x),
                ),
                RotationDirection::CounterClockwise => (
                    pivot.x.checked_add(relative_y),
                    pivot.y.checked_sub(relative_x),
                ),
            };

            let new_x = new_x.ok_or(RotationError::CoordinateOverflow)?;
            let new_y = new_y.ok_or(RotationError::CoordinateOverflow)?;

            if new_x.rem_euclid(2) != 1 || new_y.rem_euclid(2) != 1 {
                return Err(RotationError::InvalidGridAlignment);
            }

            let cell_x = new_x
                .checked_sub(1)
                .ok_or(RotationError::CoordinateOverflow)?
                / 2;

            let cell_y = new_y
                .checked_sub(1)
                .ok_or(RotationError::CoordinateOverflow)?
                / 2;

            rotated_cells.push(Position::new(cell_x, cell_y));
        }

        PieceShape::new(rotated_cells).map_err(|_| RotationError::InvalidGridAlignment)
    }
}

/// Errors encountered while transforming a piece shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceTransformError {
    CoordinateTransformFailed,
    InvalidShape,
}

impl std::fmt::Display for PieceTransformError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CoordinateTransformFailed => {
                write!(f, "Geometry could not transform a piece offset")
            }
            Self::InvalidShape => {
                write!(f, "Geometry transformation produced an invalid piece shape")
            }
        }
    }
}

impl std::error::Error for PieceTransformError {}

/// A reusable definition of a piece.
///
/// This contains gameplay geometry and identity, not textures,
/// colors, animations, or rendering information.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceDefinition<O = Position> {
    id: String,
    name: String,
    shape: PieceShape<O>,
}

/// Errors encountered when defining a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceDefinitionError {
    EmptyId,
    EmptyName,
}

impl std::fmt::Display for PieceDefinitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyId => write!(f, "A piece ID cannot be empty or whitespace-only"),
            Self::EmptyName => write!(f, "A piece name cannot be empty or whitespace-only"),
        }
    }
}

impl std::error::Error for PieceDefinitionError {}

impl<O> PieceDefinition<O> {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        shape: PieceShape<O>,
    ) -> Result<Self, PieceDefinitionError> {
        let id = id.into();
        let name = name.into();

        if id.trim().is_empty() {
            return Err(PieceDefinitionError::EmptyId);
        }

        if name.trim().is_empty() {
            return Err(PieceDefinitionError::EmptyName);
        }

        Ok(Self { id, name, shape })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn shape(&self) -> &PieceShape<O> {
        &self.shape
    }
}

/// Errors encountered when defining piece geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceError<O = Position> {
    EmptyShape,
    DuplicateCell(O),
}

impl<O: std::fmt::Debug> std::fmt::Display for PieceError<O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PieceError::EmptyShape => {
                write!(f, "A piece shape must contain at least one cell")
            }
            PieceError::DuplicateCell(offset) => {
                write!(f, "Piece shape contains duplicate offset: {offset:?}")
            }
        }
    }
}

impl<O: std::fmt::Debug> std::error::Error for PieceError<O> {}

#[cfg(test)]
mod tests {
    use super::*;

    use matrux_spatial::{RectangularGeometry, RectangularOffset, RectangularRotation};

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
            PieceShape::<Position>::new(vec![]),
            Err(PieceError::EmptyShape)
        );
    }

    #[test]
    fn rejects_duplicate_cells() {
        let result = PieceShape::new(vec![Position::new(0, 0), Position::new(0, 0)]);

        assert_eq!(result, Err(PieceError::DuplicateCell(Position::new(0, 0))));
    }

    #[test]
    fn calculates_shape_bounds() {
        let shape = t_shape();

        assert_eq!(shape.bounds(), (Position::new(0, 0), Position::new(2, 1)));
    }

    #[test]
    fn supports_negative_local_coordinates() {
        let shape = PieceShape::new(vec![
            Position::new(-1, 0),
            Position::new(0, 0),
            Position::new(0, 1),
        ])
        .unwrap();

        assert_eq!(shape.bounds(), (Position::new(-1, 0), Position::new(0, 1)));
    }

    #[test]
    fn creates_piece_definition() {
        let definition =
            PieceDefinition::new("t_piece", "T Piece", t_shape()).expect("valid piece definition");

        assert_eq!(definition.id(), "t_piece");
        assert_eq!(definition.name(), "T Piece");
        assert_eq!(definition.shape().cell_count(), 4);
    }

    #[test]
    fn rejects_empty_piece_id() {
        let result = PieceDefinition::new("", "T Piece", t_shape());

        assert_eq!(result, Err(PieceDefinitionError::EmptyId));
    }

    #[test]
    fn rejects_whitespace_only_piece_id() {
        let result = PieceDefinition::new("   ", "T Piece", t_shape());

        assert_eq!(result, Err(PieceDefinitionError::EmptyId));
    }

    #[test]
    fn rejects_empty_piece_name() {
        let result = PieceDefinition::new("t_piece", "", t_shape());

        assert_eq!(result, Err(PieceDefinitionError::EmptyName));
    }

    #[test]
    fn rejects_whitespace_only_piece_name() {
        let result = PieceDefinition::new("t_piece", "   ", t_shape());

        assert_eq!(result, Err(PieceDefinitionError::EmptyName));
    }

    #[test]
    fn preserves_piece_id_and_name_without_trimming() {
        let definition = PieceDefinition::new("  t_piece  ", "  T Piece  ", t_shape())
            .expect("non-whitespace strings should be valid");

        assert_eq!(definition.id(), "  t_piece  ");
        assert_eq!(definition.name(), "  T Piece  ");
    }

    #[test]
    fn supports_shapes_with_different_cell_counts() {
        let single_cell = PieceShape::new(vec![Position::new(0, 0)]).unwrap();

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

    #[test]
    fn rotates_single_cell_clockwise() {
        let shape = PieceShape::new(vec![Position::new(1, 0)]).unwrap();

        let rotated = shape
            .rotated(RotationPivot::new(1, 1), RotationDirection::Clockwise)
            .unwrap();

        assert_eq!(rotated.cells(), &[Position::new(0, 1)]);
    }

    #[test]
    fn rotates_single_cell_counterclockwise() {
        let shape = PieceShape::new(vec![Position::new(1, 0)]).unwrap();

        let rotated = shape
            .rotated(
                RotationPivot::new(1, 1),
                RotationDirection::CounterClockwise,
            )
            .unwrap();

        assert_eq!(rotated.cells(), &[Position::new(0, -1)]);
    }

    #[test]
    fn four_clockwise_rotations_restore_original_shape() {
        let shape = PieceShape::new(vec![
            Position::new(0, 0),
            Position::new(1, 0),
            Position::new(2, 0),
            Position::new(1, 1),
        ])
        .unwrap();

        let pivot = RotationPivot::new(3, 3);
        let mut rotated = shape.clone();

        for _ in 0..4 {
            rotated = rotated
                .rotated(pivot, RotationDirection::Clockwise)
                .unwrap();
        }

        assert_eq!(rotated.cells(), shape.cells());
    }

    #[test]
    fn rotation_does_not_modify_original_shape() {
        let shape = PieceShape::new(vec![Position::new(1, 0), Position::new(0, 1)]).unwrap();

        let original_cells = shape.cells().to_vec();

        let _rotated = shape
            .rotated(RotationPivot::new(1, 1), RotationDirection::Clockwise)
            .unwrap();

        assert_eq!(shape.cells(), original_cells);
    }

    #[test]
    fn supports_rotation_of_negative_coordinates() {
        let shape = PieceShape::new(vec![Position::new(-1, 0)]).unwrap();

        let rotated = shape
            .rotated(RotationPivot::new(1, 1), RotationDirection::Clockwise)
            .unwrap();

        assert_eq!(rotated.cells(), &[Position::new(0, -1)]);
    }

    #[test]
    fn rejects_rotation_with_invalid_grid_alignment() {
        let shape = PieceShape::new(vec![Position::new(0, 0)]).unwrap();

        let result = shape.rotated(RotationPivot::new(0, 1), RotationDirection::Clockwise);

        assert_eq!(result, Err(RotationError::InvalidGridAlignment));
    }

    #[test]
    fn creates_rotation_system() {
        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let rule = RotationRule::new(
            transition,
            RotationPivot::new(2, 2),
            vec![Position::new(-1, 0), Position::new(1, 0)],
        );

        let system = RotationSystem::new(vec![rule.clone()]).unwrap();

        assert_eq!(system.rules(), &[rule]);
        assert_eq!(
            system.rule(transition).unwrap().pivot(),
            RotationPivot::new(2, 2)
        );
    }

    #[test]
    fn retrieves_kicks_in_configured_order() {
        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let kicks = vec![
            Position::new(-1, 0),
            Position::new(1, 0),
            Position::new(0, -1),
        ];

        let rule = RotationRule::new(transition, RotationPivot::new(2, 2), kicks.clone());

        let system = RotationSystem::new(vec![rule]).unwrap();

        assert_eq!(system.rule(transition).unwrap().kicks(), kicks);
    }

    #[test]
    fn supports_different_rules_for_different_transitions() {
        let clockwise =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let counterclockwise = RotationTransition::new(
            PieceOrientation::Orientation0,
            RotationDirection::CounterClockwise,
        );

        let system = RotationSystem::new(vec![
            RotationRule::new(
                clockwise,
                RotationPivot::new(2, 2),
                vec![Position::new(-1, 0)],
            ),
            RotationRule::new(
                counterclockwise,
                RotationPivot::new(1, 1),
                vec![Position::new(1, 0)],
            ),
        ])
        .unwrap();

        assert_eq!(
            system.rule(clockwise).unwrap().kicks(),
            &[Position::new(-1, 0)]
        );

        assert_eq!(
            system.rule(counterclockwise).unwrap().kicks(),
            &[Position::new(1, 0)]
        );

        assert_eq!(
            system.rule(clockwise).unwrap().pivot(),
            RotationPivot::new(2, 2)
        );

        assert_eq!(
            system.rule(counterclockwise).unwrap().pivot(),
            RotationPivot::new(1, 1)
        );
    }

    #[test]
    fn rejects_duplicate_rotation_transitions() {
        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let first = RotationRule::new(transition, RotationPivot::new(2, 2), vec![]);

        let second = RotationRule::new(transition, RotationPivot::new(1, 1), vec![]);

        assert_eq!(
            RotationSystem::new(vec![first, second]),
            Err(RotationSystemError::DuplicateTransition(transition))
        );
    }

    #[test]
    fn returns_none_for_unconfigured_transition() {
        let system = RotationSystem::new(vec![]).unwrap();

        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        assert!(system.rule(transition).is_none());
    }

    #[test]
    fn clockwise_rotation_advances_orientation() {
        let orientation = PieceOrientation::Orientation0;

        assert_eq!(
            orientation.rotated(RotationDirection::Clockwise),
            PieceOrientation::Orientation90
        );
    }

    #[test]
    fn counterclockwise_rotation_reverses_orientation() {
        let orientation = PieceOrientation::Orientation0;

        assert_eq!(
            orientation.rotated(RotationDirection::CounterClockwise),
            PieceOrientation::Orientation270
        );
    }

    #[test]
    fn four_clockwise_orientation_changes_restore_initial_state() {
        let mut orientation = PieceOrientation::Orientation0;

        for _ in 0..4 {
            orientation = orientation.rotated(RotationDirection::Clockwise);
        }

        assert_eq!(orientation, PieceOrientation::Orientation0);
    }

    #[test]
    fn opposite_rotations_restore_initial_orientation() {
        let orientation = PieceOrientation::Orientation0;

        let rotated = orientation
            .rotated(RotationDirection::Clockwise)
            .rotated(RotationDirection::CounterClockwise);

        assert_eq!(rotated, orientation);
    }

    #[test]
    fn transforms_generic_shape_clockwise() {
        let shape = PieceShape::new(vec![
            RectangularOffset::new(1, 0),
            RectangularOffset::new(0, 1),
        ])
        .unwrap();

        let transformed = shape
            .transformed::<RectangularGeometry>(RectangularRotation::Clockwise)
            .unwrap();

        let expected = PieceShape::new(vec![
            RectangularOffset::new(0, 1),
            RectangularOffset::new(-1, 0),
        ])
        .unwrap();

        assert_eq!(transformed, expected);
    }

    #[test]
    fn transforms_generic_shape_counterclockwise() {
        let shape = PieceShape::new(vec![
            RectangularOffset::new(1, 0),
            RectangularOffset::new(0, 1),
        ])
        .unwrap();

        let transformed = shape
            .transformed::<RectangularGeometry>(RectangularRotation::CounterClockwise)
            .unwrap();

        let expected = PieceShape::new(vec![
            RectangularOffset::new(0, -1),
            RectangularOffset::new(1, 0),
        ])
        .unwrap();

        assert_eq!(transformed, expected);
    }

    #[test]
    fn generic_transformation_does_not_modify_original_shape() {
        let shape = PieceShape::new(vec![
            RectangularOffset::new(1, 0),
            RectangularOffset::new(0, 1),
        ])
        .unwrap();

        let original = shape.clone();

        let _transformed = shape
            .transformed::<RectangularGeometry>(RectangularRotation::Clockwise)
            .unwrap();

        assert_eq!(shape, original);
    }

    #[test]
    fn generic_transformation_detects_coordinate_overflow() {
        let shape = PieceShape::new(vec![RectangularOffset::new(0, i32::MIN)]).unwrap();

        let result = shape.transformed::<RectangularGeometry>(RectangularRotation::Clockwise);

        assert_eq!(result, Err(PieceTransformError::CoordinateTransformFailed));
    }
}
