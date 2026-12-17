use matrux_gameplay::{GameSession, GameSessionStatus};
use matrux_pieces::PieceOrientation;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

/// An immutable snapshot of the current game state.
///
/// This contains presentation data only. Modifying the snapshot
/// cannot modify the underlying gameplay session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameView {
    board: BoardView,
    active_piece: Option<ActivePieceView>,
    ghost_piece: Option<GhostPieceView>,
    upcoming_pieces: Vec<PiecePreviewView>,
    score: u64,
    level: u32,
    status: GameSessionStatus,
    held_piece: Option<PiecePreviewView>,
    hold_available: bool,
}

impl GameView {
    /// Creates a presentation snapshot from a gameplay session.
    pub(crate) fn from_session(session: &GameSession) -> Self {
        let board = BoardView::from_board(session.board());

        let active_piece = session.active_piece().map(|state| {
            let piece = state.piece();

            let name = session
                .piece_catalog()
                .and_then(|catalog| catalog.get(piece.piece_id()))
                .map(|definition| definition.name().to_owned())
                .unwrap_or_else(|| piece.piece_id().to_owned());

            ActivePieceView {
                piece_id: piece.piece_id().to_owned(),
                name,
                position: *piece.position(),
                cells: piece.shape().cells().to_vec(),
                orientation: piece.orientation(),
            }
        });

        let ghost_piece = session.active_piece().map(|state| GhostPieceView {
            piece_id: state.piece().piece_id().to_owned(),
            positions: state
                .ghost_positions(session.board())
                .expect("ghost position calculation must succeed for a valid active piece"),
        });

        let held_piece = session.held_piece_id().and_then(|piece_id| {
            let catalog = session.piece_catalog()?;
            let definition = catalog.get(piece_id)?;

            Some(PiecePreviewView {
                piece_id: definition.id().to_owned(),
                name: definition.name().to_owned(),
                cells: definition.shape().cells().to_vec(),
            })
        });

        let hold_available = session.hold_available();

        let upcoming_pieces = match (session.piece_queue(), session.piece_catalog()) {
            (Some(queue), Some(catalog)) => queue
                .preview(5)
                .map(|piece_id| {
                    let definition = catalog
                        .get(piece_id)
                        .expect("queued piece IDs must exist in the catalog");

                    PiecePreviewView {
                        piece_id: definition.id().to_owned(),
                        name: definition.name().to_owned(),
                        cells: definition.shape().cells().to_vec(),
                    }
                })
                .collect(),

            _ => Vec::new(),
        };

        Self {
            board,
            active_piece,
            ghost_piece,
            upcoming_pieces,
            score: session.score().total_score(),
            level: session.level(),
            status: session.status(),
            held_piece,
            hold_available,
        }
    }

    pub fn board(&self) -> &BoardView {
        &self.board
    }

    /// Returns the board dimensions.
    ///
    /// This convenience method is retained for compatibility.
    pub const fn board_size(&self) -> BoardSize {
        self.board.size()
    }

    pub fn active_piece(&self) -> Option<&ActivePieceView> {
        self.active_piece.as_ref()
    }

    pub fn upcoming_pieces(&self) -> &[PiecePreviewView] {
        &self.upcoming_pieces
    }

    /// Returns the held piece, if the hold slot is occupied.
    pub fn held_piece(&self) -> Option<&PiecePreviewView> {
        self.held_piece.as_ref()
    }

    /// Returns whether the current piece can still be held.
    pub const fn hold_available(&self) -> bool {
        self.hold_available
    }

    pub const fn score(&self) -> u64 {
        self.score
    }

    pub const fn level(&self) -> u32 {
        self.level
    }

    pub const fn status(&self) -> GameSessionStatus {
        self.status
    }

    pub fn ghost_piece(&self) -> Option<&GhostPieceView> {
        self.ghost_piece.as_ref()
    }
}

/// An immutable snapshot of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardView {
    size: BoardSize,
    cells: Vec<BoardCellView>,
}

impl BoardView {
    fn from_board(board: &RectangularBoard) -> Self {
        let size = board.size();
        let mut cells = Vec::with_capacity(board.cell_count());

        for y in 0..size.height() {
            for x in 0..size.width() {
                let position = Position::new(x as i32, y as i32);

                let board_cell = board
                    .cell(position)
                    .expect("positions within board dimensions must be valid");

                cells.push(BoardCellView {
                    position,
                    occupied: board_cell.is_occupied(),
                    piece_id: board_cell.tag().map(str::to_owned),
                    outline_edges: [false; 4],
                });
            }
        }

        let mut view = Self { size, cells };

        for y in 0..size.height() {
            for x in 0..size.width() {
                let index = y * size.width() + x;

                if !view.cells[index].occupied {
                    continue;
                }

                let top = y == 0 || !view.cells[index - size.width()].occupied;
                let right = x + 1 == size.width() || !view.cells[index + 1].occupied;
                let bottom = y + 1 == size.height() || !view.cells[index + size.width()].occupied;
                let left = x == 0 || !view.cells[index - 1].occupied;

                view.cells[index].outline_edges = [top, right, bottom, left];
            }
        }

        view
    }

    pub const fn size(&self) -> BoardSize {
        self.size
    }

    /// Returns every board cell in row-major order.
    pub fn cells(&self) -> &[BoardCellView] {
        &self.cells
    }

    /// Returns the cell at a position, or `None` if outside the board.
    pub fn cell_at(&self, position: Position) -> Option<&BoardCellView> {
        if position.x < 0 || position.y < 0 {
            return None;
        }

        let x = position.x as usize;
        let y = position.y as usize;

        if x >= self.size.width() || y >= self.size.height() {
            return None;
        }

        self.cells.get(y * self.size.width() + x)
    }
}

/// Presentation data for one board cell.
/// Presentation data for one board cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardCellView {
    position: Position,
    occupied: bool,
    piece_id: Option<String>,
    outline_edges: [bool; 4],
}

impl BoardCellView {
    pub const fn position(&self) -> Position {
        self.position
    }

    pub const fn is_occupied(&self) -> bool {
        self.occupied
    }

    /// Returns the identifier of the piece occupying this cell.
    pub fn piece_id(&self) -> Option<&str> {
        self.piece_id.as_deref()
    }

    pub const fn outline_edges(&self) -> [bool; 4] {
        self.outline_edges
    }
}

/// Presentation data for the currently controlled piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivePieceView {
    piece_id: String,
    name: String,
    position: Position,
    cells: Vec<Position>,
    orientation: PieceOrientation,
}

impl ActivePieceView {
    pub fn piece_id(&self) -> &str {
        &self.piece_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn position(&self) -> Position {
        self.position
    }

    pub fn cells(&self) -> &[Position] {
        &self.cells
    }

    pub const fn orientation(&self) -> PieceOrientation {
        self.orientation
    }
}

/// Presentation data for the projected landing position of the active piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostPieceView {
    piece_id: String,
    positions: Vec<Position>,
}

impl GhostPieceView {
    pub fn piece_id(&self) -> &str {
        &self.piece_id
    }

    /// Returns the ghost piece's board-space positions.
    pub fn positions(&self) -> &[Position] {
        &self.positions
    }
}

/// Presentation data for an upcoming piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiecePreviewView {
    piece_id: String,
    name: String,
    cells: Vec<Position>,
}

impl PiecePreviewView {
    pub fn piece_id(&self) -> &str {
        &self.piece_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn cells(&self) -> &[Position] {
        &self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrux_spatial::BoardSize;

    fn test_board() -> RectangularBoard {
        RectangularBoard::new(BoardSize::new(4, 3).unwrap()).unwrap()
    }

    #[test]
    fn board_view_preserves_dimensions() {
        let board = test_board();
        let view = BoardView::from_board(&board);

        assert_eq!(view.size().width(), 4);
        assert_eq!(view.size().height(), 3);
    }

    #[test]
    fn board_view_contains_every_position_exactly_once() {
        let board = test_board();
        let view = BoardView::from_board(&board);

        assert_eq!(view.cells().len(), 12);

        for y in 0..3 {
            for x in 0..4 {
                let position = Position::new(x, y);

                assert_eq!(
                    view.cells()
                        .iter()
                        .filter(|cell| cell.position() == position)
                        .count(),
                    1
                );
            }
        }
    }

    #[test]
    fn new_board_view_cells_are_empty() {
        let board = test_board();
        let view = BoardView::from_board(&board);

        assert!(view.cells().iter().all(|cell| !cell.is_occupied()));
    }

    #[test]
    fn board_view_represents_occupied_cells() {
        let mut board = test_board();
        let occupied_position = Position::new(2, 1);

        board.occupy(occupied_position).unwrap();

        let view = BoardView::from_board(&board);

        assert!(view.cell_at(occupied_position).unwrap().is_occupied());
        assert!(!view.cell_at(Position::new(1, 1)).unwrap().is_occupied());
    }

    #[test]
    fn board_view_returns_none_for_out_of_bounds_positions() {
        let board = test_board();
        let view = BoardView::from_board(&board);

        assert!(view.cell_at(Position::new(-1, 0)).is_none());
        assert!(view.cell_at(Position::new(4, 0)).is_none());
        assert!(view.cell_at(Position::new(0, 3)).is_none());
    }

    #[test]
    fn creating_board_view_does_not_modify_board() {
        let mut board = test_board();
        board.occupy(Position::new(2, 1)).unwrap();

        let original_board = board.clone();

        let _view = BoardView::from_board(&board);

        assert_eq!(board, original_board);
    }

    #[test]
    fn board_view_preserves_piece_identifiers() {
        let mut board = test_board();
        let position = Position::new(2, 1);

        board.occupy_with_tag(position, "T").unwrap();

        let view = BoardView::from_board(&board);

        assert_eq!(view.cell_at(position).unwrap().piece_id(), Some("T"));

        assert_eq!(view.cell_at(Position::new(1, 1)).unwrap().piece_id(), None);
    }

    #[test]
    fn board_view_outlines_connected_regions_independently_of_piece_type() {
        let mut board = test_board();

        // A connected 2x2 region made from four different piece types.
        board.occupy_with_tag(Position::new(0, 0), "T").unwrap();
        board.occupy_with_tag(Position::new(1, 0), "I").unwrap();
        board.occupy_with_tag(Position::new(0, 1), "O").unwrap();
        board.occupy_with_tag(Position::new(1, 1), "J").unwrap();

        // A separate occupied cell, with an empty column between the regions.
        board.occupy_with_tag(Position::new(3, 1), "Z").unwrap();

        let view = BoardView::from_board(&board);

        // Top-left cell of the 2x2 region.
        assert_eq!(
            view.cell_at(Position::new(0, 0)).unwrap().outline_edges(),
            [true, false, false, true]
        );

        // Top-right cell.
        assert_eq!(
            view.cell_at(Position::new(1, 0)).unwrap().outline_edges(),
            [true, true, false, false]
        );

        // Bottom-left cell.
        assert_eq!(
            view.cell_at(Position::new(0, 1)).unwrap().outline_edges(),
            [false, false, true, true]
        );

        // Bottom-right cell.
        assert_eq!(
            view.cell_at(Position::new(1, 1)).unwrap().outline_edges(),
            [false, true, true, false]
        );

        // The isolated cell has all four edges outlined.
        assert_eq!(
            view.cell_at(Position::new(3, 1)).unwrap().outline_edges(),
            [true, true, true, true]
        );

        // Empty cells must not have outline edges.
        assert_eq!(
            view.cell_at(Position::new(2, 1)).unwrap().outline_edges(),
            [false; 4]
        );
    }
}
