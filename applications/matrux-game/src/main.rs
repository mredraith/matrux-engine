use matrux_game::Application;

fn main() {
    let application = Application::new(12345).expect("failed to initialize Matrux Engine");

    let session = application.session();

    println!("Matrux Engine initialized");
    println!(
        "Board: {} x {}",
        session.board().size().width(),
        session.board().size().height()
    );
    println!("Status: {:?}", session.status());
    println!("Score: {}", session.score().total_score());

    if let Some(active_piece) = session.active_piece() {
        println!("Active piece: {}", active_piece.piece().piece_id());
    }

    if let Some(queue) = session.piece_queue() {
        let preview: Vec<&str> = queue.preview(5).collect();
        println!("Piece queue: {:?}", preview);
    }
}
