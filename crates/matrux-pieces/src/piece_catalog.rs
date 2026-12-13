use std::collections::HashSet;

use crate::PieceDefinition;

/// A collection of uniquely identified piece definitions.
#[derive(Debug, Default)]
pub struct PieceCatalog<O = matrux_spatial::Position> {
    definitions: Vec<PieceDefinition<O>>,
}

/// Errors that can occur when constructing a piece catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PieceCatalogError {
    DuplicatePieceId(String),
}

impl<O> PieceCatalog<O> {
    /// Creates a catalog from piece definitions.
    ///
    /// Piece IDs must be unique. An empty catalog is permitted.
    pub fn new<I>(definitions: I) -> Result<Self, PieceCatalogError>
    where
        I: IntoIterator<Item = PieceDefinition<O>>,
    {
        let definitions: Vec<PieceDefinition<O>> = definitions.into_iter().collect();
        let mut seen = HashSet::with_capacity(definitions.len());

        for definition in &definitions {
            if !seen.insert(definition.id()) {
                return Err(PieceCatalogError::DuplicatePieceId(
                    definition.id().to_owned(),
                ));
            }
        }

        Ok(Self { definitions })
    }

    /// Looks up a piece definition by its ID.
    pub fn get(&self, id: &str) -> Option<&PieceDefinition<O>> {
        self.definitions
            .iter()
            .find(|definition| definition.id() == id)
    }

    /// Returns the number of registered definitions.
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// Returns whether the catalog contains no definitions.
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    /// Iterates over the registered definitions.
    pub fn iter(&self) -> impl Iterator<Item = &PieceDefinition<O>> {
        self.definitions.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PieceShape;
    use matrux_spatial::{Position, RectangularOffset};

    fn make_piece(id: &str, name: &str) -> PieceDefinition {
        let shape =
            PieceShape::new(vec![Position::new(0, 0)]).expect("single-cell shape should be valid");

        PieceDefinition::new(id, name, shape).expect("valid piece definition")
    }

    #[test]
    fn creates_empty_catalog() {
        let catalog = PieceCatalog::new(Vec::<PieceDefinition>::new())
            .expect("empty catalog should be valid");

        assert!(catalog.is_empty());
        assert_eq!(catalog.len(), 0);
    }

    #[test]
    fn creates_catalog_with_multiple_definitions() {
        let catalog = PieceCatalog::new(vec![
            make_piece("I", "Line"),
            make_piece("T", "Tee"),
            make_piece("O", "Square"),
        ])
        .expect("unique piece IDs should be accepted");

        assert_eq!(catalog.len(), 3);
        assert!(!catalog.is_empty());
    }

    #[test]
    fn retrieves_definition_by_id() {
        let catalog = PieceCatalog::new(vec![make_piece("I", "Line"), make_piece("T", "Tee")])
            .expect("unique piece IDs should be accepted");

        let piece = catalog.get("T").expect("T piece should exist");

        assert_eq!(piece.id(), "T");
        assert_eq!(piece.name(), "Tee");
    }

    #[test]
    fn returns_none_for_unknown_id() {
        let catalog = PieceCatalog::new(vec![make_piece("I", "Line")])
            .expect("unique piece IDs should be accepted");

        assert!(catalog.get("Unknown").is_none());
    }

    #[test]
    fn rejects_duplicate_piece_ids() {
        let result = PieceCatalog::new(vec![
            make_piece("I", "Line"),
            make_piece("I", "Another Line"),
        ]);

        assert_eq!(
            result.unwrap_err(),
            PieceCatalogError::DuplicatePieceId("I".to_owned())
        );
    }

    #[test]
    fn iterates_over_all_definitions() {
        let catalog = PieceCatalog::new(vec![
            make_piece("I", "Line"),
            make_piece("T", "Tee"),
            make_piece("O", "Square"),
        ])
        .expect("unique piece IDs should be accepted");

        let ids: Vec<&str> = catalog.iter().map(PieceDefinition::id).collect();

        assert_eq!(ids, vec!["I", "T", "O"]);
    }

    #[test]
    fn stores_and_retrieves_generic_piece_definitions() {
        let shape = PieceShape::new(vec![
            RectangularOffset::new(0, 0),
            RectangularOffset::new(1, 0),
        ])
        .expect("generic shape should be valid");

        let definition = PieceDefinition::new("custom", "Custom Piece", shape)
            .expect("generic piece definition should be valid");

        let catalog =
            PieceCatalog::new(vec![definition]).expect("generic piece catalog should be valid");

        let piece = catalog.get("custom").expect("generic piece should exist");

        assert_eq!(piece.id(), "custom");
        assert_eq!(piece.shape().cell_count(), 2);
        assert_eq!(
            piece.shape().cells(),
            &[RectangularOffset::new(0, 0), RectangularOffset::new(1, 0),]
        );
    }
}
