use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use prohori_core::EntrySummary;

/// Keeps the `capacity` largest entries by logical size, using O(capacity) memory.
#[derive(Debug)]
pub struct TopN {
    capacity: usize,
    heap: BinaryHeap<Reverse<BySize>>,
}

#[derive(Debug)]
struct BySize(EntrySummary);

impl PartialEq for BySize {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for BySize {}
impl PartialOrd for BySize {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for BySize {
    fn cmp(&self, other: &Self) -> Ordering {
        // Larger size ranks higher; on ties the lexicographically smaller path ranks higher.
        self.0
            .logical_bytes
            .cmp(&other.0.logical_bytes)
            .then_with(|| other.0.path.cmp(&self.0.path))
    }
}

impl TopN {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            heap: BinaryHeap::with_capacity(capacity.saturating_add(1)),
        }
    }

    /// Whether an entry of this size could currently enter the set. Lets callers
    /// skip building an `EntrySummary` (and its path string) for small entries.
    pub fn would_accept(&self, logical_bytes: u64) -> bool {
        if self.capacity == 0 {
            return false;
        }
        if self.heap.len() < self.capacity {
            return true;
        }
        self.heap
            .peek()
            .is_some_and(|Reverse(min)| logical_bytes >= min.0.logical_bytes)
    }

    pub fn offer(&mut self, entry: EntrySummary) {
        if self.capacity == 0 {
            return;
        }
        self.heap.push(Reverse(BySize(entry)));
        if self.heap.len() > self.capacity {
            self.heap.pop();
        }
    }

    pub fn merge(&mut self, other: TopN) {
        for Reverse(BySize(e)) in other.heap {
            self.offer(e);
        }
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// Entries, largest first.
    pub fn into_sorted_vec(self) -> Vec<EntrySummary> {
        let mut v: Vec<EntrySummary> = self.heap.into_iter().map(|Reverse(b)| b.0).collect();
        crate::sort_largest_first(&mut v);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prohori_core::EntryKind;

    fn e(path: &str, size: u64) -> EntrySummary {
        EntrySummary {
            path: path.into(),
            kind: EntryKind::File,
            logical_bytes: size,
            allocated_bytes: None,
            file_count: 1,
            complete: true,
        }
    }

    #[test]
    fn keeps_largest_in_order() {
        let mut t = TopN::new(3);
        for (i, s) in [5u64, 1, 9, 3, 7, 2].into_iter().enumerate() {
            t.offer(e(&format!("f{i}"), s));
        }
        let sizes: Vec<_> = t
            .into_sorted_vec()
            .iter()
            .map(|x| x.logical_bytes)
            .collect();
        assert_eq!(sizes, [9, 7, 5]);
    }

    #[test]
    fn zero_capacity_keeps_nothing() {
        let mut t = TopN::new(0);
        assert!(!t.would_accept(u64::MAX));
        t.offer(e("x", 1));
        assert!(t.is_empty());
    }

    #[test]
    fn would_accept_tracks_minimum() {
        let mut t = TopN::new(2);
        t.offer(e("a", 10));
        t.offer(e("b", 20));
        assert!(!t.would_accept(5));
        assert!(t.would_accept(10));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn ties_are_deterministic() {
        let mut t = TopN::new(2);
        t.offer(e("c", 1));
        t.offer(e("a", 1));
        t.offer(e("b", 1));
        let names: Vec<_> = t.into_sorted_vec().into_iter().map(|x| x.path).collect();
        assert_eq!(names, ["a", "b"]);
    }
}
