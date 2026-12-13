/// Defines the coordinate operations supported by a geometry.
///
/// This trait describes discrete coordinate systems. Continuous spatial
/// geometry will require a separate abstraction.
pub trait Geometry {
    /// A position in the geometry's coordinate system.
    type Position: Copy + Eq;

    /// A relative displacement in the geometry's coordinate system.
    type Offset: Copy + Eq;

    /// A geometry-specific rotation or transformation.
    type Rotation: Copy;

    /// Applies a relative displacement to a position.
    ///
    /// Returns `None` if the resulting position cannot be represented.
    fn translate(position: Self::Position, offset: Self::Offset) -> Option<Self::Position>;

    /// Transforms a relative displacement.
    ///
    /// Returns `None` if the transformed displacement cannot be represented.
    fn transform_offset(offset: Self::Offset, rotation: Self::Rotation) -> Option<Self::Offset>;
}
