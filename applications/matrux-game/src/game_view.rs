use matrux_gameplay::{GameSession, GameSessionStatus};
use matrux_pieces::PieceOrientation;
use matrux_spatial::{BoardSize, Position};

/// An immutable snapshot of the current game state.
///
/// This contains presentation data only. Modifying the snapshot
/// cannot modify the underlying gameplay session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameView {
    board_size: BoardSize,
    occupied_cells: Vec<Position>,
    active_piece: Option<ActivePieceView>,
    upcoming_pieces: Vec<PiecePreviewView>,
    score: u64,
    level: u32,
    status: GameSessionStatus,
}

impl GameView {
    /// Creates a presentation snapshot from a gameplay session.
    pub(crate) fn from_session(session: &GameSession) -> Self {
        let board = session.board();
        let size = board.size();

        let mut occupied_cells = Vec::new();

        for y in 0..size.height() {
            for x in 0..size.width() {
                let position = Position::new(x as i32, y as i32);

                if board
                    .is_occupied(position)
                    .expect("positions within board dimensions must be valid")
                {
                    occupied_cells.push(position);
                }
            }
        }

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
            board_size: size,
            occupied_cells,
            active_piece,
            upcoming_pieces,
            score: session.score().total_score(),
            level: session.level(),
            status: session.status(),
        }
    }

    pub const fn board_size(&self) -> BoardSize {
        self.board_size
    }

    pub fn occupied_cells(&self) -> &[Position] {
        &self.occupied_cells
    }

    pub fn active_piece(&self) -> Option<&ActivePieceView> {
        self.active_piece.as_ref()
    }

    pub fn upcoming_pieces(&self) -> &[PiecePreviewView] {
        &self.upcoming_pieces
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
