use super::*;
use futures_util::{poll, FutureExt};
use std::time::Duration;

#[tokio::test]
async fn queued_files_alternate_even_when_one_queues_many_ranges_first() {
    let pool = Scheduler::default();
    let first = pool.task();
    let second = pool.task();
    let a = pool.task();
    let b = pool.task();
    let mut occupied = Vec::new();
    for _ in 0..8 {
        occupied.push(first.acquire().await);
    }
    for _ in 0..4 {
        occupied.push(second.acquire().await);
    }
    let mut a1 = Box::pin(a.acquire());
    let mut a2 = Box::pin(a.acquire());
    let mut b1 = Box::pin(b.acquire());
    let mut b2 = Box::pin(b.acquire());
    assert!(poll!(&mut a1).is_pending());
    assert!(poll!(&mut a2).is_pending());
    assert!(poll!(&mut b1).is_pending());
    assert!(poll!(&mut b2).is_pending());
    occupied.pop();
    assert!(poll!(&mut b1).is_pending());
    let _a1 = a1.now_or_never().unwrap();
    occupied.pop();
    assert!(poll!(&mut a2).is_pending());
    let _b1 = b1.now_or_never().unwrap();
    occupied.pop();
    assert!(poll!(&mut b2).is_pending());
    let _a2 = a2.now_or_never().unwrap();
    occupied.pop();
    let _b2 = b2.now_or_never().unwrap();
    assert_eq!(pool.state.lock().unwrap().active, 12);
}

#[tokio::test]
async fn balancing_stops_at_six_each_and_then_four_each() {
    let pool = Scheduler::default();
    let first = pool.task();
    let second = pool.task();
    let third = pool.task();
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut c = Vec::new();
    for _ in 0..8 {
        a.push(first.acquire().await);
    }
    for _ in 0..4 {
        b.push(second.acquire().await);
    }
    for _ in 0..2 {
        let mut next = Box::pin(second.acquire());
        assert!(poll!(&mut next).is_pending());
        assert!(a[0].should_yield());
        a.pop();
        assert!(first.acquire().now_or_never().is_none());
        b.push(next.now_or_never().unwrap());
    }
    let mut waiting = Box::pin(first.acquire());
    assert!(poll!(&mut waiting).is_pending());
    assert!(!b[0].should_yield());
    for slots in [&mut a, &mut b] {
        for _ in 0..2 {
            let mut next = Box::pin(third.acquire());
            assert!(poll!(&mut next).is_pending());
            assert!(slots[0].should_yield());
            slots.pop();
            c.push(next.now_or_never().unwrap());
        }
    }
    assert_eq!((a.len(), b.len(), c.len()), (4, 4, 4));
    assert!(!c[0].should_yield());
    assert!(!b[0].should_yield());
}

#[tokio::test]
async fn cancelling_the_next_waiter_wakes_its_successor() {
    let pool = Scheduler::default();
    let owner = pool.task();
    let cancelled = pool.task();
    let successor = pool.task();
    let mut active = vec![];
    for _ in 0..12 {
        active.push(owner.acquire().await);
    }
    let mut next = Box::pin(cancelled.acquire());
    assert!(poll!(&mut next).is_pending());
    let mut last = Box::pin(successor.acquire());
    assert!(poll!(&mut last).is_pending());
    active.pop();
    assert!(poll!(&mut last).is_pending());
    let cancel = async {
        tokio::task::yield_now().await;
        drop(next);
    };
    let (slot, ()) = tokio::join!(tokio::time::timeout(Duration::from_secs(1), last), cancel);
    drop(slot.unwrap());
    drop(active);
    drop((owner, cancelled, successor));
    let state = pool.state.lock().unwrap();
    assert_eq!(state.active, 0);
    assert!(state.files.is_empty());
}
