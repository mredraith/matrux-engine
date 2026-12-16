use matrux_game::{Application, GameView, Renderer};
use std::convert::Infallible;

struct ConsoleRenderer;

impl Renderer for ConsoleRenderer {
    type Error = Infallible;

    fn render(&mut self, view: &GameView) -> Result<(), Self::Error> {
        println!("Matrux Engine initialized");
        println!(
            "Board: {} x {}",
            view.board_size().width(),
            view.board_size().height()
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

        Ok(())
    }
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
