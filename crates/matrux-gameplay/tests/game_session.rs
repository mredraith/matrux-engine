use matrux_gameplay::{
    DropDistances, GameSession, GameSessionConfig, GameSessionLockError,
    GameSessionPieceGenerationConfigError, GameSessionQueuedSpawnError, GameSessionSpawnError,
    GameSessionStatus, GameSessionUpdateError, GameplayEvent, GravityConfig, LineClear,
    LockDelayConfig, LockDelayUpdate, PieceGenerationStrategy, ScoringConfig, SeededRng,
    SessionEndReason, SpawnError,
};
use matrux_pieces::{PieceCatalog, PieceDefinition, PieceOrientation, PieceShape};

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
        0,
    )
    .unwrap()
}

fn make_session() -> GameSession {
    GameSession::new(BoardSize::new(10, 20).unwrap(), make_config()).unwrap()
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
    PieceDefinition::new("square", "Square", make_square()).expect("valid piece definition")
}

fn make_other_definition() -> PieceDefinition {
    PieceDefinition::new(
        "other",
        "Other",
        PieceShape::new(vec![Position::new(0, 0)]).unwrap(),
    )
    .expect("valid piece definition")
}

fn make_catalog() -> PieceCatalog {
    PieceCatalog::new(vec![make_definition(), make_other_definition()]).unwrap()
}

/// A predictable strategy that cycles through a configured sequence.
struct SequenceStrategy {
    ids: Vec<String>,
    next_index: usize,
}

impl SequenceStrategy {
    fn new(ids: &[&str]) -> Self {
        assert!(!ids.is_empty());

        Self {
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            next_index: 0,
        }
    }
}

impl PieceGenerationStrategy for SequenceStrategy {
    fn next_piece_id(&mut self, _rng: &mut SeededRng) -> String {
        let id = self.ids[self.next_index % self.ids.len()].clone();
        self.next_index += 1;
        id
    }
}

fn make_generated_session(
    ids: &[&str],
    queue_size: usize,
) -> Result<GameSession, GameSessionPieceGenerationConfigError> {
    GameSession::with_piece_generation(
        BoardSize::new(10, 20).unwrap(),
        make_config(),
        make_catalog(),
        12345,
        SequenceStrategy::new(ids),
        queue_size,
    )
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
    assert_eq!(active_piece.piece().piece_id(), "square");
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
    assert_eq!(session.active_piece().unwrap().piece().piece_id(), "square");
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
        Err(GameSessionUpdateError::InvalidStatus(
            GameSessionStatus::ReadyToSpawn
        ))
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
    let mut session = GameSession::new(BoardSize::new(10, 20).unwrap(), config).unwrap();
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

fn make_expired_session() -> GameSession {
    let mut session = make_session();
    let definition = make_definition();

    // The square occupies the bottom two rows and starts grounded.
    session
        .spawn_piece(&definition, Position::new(3, 18))
        .unwrap();

    // The configured lock delay is 500 ms.
    session.update(500).unwrap();

    session
}

#[test]
fn locks_expired_piece_and_returns_to_ready_to_spawn() {
    let mut session = make_expired_session();

    let outcome = session
        .lock_active_piece(None, false, DropDistances::default())
        .unwrap();

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
    assert!(session.active_piece().is_none());

    assert!(session.board().is_occupied(Position::new(3, 18)).unwrap());
    assert!(session.board().is_occupied(Position::new(4, 18)).unwrap());
    assert!(session.board().is_occupied(Position::new(3, 19)).unwrap());
    assert!(session.board().is_occupied(Position::new(4, 19)).unwrap());

    assert_eq!(outcome.line_clear(), None);
    assert_eq!(outcome.lock_result().cleared_rows, Vec::<usize>::new());
    assert_eq!(outcome.score().unwrap().total_points, 0);
}

#[test]
fn locking_applies_drop_points_to_session_score() {
    let mut session = make_expired_session();

    let outcome = session
        .lock_active_piece(None, false, DropDistances::new(2, 3))
        .unwrap();

    let breakdown = outcome.score().unwrap();

    // Default scoring: 1 point per soft-drop cell and
    // 2 points per hard-drop cell.
    assert_eq!(breakdown.soft_drop_points, 2);
    assert_eq!(breakdown.hard_drop_points, 6);
    assert_eq!(breakdown.total_points, 8);
    assert_eq!(session.score().total_score(), 8);
}

#[test]
fn rejects_locking_before_piece_expires() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 18))
        .unwrap();

    let result = session.lock_active_piece(None, false, DropDistances::default());

    assert!(matches!(result, Err(GameSessionLockError::Piece(_))));
    assert_eq!(session.status(), GameSessionStatus::Active);
    assert!(session.board().is_empty());
    assert!(session.active_piece().is_some());
    assert_eq!(session.score().total_score(), 0);
}

#[test]
fn rejects_locking_when_session_is_not_active() {
    let mut session = make_session();

    let result = session.lock_active_piece(None, false, DropDistances::default());

    assert!(matches!(
        result,
        Err(GameSessionLockError::InvalidStatus(
            GameSessionStatus::ReadyToSpawn
        ))
    ));

    assert!(session.board().is_empty());
    assert_eq!(session.score().total_score(), 0);
}

#[test]
fn invalid_line_clear_classification_preserves_session_state() {
    let mut session = make_expired_session();

    let result =
        session.lock_active_piece(Some(LineClear::Single), false, DropDistances::default());

    assert!(matches!(result, Err(GameSessionLockError::Piece(_))));

    // The failed outcome must not commit the staged board or score.
    assert!(session.board().is_empty());
    assert_eq!(session.score().total_score(), 0);
    assert_eq!(session.status(), GameSessionStatus::Active);
    assert!(session.active_piece().is_some());

    // The same piece remains available for a valid locking operation.
    let outcome = session
        .lock_active_piece(None, false, DropDistances::default())
        .unwrap();

    assert_eq!(outcome.line_clear(), None);
    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
}

#[test]
fn successful_lock_allows_spawning_the_next_piece() {
    let mut session = make_expired_session();
    let definition = make_definition();

    session
        .lock_active_piece(None, false, DropDistances::default())
        .unwrap();

    session
        .spawn_piece(&definition, Position::new(0, 0))
        .unwrap();

    assert_eq!(session.status(), GameSessionStatus::Active);
    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(0, 0)
    );
}

#[test]
fn generated_session_starts_with_filled_queue() {
    let session = make_generated_session(&["square", "other"], 3).unwrap();

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);

    let queue = session.piece_queue().unwrap();

    assert_eq!(queue.len(), 3);
    assert_eq!(
        queue.preview(3).collect::<Vec<_>>(),
        vec!["square", "other", "square"]
    );

    assert!(session.piece_catalog().is_some());
}

#[test]
fn generated_session_spawns_next_queued_piece() {
    let mut session = make_generated_session(&["square", "other"], 3).unwrap();

    session.spawn_next_piece(Position::new(0, 0)).unwrap();

    assert_eq!(session.status(), GameSessionStatus::Active);
    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(0, 0)
    );

    let queue = session.piece_queue().unwrap();

    assert_eq!(
        queue.preview(3).collect::<Vec<_>>(),
        vec!["other", "square", "other"]
    );
}

#[test]
fn generated_queue_is_replenished_after_successful_spawn() {
    let mut session = make_generated_session(&["square", "other"], 4).unwrap();

    assert_eq!(session.piece_queue().unwrap().len(), 4);

    session.spawn_next_piece(Position::new(0, 0)).unwrap();

    assert_eq!(session.piece_queue().unwrap().len(), 4);
}

#[test]
fn generated_session_rejects_empty_catalog() {
    let result = GameSession::with_piece_generation(
        BoardSize::new(10, 20).unwrap(),
        make_config(),
        PieceCatalog::new(Vec::<PieceDefinition>::new()).unwrap(),
        12345,
        SequenceStrategy::new(&["square"]),
        3,
    );

    assert!(matches!(
        result,
        Err(GameSessionPieceGenerationConfigError::EmptyCatalog)
    ));
}

#[test]
fn generated_session_rejects_zero_queue_size() {
    let result = make_generated_session(&["square"], 0);

    assert!(matches!(
        result,
        Err(GameSessionPieceGenerationConfigError::ZeroQueueSize)
    ));
}

#[test]
fn generated_session_rejects_unknown_initial_piece_id() {
    let result = make_generated_session(&["missing"], 2);

    assert!(matches!(
        result,
        Err(GameSessionPieceGenerationConfigError::UnknownPieceId(id))
            if id == "missing"
    ));
}

#[test]
fn generated_session_rejects_unknown_later_piece_id_without_consuming_it() {
    let mut session = make_generated_session(&["square", "missing"], 1).unwrap();

    session.spawn_next_piece(Position::new(3, 18)).unwrap();

    session.update(500).unwrap();

    session
        .lock_active_piece(None, false, DropDistances::default())
        .unwrap();

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
    assert_eq!(session.piece_queue().unwrap().front(), Some("missing"));

    let result = session.spawn_next_piece(Position::new(0, 0));

    assert!(matches!(
        result,
        Err(GameSessionQueuedSpawnError::UnknownPieceId(id)) if id == "missing"
    ));

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
    assert_eq!(session.piece_queue().unwrap().front(), Some("missing"));
}

#[test]
fn generated_session_rejects_spawn_when_generation_is_not_configured() {
    let mut session = make_session();

    let result = session.spawn_next_piece(Position::new(0, 0));

    assert!(matches!(
        result,
        Err(GameSessionQueuedSpawnError::GenerationNotConfigured)
    ));
}

#[test]
fn generated_session_rejects_second_spawn_while_active() {
    let mut session = make_generated_session(&["square", "other"], 2).unwrap();

    session.spawn_next_piece(Position::new(0, 0)).unwrap();

    let result = session.spawn_next_piece(Position::new(5, 0));

    assert!(matches!(
        result,
        Err(GameSessionQueuedSpawnError::InvalidStatus(
            GameSessionStatus::Active
        ))
    ));
}

#[test]
fn failed_generated_spawn_enters_game_over_without_consuming_queue_entry() {
    let mut session = make_generated_session(&["square", "other"], 2).unwrap();

    let result = session.spawn_next_piece(Position::new(9, 0));

    assert!(matches!(
        result,
        Err(GameSessionQueuedSpawnError::Spawn(
            SpawnError::InvalidSpawnPosition(_)
        ))
    ));

    assert_eq!(session.status(), GameSessionStatus::GameOver);

    assert_eq!(session.piece_queue().unwrap().front(), Some("square"));
}

#[test]
fn pauses_and_resumes_session_before_first_spawn() {
    let mut session = make_session();

    session.pause().unwrap();

    assert_eq!(session.status(), GameSessionStatus::Paused);
    assert!(session.active_piece().is_none());

    session.resume().unwrap();

    assert_eq!(session.status(), GameSessionStatus::ReadyToSpawn);
}

#[test]
fn pauses_and_resumes_active_piece() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.pause().unwrap();

    assert_eq!(session.status(), GameSessionStatus::Paused);
    assert!(session.active_piece().is_some());

    session.resume().unwrap();

    assert_eq!(session.status(), GameSessionStatus::Active);
    assert_eq!(
        session.active_piece().unwrap().piece().position(),
        &Position::new(3, 4)
    );
}

#[test]
fn pausing_preserves_gravity_timer() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.update(400).unwrap();

    let remaining_before_pause = session.gravity_timer().remaining_ms();

    session.pause().unwrap();

    assert_eq!(
        session.gravity_timer().remaining_ms(),
        remaining_before_pause
    );

    session.resume().unwrap();

    assert_eq!(
        session.gravity_timer().remaining_ms(),
        remaining_before_pause
    );
}

#[test]
fn pausing_preserves_lock_delay_timer() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 18))
        .unwrap();

    session.update(200).unwrap();

    let accumulated_before_pause = session
        .active_piece()
        .unwrap()
        .lock_timer()
        .accumulated_ms();

    session.pause().unwrap();

    assert_eq!(
        session
            .active_piece()
            .unwrap()
            .lock_timer()
            .accumulated_ms(),
        accumulated_before_pause
    );

    session.resume().unwrap();

    assert_eq!(
        session
            .active_piece()
            .unwrap()
            .lock_timer()
            .accumulated_ms(),
        accumulated_before_pause
    );
}

#[test]
fn rejects_pausing_already_paused_session() {
    let mut session = make_session();

    session.pause().unwrap();

    assert!(matches!(
        session.pause(),
        Err(matrux_gameplay::GameSessionPauseError::InvalidStatus(
            GameSessionStatus::Paused
        ))
    ));
}

#[test]
fn rejects_resuming_session_that_is_not_paused() {
    let mut session = make_session();

    assert!(matches!(
        session.resume(),
        Err(matrux_gameplay::GameSessionPauseError::InvalidStatus(
            GameSessionStatus::ReadyToSpawn
        ))
    ));
}

#[test]
fn rejects_pausing_game_over_session() {
    let mut session = make_session();
    let definition = make_definition();

    let _ = session.spawn_piece(&definition, Position::new(9, 4));

    assert_eq!(session.status(), GameSessionStatus::GameOver);

    assert!(matches!(
        session.pause(),
        Err(matrux_gameplay::GameSessionPauseError::InvalidStatus(
            GameSessionStatus::GameOver
        ))
    ));
}

#[test]
fn update_treats_coordinate_overflow_as_blocked_gravity() {
    let config = make_config_with_lock_delay(2000);
    let mut session = GameSession::new(BoardSize::new(10, 20).unwrap(), config).unwrap();

    let definition = PieceDefinition::new(
        "overflow_piece",
        "Overflow Piece",
        PieceShape::new(vec![Position::new(0, i32::MIN + 1)]).unwrap(),
    )
    .unwrap();

    session
        .spawn_piece(&definition, Position::new(4, i32::MAX))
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
        &Position::new(4, i32::MAX)
    );
}

#[test]
fn direct_spawn_emits_piece_spawned_event() {
    let mut session = make_session();
    let definition = make_definition();
    let position = Position::new(3, 4);

    session.spawn_piece(&definition, position).unwrap();

    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::PieceSpawned {
            piece_id: "square".to_owned(),
            position,
            orientation: PieceOrientation::Orientation0,
        }]
    );
}

#[test]
fn queued_spawn_emits_piece_spawned_event() {
    let mut session = make_generated_session(&["square", "other"], 2).unwrap();
    let position = Position::new(3, 4);

    session.spawn_next_piece(position).unwrap();

    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::PieceSpawned {
            piece_id: "square".to_owned(),
            position,
            orientation: PieceOrientation::Orientation0,
        }]
    );
}

#[test]
fn failed_direct_spawn_emits_session_ended_event_with_current_score() {
    let mut session = make_expired_session();

    session
        .lock_active_piece(None, false, DropDistances::new(2, 3))
        .unwrap();

    assert_eq!(session.score().total_score(), 8);

    // Discard events from the successful spawn and lock.
    session.drain_events();

    let definition = make_definition();
    let result = session.spawn_piece(&definition, Position::new(9, 4));

    assert!(matches!(
        result,
        Err(GameSessionSpawnError::Spawn(
            SpawnError::InvalidSpawnPosition(_)
        ))
    ));

    assert_eq!(session.status(), GameSessionStatus::GameOver);
    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::SessionEnded {
            final_score: 8,
            reason: SessionEndReason::SpawnBlocked,
        }]
    );
}

#[test]
fn failed_queued_spawn_emits_session_ended_without_consuming_queue_entry() {
    let mut session = make_generated_session(&["square", "other"], 2).unwrap();

    let result = session.spawn_next_piece(Position::new(9, 0));

    assert!(matches!(
        result,
        Err(GameSessionQueuedSpawnError::Spawn(
            SpawnError::InvalidSpawnPosition(_)
        ))
    ));

    assert_eq!(session.status(), GameSessionStatus::GameOver);
    assert_eq!(session.piece_queue().unwrap().front(), Some("square"));

    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::SessionEnded {
            final_score: 0,
            reason: SessionEndReason::SpawnBlocked,
        }]
    );
}

#[test]
fn rejected_spawn_attempts_emit_no_events() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    // Remove the successful spawn event before testing the rejected attempt.
    session.drain_events();

    let result = session.spawn_piece(&definition, Position::new(5, 4));

    assert!(matches!(
        result,
        Err(GameSessionSpawnError::InvalidStatus(
            GameSessionStatus::Active
        ))
    ));

    assert!(session.drain_events().is_empty());
}

#[test]
fn successful_lock_emits_piece_locked_and_piece_scored_events() {
    let mut session = make_expired_session();

    // Discard the PieceSpawned event.
    session.drain_events();

    let outcome = session
        .lock_active_piece(None, false, DropDistances::default())
        .unwrap();

    let expected_positions = vec![
        Position::new(3, 18),
        Position::new(4, 18),
        Position::new(3, 19),
        Position::new(4, 19),
    ];

    let expected_score = outcome.score().unwrap();

    assert_eq!(
        session.drain_events(),
        vec![
            GameplayEvent::PieceLocked {
                piece_id: "square".to_owned(),
                locked_positions: expected_positions,
            },
            GameplayEvent::PieceScored {
                piece_id: "square".to_owned(),
                breakdown: expected_score,
                total_score: 0,
            },
        ]
    );
}

#[test]
fn failed_lock_emits_no_success_events() {
    let mut session = make_expired_session();

    // Discard the PieceSpawned event.
    session.drain_events();

    let result =
        session.lock_active_piece(Some(LineClear::Single), false, DropDistances::default());

    assert!(result.is_err());
    assert!(session.drain_events().is_empty());
    assert_eq!(session.status(), GameSessionStatus::Active);
    assert!(session.active_piece().is_some());
    assert!(session.board().is_empty());
}

#[test]
fn successful_lock_emits_lines_cleared_event_in_correct_order() {
    let mut session = make_session();

    let horizontal_shape = PieceShape::new((0..10).map(|x| Position::new(x, 0)).collect()).unwrap();

    let definition =
        PieceDefinition::new("horizontal", "Horizontal Bar", horizontal_shape).unwrap();

    session
        .spawn_piece(&definition, Position::new(0, 19))
        .unwrap();

    session.drain_events();
    session.update(500).unwrap();

    let outcome = session
        .lock_active_piece(Some(LineClear::Single), false, DropDistances::default())
        .unwrap();

    assert_eq!(outcome.lock_result().cleared_rows, vec![19]);

    let events = session.drain_events();

    assert!(matches!(
        events.as_slice(),
        [
            GameplayEvent::PieceLocked { piece_id, .. },
            GameplayEvent::LinesCleared {
                piece_id: cleared_piece_id,
                cleared_rows,
            },
            GameplayEvent::PieceScored {
                piece_id: scored_piece_id,
                ..
            }
        ] if piece_id == "horizontal"
            && cleared_piece_id == "horizontal"
            && cleared_rows == &vec![19]
            && scored_piece_id == "horizontal"
    ));
}

#[test]
fn pause_and_resume_emit_events_in_order() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.drain_events();

    session.pause().unwrap();
    session.resume().unwrap();

    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::SessionPaused, GameplayEvent::SessionResumed,]
    );

    assert_eq!(session.status(), GameSessionStatus::Active);
}

#[test]
fn rejected_pause_and_resume_emit_no_events() {
    let mut session = make_session();

    // A new session is ReadyToSpawn, so resuming is invalid.
    assert!(session.resume().is_err());

    // Pause succeeds once.
    session.pause().unwrap();

    // A second pause is invalid.
    assert!(session.pause().is_err());

    // Resume succeeds once.
    session.resume().unwrap();

    // A second resume is invalid.
    assert!(session.resume().is_err());

    assert_eq!(
        session.drain_events(),
        vec![GameplayEvent::SessionPaused, GameplayEvent::SessionResumed,]
    );
}

#[test]
fn soft_drop_uses_twenty_times_normal_gravity() {
    let mut session = make_session();

    session.set_soft_drop_active(true);

    assert!(session.soft_drop_active());
    assert_eq!(session.gravity_timer().config().interval_ms(), 50);
}

#[test]
fn disabling_soft_drop_restores_normal_gravity() {
    let mut session = make_session();

    session.set_soft_drop_active(true);
    session.set_soft_drop_active(false);

    assert!(!session.soft_drop_active());
    assert_eq!(session.gravity_timer().config().interval_ms(), 1000);
}

#[test]
fn entering_soft_drop_resets_gravity_timer() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.update(750).unwrap();
    session.set_soft_drop_active(true);

    assert_eq!(session.gravity_timer().remaining_ms(), 50);
}

#[test]
fn exiting_soft_drop_resets_gravity_timer() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.set_soft_drop_active(true);
    session.update(32).unwrap();

    session.set_soft_drop_active(false);

    assert_eq!(session.gravity_timer().remaining_ms(), 1000);
}

#[test]
fn setting_same_soft_drop_state_does_not_reset_timer() {
    let mut session = make_session();
    let definition = make_definition();

    session
        .spawn_piece(&definition, Position::new(3, 4))
        .unwrap();

    session.set_soft_drop_active(true);
    session.update(32).unwrap();
    session.set_soft_drop_active(true);

    assert_eq!(session.gravity_timer().remaining_ms(), 18);
}
