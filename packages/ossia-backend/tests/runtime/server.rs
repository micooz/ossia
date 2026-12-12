use super::process_alive;

#[test]
fn parent_liveness_distinguishes_current_and_impossible_pids() {
    assert!(process_alive(std::process::id()));
    assert!(!process_alive(u32::MAX));
}
