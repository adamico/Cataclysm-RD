//! Batch decay, the opt-in Approximation.

use fields::compute_field_decay;

#[test]
fn decay_math() {
    assert_eq!(compute_field_decay(3, 10, 5, 20), (2, 5));
    assert_eq!(compute_field_decay(1, 10, 5, 100), (1, 5));
    assert_eq!(compute_field_decay(3, 0, 5, 100), (0, 105));
}
