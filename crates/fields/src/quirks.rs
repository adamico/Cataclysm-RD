//! **Quirks** of the Baseline that Fields reproduces on purpose.

/// A priority queue that keeps the Baseline's tie order: the C++ standard
/// library's binary heap, sift for sift.
///
/// Spreading a field outward pops points of equal distance in heap order and
/// then picks among them at random, so the order of ties is observable.
/// Rust's `BinaryHeap` sifts differently, so it would break **Gameplay
/// equivalence**.
pub struct LibstdcxxPriorityQueue<T, F: Fn(&T, &T) -> bool> {
    heap: Vec<T>,
    sorts_below: F,
}

impl<T: Clone, F: Fn(&T, &T) -> bool> LibstdcxxPriorityQueue<T, F> {
    /// An empty queue. `sorts_below(a, b)` is true when `a` has lower priority
    /// than `b`; the top is the element of highest priority.
    pub fn new(sorts_below: F) -> Self {
        Self {
            heap: Vec::new(),
            sorts_below,
        }
    }
    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }
    /// How many elements it holds.
    pub fn len(&self) -> usize {
        self.heap.len()
    }
    /// The element of highest priority.
    ///
    /// # Panics
    ///
    /// When the queue is empty.
    #[expect(
        clippy::indexing_slicing,
        reason = "the top of an empty queue is a caller error, as in the Baseline"
    )]
    pub fn top(&self) -> &T {
        &self.heap[0]
    }
    /// Adds an element.
    #[expect(
        clippy::indexing_slicing,
        reason = "the hole is the element just pushed"
    )]
    pub fn push(&mut self, element: T) {
        self.heap.push(element);
        let hole = self.heap.len() - 1;
        let value = self.heap[hole].clone();
        self.push_heap(hole, 0, value);
    }
    /// Removes the element of highest priority, if any.
    #[expect(
        clippy::indexing_slicing,
        reason = "both indices are below the heap's length"
    )]
    pub fn pop(&mut self) {
        let len = self.heap.len();
        if len > 1 {
            let last = len - 1;
            let value = self.heap[last].clone();
            self.heap[last] = self.heap[0].clone();
            self.adjust_heap(0, last, value);
        }
        self.heap.pop();
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "a hole and its parents lie inside the heap"
    )]
    fn push_heap(&mut self, mut hole: usize, top: usize, value: T) {
        while hole > top {
            let parent = (hole - 1) / 2;
            if !(self.sorts_below)(&self.heap[parent], &value) {
                break;
            }
            self.heap[hole] = self.heap[parent].clone();
            hole = parent;
        }
        self.heap[hole] = value;
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "children are visited only below `len`, the heap's length"
    )]
    fn adjust_heap(&mut self, mut hole: usize, len: usize, value: T) {
        let top = hole;
        let mut second = hole;
        while len >= 2 && second < (len - 1) / 2 {
            second = 2 * (second + 1);
            if (self.sorts_below)(&self.heap[second], &self.heap[second - 1]) {
                second -= 1;
            }
            self.heap[hole] = self.heap[second].clone();
            hole = second;
        }
        if len & 1 == 0 && len >= 2 && second == (len - 2) / 2 {
            second = 2 * (second + 1);
            self.heap[hole] = self.heap[second - 1].clone();
            hole = second - 1;
        }
        self.push_heap(hole, top, value);
    }
}
