/// "srs.rs" is a very funny name
use matrux_spatial::Position;

use crate::{
    PieceOrientation, RotationDirection, RotationPivot, RotationRule, RotationSystem,
    RotationTransition,
};

/// Returns the standard SRS rotation system for a standard tetromino ID.
///
/// Supported IDs are I, O, T, S, Z, J, and L.
/// Kick offsets use the engine's coordinate convention: positive Y is down.
pub fn standard_srs_rotation_system(piece_id: &str) -> Option<RotationSystem> {
    const ZERO: (i32, i32) = (0, 0);

    const JLSTZ_KICKS: [[(i32, i32); 5]; 8] = [
        // 0 -> R
        [ZERO, (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        // R -> 0
        [ZERO, (1, 0), (1, 1), (0, -2), (1, -2)],
        // R -> 2
        [ZERO, (1, 0), (1, 1), (0, -2), (1, -2)],
        // 2 -> R
        [ZERO, (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        // 2 -> L
        [ZERO, (1, 0), (1, -1), (0, 2), (1, 2)],
        // L -> 2
        [ZERO, (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        // L -> 0
        [ZERO, (-1, 0), (-1, 1), (0, -2), (-1, -2)],
        // 0 -> L
        [ZERO, (1, 0), (1, -1), (0, 2), (1, 2)],
    ];

    const I_KICKS: [[(i32, i32); 5]; 8] = [
        // 0 -> R
        [ZERO, (-2, 0), (1, 0), (-2, 1), (1, -2)],
        // R -> 0
        [ZERO, (2, 0), (-1, 0), (2, -1), (-1, 2)],
        // R -> 2
        [ZERO, (-1, 0), (2, 0), (-1, -2), (2, 1)],
        // 2 -> R
        [ZERO, (1, 0), (-2, 0), (1, 2), (-2, -1)],
        // 2 -> L
        [ZERO, (2, 0), (-1, 0), (2, -1), (-1, 2)],
        // L -> 2
        [ZERO, (-2, 0), (1, 0), (-2, 1), (1, -2)],
        // L -> 0
        [ZERO, (1, 0), (-2, 0), (1, 2), (-2, -1)],
        // 0 -> L
        [ZERO, (-1, 0), (2, 0), (-1, -2), (2, 1)],
    ];

    const O_KICKS: [[(i32, i32); 5]; 8] = [[ZERO; 5]; 8];

    let (pivot, kick_sets) = match piece_id {
        "I" => (RotationPivot::new(4, 3), I_KICKS),
        "O" => (RotationPivot::new(2, 2), O_KICKS),
        "T" | "S" | "Z" | "J" | "L" => (RotationPivot::new(3, 3), JLSTZ_KICKS),
        _ => return None,
    };

    let transitions = [
        (PieceOrientation::Orientation0, RotationDirection::Clockwise),
        (
            PieceOrientation::Orientation90,
            RotationDirection::CounterClockwise,
        ),
        (
            PieceOrientation::Orientation90,
            RotationDirection::Clockwise,
        ),
        (
            PieceOrientation::Orientation180,
            RotationDirection::CounterClockwise,
        ),
        (
            PieceOrientation::Orientation180,
            RotationDirection::Clockwise,
        ),
        (
            PieceOrientation::Orientation270,
            RotationDirection::CounterClockwise,
        ),
        (
            PieceOrientation::Orientation270,
            RotationDirection::Clockwise,
        ),
        (
            PieceOrientation::Orientation0,
            RotationDirection::CounterClockwise,
        ),
    ];

    let rules = transitions
        .into_iter()
        .zip(kick_sets)
        .map(|((orientation, direction), kicks)| {
            let transition = RotationTransition::new(orientation, direction);

            let kicks = kicks
                .into_iter()
                .map(|(x, y)| Position::new(x, y))
                .collect();

            RotationRule::new(transition, pivot, kicks)
        })
        .collect();

    Some(RotationSystem::new(rules).expect("built-in SRS transitions must be unique"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_rotation_systems_for_all_seven_standard_pieces() {
        for piece_id in ["I", "O", "T", "S", "Z", "J", "L"] {
            let system = standard_srs_rotation_system(piece_id)
                .expect("standard piece should have an SRS rotation system");

            assert_eq!(system.rules().len(), 8);
        }
    }

    #[test]
    fn returns_none_for_unknown_piece_ids() {
        assert!(standard_srs_rotation_system("unknown").is_none());
    }

    #[test]
    fn jltsz_pieces_share_their_rotation_pivot() {
        for piece_id in ["T", "S", "Z", "J", "L"] {
            let system = standard_srs_rotation_system(piece_id).unwrap();

            assert!(
                system
                    .rules()
                    .iter()
                    .all(|rule| rule.pivot() == RotationPivot::new(3, 3))
            );
        }
    }

    #[test]
    fn i_piece_uses_its_own_pivot() {
        let system = standard_srs_rotation_system("I").unwrap();

        assert!(
            system
                .rules()
                .iter()
                .all(|rule| rule.pivot() == RotationPivot::new(4, 3))
        );
    }

    #[test]
    fn o_piece_uses_its_own_pivot_and_does_not_kick() {
        let system = standard_srs_rotation_system("O").unwrap();

        assert!(
            system
                .rules()
                .iter()
                .all(|rule| rule.pivot() == RotationPivot::new(2, 2))
        );

        assert!(
            system
                .rules()
                .iter()
                .all(|rule| rule.kicks().iter().all(|kick| *kick == Position::new(0, 0)))
        );
    }

    #[test]
    fn jltsz_clockwise_spawn_transition_uses_downward_coordinates() {
        let system = standard_srs_rotation_system("T").unwrap();

        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let rule = system.rule(transition).unwrap();

        assert_eq!(
            rule.kicks(),
            &[
                Position::new(0, 0),
                Position::new(-1, 0),
                Position::new(-1, -1),
                Position::new(0, 2),
                Position::new(-1, 2),
            ]
        );
    }

    #[test]
    fn i_piece_uses_its_distinct_kick_table() {
        let system = standard_srs_rotation_system("I").unwrap();

        let transition =
            RotationTransition::new(PieceOrientation::Orientation0, RotationDirection::Clockwise);

        let rule = system.rule(transition).unwrap();

        assert_eq!(
            rule.kicks(),
            &[
                Position::new(0, 0),
                Position::new(-2, 0),
                Position::new(1, 0),
                Position::new(-2, 1),
                Position::new(1, -2),
            ]
        );
    }
}
