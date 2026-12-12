use std::collections::HashSet;
use std::fmt;

use crate::PieceQueue;

/// A small deterministic random-number generator using SplitMix64.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Creates a random-number generator from a seed.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Returns the next deterministic 64-bit random value.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);

        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        value ^ (value >> 31)
    }

    /// Returns a uniformly distributed value in `0..upper_exclusive`.
    ///
    /// Returns `None` if the upper bound is zero.
    pub fn range(&mut self, upper_exclusive: u64) -> Option<u64> {
        if upper_exclusive == 0 {
            return None;
        }

        // Rejection sampling avoids modulo bias.
        let threshold = upper_exclusive.wrapping_neg() % upper_exclusive;

        loop {
            let value = self.next_u64();

            if value >= threshold {
                return Some(value % upper_exclusive);
            }
        }
    }
}

/// Defines a strategy for generating piece IDs.
///
/// Strategies receive the random-number generator rather than owning one.
/// This allows a generator to control and reproduce the complete sequence.
pub trait PieceGenerationStrategy {
    /// Produces the next piece ID.
    fn next_piece_id(&mut self, rng: &mut SeededRng) -> String;
}

impl<T> PieceGenerationStrategy for Box<T>
where
    T: PieceGenerationStrategy + ?Sized,
{
    fn next_piece_id(&mut self, rng: &mut SeededRng) -> String {
        (**self).next_piece_id(rng)
    }
}

/// Errors that can occur when creating a seven-bag strategy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SevenBagError {
    EmptyPieceSet,
    DuplicatePieceId(String),
    InvalidPieceCount { actual: usize },
}

impl fmt::Display for SevenBagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPieceSet => {
                write!(f, "a seven-bag strategy requires at least one piece ID")
            }
            Self::DuplicatePieceId(id) => {
                write!(f, "duplicate piece ID in seven-bag configuration: {id}")
            }
            Self::InvalidPieceCount { actual } => {
                write!(
                    f,
                    "a seven-bag requires exactly 7 piece IDs, received {actual}"
                )
            }
        }
    }
}

impl std::error::Error for SevenBagError {}

/// A bag-based strategy that shuffles every configured piece ID.
///
/// Every configured ID appears exactly once in each bag. A new bag is
/// shuffled only after the previous bag has been exhausted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SevenBag {
    piece_ids: Vec<String>,
    remaining: Vec<String>,
}

impl SevenBag {
    /// Creates a bag strategy from a collection of unique piece IDs.
    pub fn new<I, S>(piece_ids: I) -> Result<Self, SevenBagError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let piece_ids: Vec<String> = piece_ids.into_iter().map(Into::into).collect();

        if piece_ids.is_empty() {
            return Err(SevenBagError::EmptyPieceSet);
        }

        let mut seen = HashSet::with_capacity(piece_ids.len());

        for id in &piece_ids {
            if !seen.insert(id.as_str()) {
                return Err(SevenBagError::DuplicatePieceId(id.clone()));
            }
        }

        if piece_ids.len() != 7 {
            return Err(SevenBagError::InvalidPieceCount {
                actual: piece_ids.len(),
            });
        }

        Ok(Self {
            piece_ids,
            remaining: Vec::new(),
        })
    }

    /// Returns the configured piece IDs.
    pub fn piece_ids(&self) -> &[String] {
        &self.piece_ids
    }

    /// Returns how many pieces remain in the current bag.
    pub fn remaining_in_bag(&self) -> usize {
        self.remaining.len()
    }

    fn refill(&mut self, rng: &mut SeededRng) {
        self.remaining.clone_from(&self.piece_ids);

        // Fisher-Yates shuffle.
        for index in (1..self.remaining.len()).rev() {
            let swap_index =
                rng.range((index + 1) as u64)
                    .expect("the shuffle range is always nonzero") as usize;

            self.remaining.swap(index, swap_index);
        }
    }
}

impl PieceGenerationStrategy for SevenBag {
    fn next_piece_id(&mut self, rng: &mut SeededRng) -> String {
        if self.remaining.is_empty() {
            self.refill(rng);
        }

        self.remaining
            .pop()
            .expect("a configured seven-bag is never empty after refilling")
    }
}

/// Combines a seeded random-number generator with a generation strategy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceGenerator<S> {
    rng: SeededRng,
    strategy: S,
}

impl<S> PieceGenerator<S>
where
    S: PieceGenerationStrategy,
{
    /// Creates a generator using the supplied seed and strategy.
    pub const fn new(seed: u64, strategy: S) -> Self {
        Self {
            rng: SeededRng::new(seed),
            strategy,
        }
    }

    /// Generates the next piece ID.
    pub fn next_piece_id(&mut self) -> String {
        self.strategy.next_piece_id(&mut self.rng)
    }

    /// Generates `count` piece IDs and appends them to a queue.
    pub fn fill_queue(&mut self, queue: &mut PieceQueue, count: usize) {
        for _ in 0..count {
            queue.push(self.next_piece_id());
        }
    }

    /// Returns a reference to the generation strategy.
    pub fn strategy(&self) -> &S {
        &self.strategy
    }

    /// Returns a mutable reference to the generation strategy.
    pub fn strategy_mut(&mut self) -> &mut S {
        &mut self.strategy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_seven_bag() -> SevenBag {
        SevenBag::new(["I", "O", "T", "S", "Z", "J", "L"]).unwrap()
    }

    fn generate_sequence(seed: u64, count: usize) -> Vec<String> {
        let mut generator = PieceGenerator::new(seed, make_seven_bag());

        (0..count).map(|_| generator.next_piece_id()).collect()
    }

    #[test]
    fn seeded_rng_produces_known_splitmix64_value() {
        let mut rng = SeededRng::new(0);

        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAFu64);
    }

    #[test]
    fn seeded_rng_is_reproducible() {
        let mut first = SeededRng::new(12345);
        let mut second = SeededRng::new(12345);

        for _ in 0..100 {
            assert_eq!(first.next_u64(), second.next_u64());
        }
    }

    #[test]
    fn seeded_rng_range_stays_within_bounds() {
        let mut rng = SeededRng::new(42);

        for _ in 0..1000 {
            let value = rng.range(7).unwrap();
            assert!(value < 7);
        }
    }

    #[test]
    fn seeded_rng_rejects_zero_range() {
        let mut rng = SeededRng::new(42);

        assert_eq!(rng.range(0), None);
    }

    #[test]
    fn rejects_empty_piece_set() {
        assert_eq!(
            SevenBag::new(Vec::<String>::new()),
            Err(SevenBagError::EmptyPieceSet)
        );
    }

    #[test]
    fn rejects_duplicate_piece_ids() {
        assert_eq!(
            SevenBag::new(["I", "O", "I"]),
            Err(SevenBagError::DuplicatePieceId("I".to_owned()))
        );
    }

    #[test]
    fn accepts_custom_seven_piece_sets() {
        let bag = SevenBag::new(["A", "B", "C", "D", "E", "F", "G"]).unwrap();

        assert_eq!(
            bag.piece_ids(),
            &[
                "A".to_owned(),
                "B".to_owned(),
                "C".to_owned(),
                "D".to_owned(),
                "E".to_owned(),
                "F".to_owned(),
                "G".to_owned(),
            ]
        );
    }

    #[test]
    fn rejects_piece_sets_that_do_not_contain_seven_ids() {
        assert_eq!(
            SevenBag::new(["A", "B", "C"]),
            Err(SevenBagError::InvalidPieceCount { actual: 3 })
        );
    }

    #[test]
    fn each_bag_contains_every_piece_exactly_once() {
        let mut generator = PieceGenerator::new(123, make_seven_bag());

        for _ in 0..5 {
            let bag: Vec<String> = (0..7).map(|_| generator.next_piece_id()).collect();

            let unique: HashSet<&str> = bag.iter().map(String::as_str).collect();

            assert_eq!(bag.len(), 7);
            assert_eq!(unique.len(), 7);

            for id in ["I", "O", "T", "S", "Z", "J", "L"] {
                assert!(unique.contains(id));
            }
        }
    }

    #[test]
    fn same_seed_produces_same_piece_sequence() {
        assert_eq!(generate_sequence(9876, 100), generate_sequence(9876, 100));
    }

    #[test]
    fn generator_tracks_remaining_pieces_in_current_bag() {
        let mut generator = PieceGenerator::new(42, make_seven_bag());

        assert_eq!(generator.strategy().remaining_in_bag(), 0);

        generator.next_piece_id();

        assert_eq!(generator.strategy().remaining_in_bag(), 6);

        for _ in 0..6 {
            generator.next_piece_id();
        }

        assert_eq!(generator.strategy().remaining_in_bag(), 0);
    }

    #[test]
    fn fills_queue_with_generated_pieces() {
        let mut generator = PieceGenerator::new(42, make_seven_bag());
        let mut queue = PieceQueue::new();

        generator.fill_queue(&mut queue, 10);

        assert_eq!(queue.len(), 10);

        let queued: Vec<&str> = queue.preview(10).collect();
        let expected = generate_sequence(42, 10);

        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();

        assert_eq!(queued, expected);
    }

    #[test]
    fn filling_queue_does_not_remove_existing_entries() {
        let mut generator = PieceGenerator::new(42, make_seven_bag());
        let mut queue = PieceQueue::from_ids(["CUSTOM"]);

        generator.fill_queue(&mut queue, 3);

        assert_eq!(queue.len(), 4);
        assert_eq!(queue.front(), Some("CUSTOM"));
    }

    #[test]
    fn filling_queue_with_zero_count_does_nothing() {
        let mut generator = PieceGenerator::new(42, make_seven_bag());
        let mut queue = PieceQueue::new();

        generator.fill_queue(&mut queue, 0);

        assert!(queue.is_empty());
        assert_eq!(generator.strategy().remaining_in_bag(), 0);
    }

    #[test]
    fn queue_pop_returns_generated_pieces_in_order() {
        let mut generator = PieceGenerator::new(42, make_seven_bag());
        let mut queue = PieceQueue::new();

        generator.fill_queue(&mut queue, 5);

        let expected = generate_sequence(42, 5);

        for expected_id in expected {
            assert_eq!(queue.pop(), Some(expected_id));
        }

        assert!(queue.is_empty());
    }
}
