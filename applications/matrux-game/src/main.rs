fn main() {
    let mut seed_bytes = [0u8; 8];

    getrandom::fill(&mut seed_bytes).expect("failed to obtain random seed from operating system");

    let seed = u64::from_ne_bytes(seed_bytes);

    println!("Random seed: {seed}");

    matrux_game::run_windowed(seed).expect("failed to run Matrux Engine");
}
