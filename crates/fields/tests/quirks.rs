//! The priority queue that keeps the Baseline's heap order.

use fields::quirks::LibstdcxxPriorityQueue;

#[test]
fn min_heap_by_first_pops_in_order() {
    let mut queue =
        LibstdcxxPriorityQueue::new(|left: &(f32, i32), right: &(f32, i32)| left.0 > right.0);
    for (distance, order) in [3.0, 1.0, 2.0, 1.0, 0.0, 2.0, 1.0].into_iter().zip(0..) {
        queue.push((distance, order));
    }
    let mut popped = Vec::new();
    while !queue.is_empty() {
        popped.push(*queue.top());
        queue.pop();
    }
    let distances: Vec<f32> = popped.iter().map(|point| point.0).collect();
    assert_eq!(distances, vec![0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 3.0]);
}
