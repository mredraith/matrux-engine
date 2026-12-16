use matrux_game::Application;

fn main() {
    let application = Application::new(12345).expect("failed to initialize Matrux Engine");

    let view = application.view();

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
}
