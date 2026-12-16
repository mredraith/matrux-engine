use matrux_game::{Application, GameView, Renderer};
use matrux_spatial::Position;
use std::convert::Infallible;

struct ConsoleRenderer;

impl Renderer for ConsoleRenderer {
    type Error = Infallible;

    fn render(&mut self, view: &GameView) -> Result<(), Self::Error> {
        println!("Matrux Engine initialized");
        println!(
            "Board: {} x {}",
            view.board().size().width(),
            view.board().size().height()
        );
        println!("Status: {:?}", view.status());
        println!("Score: {}", view.score());

        if let Some(active_piece) = view.active_piece() {
            println!("Active piece: {}", active_piece.piece_id());
        }

        let preview: Vec<&str> = view
            .upcoming_pieces()
            .iter()
            .map(|piece| piece.piece_id())
            .collect();

        println!("Piece queue: {:?}", preview);
        println!("Board view:");
        println!("{}", render_board(view));

        Ok(())
    }
}

/// Produces a text representation of the board.
///
/// Locked cells and the active piece are displayed separately.
/// The active piece is overlaid for presentation only; the board
/// snapshot itself is never modified.
fn render_board(view: &GameView) -> String {
    let size = view.board().size();
    let mut output = String::new();

    let active_symbol = view
        .active_piece()
        .map(|piece| piece.piece_id().chars().next().unwrap_or('?'));

    for y in 0..size.height() {
        for x in 0..size.width() {
            let position = Position::new(x as i32, y as i32);

            let is_active = view.active_piece().is_some_and(|piece| {
                piece.cells().iter().any(|cell| {
                    piece.position().x.checked_add(cell.x) == Some(position.x)
                        && piece.position().y.checked_add(cell.y) == Some(position.y)
                })
            });

            let is_locked = view
                .board()
                .cell_at(position)
                .is_some_and(|cell| cell.is_occupied());

            let symbol = if is_active {
                active_symbol.unwrap_or('?')
            } else if is_locked {
                '#'
            } else {
                '.'
            };

            output.push(symbol);
        }

        if y + 1 < size.height() {
            output.push('\n');
        }
    }

    output
}

fn main() {
    let mut seed_bytes = [0u8; 8];

    getrandom::fill(&mut seed_bytes).expect("failed to obtain random seed from operating system");

    let seed = u64::from_ne_bytes(seed_bytes);

    println!("Random seed: {seed}");

    let application = Application::new(seed).expect("failed to initialize Matrux Engine");

    let view = application.view();
    let mut renderer = ConsoleRenderer;

    renderer.render(&view).expect("failed to render game");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_board_has_the_configured_dimensions() {
        let application = Application::new(12345).unwrap();
        let view = application.view();

        let rendered = render_board(&view);
        let rows: Vec<&str> = rendered.lines().collect();

        assert_eq!(rows.len(), view.board().size().height());

        assert!(
            rows.iter()
                .all(|row| row.len() == view.board().size().width())
        );
    }

    #[test]
    fn rendered_board_displays_the_active_piece() {
        let application = Application::new(12345).unwrap();
        let view = application.view();

        let active_piece = view.active_piece().unwrap();
        let expected_cells = active_piece.cells().len();
        let expected_symbol = active_piece.piece_id().chars().next().unwrap_or('?');

        let rendered = render_board(&view);
        let active_cells = rendered
            .chars()
            .filter(|&cell| cell == expected_symbol)
            .count();

        assert_eq!(active_cells, expected_cells);
    }

    #[test]
    fn rendering_does_not_modify_the_game_view() {
        let application = Application::new(12345).unwrap();
        let view = application.view();
        let original_view = view.clone();

        let _rendered = render_board(&view);

        assert_eq!(view, original_view);
    }
}
