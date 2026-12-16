fn main() {
    matrux_game::initialize_diagnostics().expect("failed to initialize diagnostics");

    let mut seed_bytes = [0u8; 8];

    getrandom::fill(&mut seed_bytes).expect("failed to obtain random seed from operating system");

    let seed = u64::from_ne_bytes(seed_bytes);

    tracing::info!(seed, "Starting Matrux Engine");

    if let Err(error) = matrux_game::run_windowed(seed) {
        tracing::error!(
            error = %error,
            "Matrux Engine exited with an error"
        );

        std::process::exit(1);
    }
}
