use matrux_gameplay::{
    GameSession, GameSessionConfig, GameSessionSpawnError, GameSessionStatus, GravityConfig,
    LockDelayConfig, ScoringConfig, SpawnError,
};
use matrux_pieces::{PieceDefinition, PieceShape};
use matrux_spatial::{BoardSize, Position};

fn make_config() -> GameSessionConfig {
    GameSessionConfig::new(
        GravityConfig::new(1000).unwrap(),
        LockDelayConfig::new(500, 15).unwrap(),
        ScoringConfig::default(),
        1,
    )
    .unwrap()
}

fn make_session() -> GameSession {
    GameSession::new(BoardSize::new(10, 20).unwrap(), make_config())
}

fn make_square() -> PieceShape {
    PieceShape::new(vec![
        Position::new(0, 0),
        Position::new(1, 0),
        Position::new(0, 1),
        Position::new(1, 1),
    ])
    .unwrap()
}

fn make_definition() -> PieceDefinition {
    PieceDefinition::new("square", "Square", make_square())
}

#[test]
fn new_session_is_ready_to_spawn() {
    let session = make_session();

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
    assert!(session.active_piece().is_none());
    assert!(session.board().is_empty());
}

#[test]
fn successfully_spawns_piece() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    assert_eq!(session.status(), GameSessionStatus::Active);

    let active_piece = session.active_piece().unwrap();

    assert_eq!(active_piece.piece().position(), &Position::new(3, 4));
}

#[test]
fn spawning_does_not_occupy_board_cells() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    assert!(session.board().is_empty());
}

#[test]
fn rejects_spawn_outside_board_and_enters_game_over() {
    let mut session = make_session();
    let definition = make_definition();

    let result = session.spawn_piece(&definition, Position::new(9, 4));

    assert!(matches!(
        result,
        Err(GameSessionSpawnError::Spawn(
            SpawnError::InvalidSpawnPosition(_)
        ))
    ));

    assert_eq!(session.status(), GameSessionStatus::GameOver);
    assert!(session.active_piece().is_none());
    assert!(session.board().is_empty());
}

#[test]
fn rejects_second_spawn_while_piece_is_active() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    let result = session.spawn_piece(&definition, Position::new(5, 4));

    assert!(matches!(
        result,
        Err(GameSessionSpawnError::InvalidStatus(
            GameSessionStatus::Active
        ))
    ));

    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 4)
    );
}

#[test]
fn rejects_spawn_after_game_over() {
    let mut session = make_session();
    let definition = make_definition();

    let _ = session.spawn_piece(&definition, Position::new(9, 4));

    let result = session.spawn_piece(&definition, Position::new(3, 4));

    assert!(matches!(
        result,
        Err(GameSessionSpawnError::InvalidStatus(
            GameSessionStatus::GameOver
        ))
    ));
}
