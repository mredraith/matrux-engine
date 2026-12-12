use matrux_gameplay::{
    GameSession, GameSessionConfig, GameSessionSpawnError, GameSessionStatus,
    GameSessionUpdateError, GravityConfig, LockDelayConfig, LockDelayUpdate, ScoringConfig,
    SpawnError,
};
use matrux_pieces::{PieceDefinition, PieceShape};
use matrux_spatial::{BoardSize, Position};

fn make_config() -> GameSessionConfig {
    make_config_with_lock_delay(500)
}

fn make_config_with_lock_delay(lock_delay_ms: u64) -> GameSessionConfig {
    GameSessionConfig::new(
        GravityConfig::new(1000).unwrap(),
        LockDelayConfig::new(lock_delay_ms, 15).unwrap(),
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

#[test]
fn update_rejects_session_without_active_piece() {
    let mut session = make_session();

    assert!(matches!(
        session.update(100),
        Err(GameSessionUpdateError::NoActivePiece)
    ));
}

#[test]
fn update_applies_automatic_gravity() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    let update = session.update(1000).unwrap();

    assert_eq!(update.gravity_steps_attempted(), 1);
    assert_eq!(update.gravity_steps_moved(), 1);
    assert!(!update.grounded());

    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 5)
    );
}

#[test]
fn update_preserves_partial_gravity_time() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    let first_update = session.update(400).unwrap();

    assert_eq!(first_update.gravity_steps_attempted(), 0);
    assert_eq!(session.gravity_timer().remaining_ms(), 600);

    let second_update = session.update(600).unwrap();

    assert_eq!(second_update.gravity_steps_attempted(), 1);
    assert_eq!(second_update.gravity_steps_moved(), 1);

    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 5)
    );
}

#[test]
fn update_reports_piece_landing() {
    let mut session = make_session();
    let definition = make_definition();

    // The piece can move down once, but will then be at the bottom.
    session
        .spawn_piece(&definition, Position::new(3, 17))
        .unwrap();

    let update = session.update(1000).unwrap();

    assert_eq!(update.gravity_steps_moved(), 1);
    assert!(update.grounded());
    assert_eq!(
        update.lock_delay(),
        LockDelayUpdate::Waiting { remaining_ms: 500 }
    );

    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 18)
    );
}

#[test]
fn update_accumulates_lock_delay_for_grounded_piece() {
    let mut session = make_session();
    let definition = make_definition();

    // This position puts the piece directly on the bottom of the board.
    session
        .spawn_piece(&definition, Position::new(3, 18))
        .unwrap();

    let first_update = session.update(250).unwrap();

    assert!(first_update.grounded());
    assert_eq!(
        first_update.lock_delay(),
        LockDelayUpdate::Waiting { remaining_ms: 250 }
    );

    let second_update = session.update(250).unwrap();

    assert!(second_update.grounded());
    assert_eq!(second_update.lock_delay(), LockDelayUpdate::Expired);
}

#[test]
fn update_reports_blocked_gravity() {
    let config = make_config_with_lock_delay(2000);
    let mut session = GameSession::new(BoardSize::new(10, 20).unwrap(), config);
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 18))
        .unwrap();

    let update = session.update(1000).unwrap();

    assert_eq!(update.gravity_steps_attempted(), 1);
    assert_eq!(update.gravity_steps_moved(), 0);
    assert!(update.grounded());

    assert_eq!(
        update.lock_delay(),
        LockDelayUpdate::Waiting { remaining_ms: 1000 }
    );

    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 18)
    );
}
