use std::collections::VecDeque;

/// A FIFO queue of piece definition IDs.
///
/// The queue stores IDs rather than piece definitions so that piece
/// definitions remain owned by the piece catalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PieceQueue {
    entries: VecDeque<String>,
}

impl PieceQueue {
    /// Creates an empty piece queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a queue from an iterator of piece IDs.
    pub fn from_ids<I, S>(ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            entries: ids.into_iter().map(Into::into).collect(),
        }
    }

    /// Adds a piece ID to the back of the queue.
    pub fn push(&mut self, id: impl Into<String>) {
        self.entries.push_back(id.into());
    }

    /// Removes and returns the next piece ID.
    pub fn pop(&mut self) -> Option<String> {
        self.entries.pop_front()
    }

    /// Returns the next piece ID without removing it.
    pub fn front(&self) -> Option<&str> {
        self.entries.front().map(String::as_str)
    }

    /// Returns the piece ID at a zero-based queue position.
    ///
    /// Position zero represents the next piece to be used.
    pub fn get(&self, index: usize) -> Option<&str> {
        self.entries.get(index).map(String::as_str)
    }

    /// Returns an iterator over the first `count` queued piece IDs.
    pub fn preview(&self, count: usize) -> impl Iterator<Item = &str> {
        self.entries.iter().take(count).map(String::as_str)
    }

    /// Returns the number of queued pieces.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes every queued piece.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_empty_queue() {
        let queue = PieceQueue::new();

        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.front(), None);
    }

    #[test]
    fn creates_queue_from_ids() {
        let queue = PieceQueue::from_ids(["I", "O", "T"]);

        assert_eq!(queue.len(), 3);
        assert_eq!(queue.front(), Some("I"));
        assert_eq!(queue.get(1), Some("O"));
        assert_eq!(queue.get(2), Some("T"));
    }

    #[test]
    fn pushes_and_pops_in_fifo_order() {
        let mut queue = PieceQueue::new();

        queue.push("I");
        queue.push("O");
        queue.push("T");

        assert_eq!(queue.pop().as_deref(), Some("I"));
        assert_eq!(queue.pop().as_deref(), Some("O"));
        assert_eq!(queue.pop().as_deref(), Some("T"));
        assert_eq!(queue.pop(), None);
        assert!(queue.is_empty());
    }

    #[test]
    fn preview_does_not_modify_queue() {
        let queue = PieceQueue::from_ids(["I", "O", "T", "S"]);

        let preview: Vec<&str> = queue.preview(3).collect();

        assert_eq!(preview, vec!["I", "O", "T"]);
        assert_eq!(queue.len(), 4);
        assert_eq!(queue.front(), Some("I"));
    }

    #[test]
    fn preview_can_request_more_than_queue_contains() {
        let queue = PieceQueue::from_ids(["I", "O"]);

        let preview: Vec<&str> = queue.preview(5).collect();

        assert_eq!(preview, vec!["I", "O"]);
    }

    #[test]
    fn supports_repeated_piece_ids() {
        let queue = PieceQueue::from_ids(["I", "I", "O"]);

        assert_eq!(queue.get(0), Some("I"));
        assert_eq!(queue.get(1), Some("I"));
        assert_eq!(queue.get(2), Some("O"));
    }

    #[test]
    fn clear_removes_all_entries() {
        let mut queue = PieceQueue::from_ids(["I", "O", "T"]);

        queue.clear();

        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.pop(), None);
    }
}
