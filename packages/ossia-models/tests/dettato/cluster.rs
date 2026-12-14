use super::*;
#[test]
fn maximum_overlap_is_global_instead_of_greedy() {
    assert_eq!(assign(&[vec![-5, -4], vec![-4, 0]]), [1, 0]);
    assert_eq!(assign(&[vec![-1, 0], vec![0, 0]]), [0, 1]);
}

#[test]
fn similar_embeddings_merge_and_distinct_instruments_remain_separate() {
    let rows = vec![vec![1., 0.], vec![1., 0.], vec![0., 1.]];
    assert_eq!(
        sets(&linkage(&rows, &rows, vec![1, 1, 2], 0.1)),
        [vec![0, 1], vec![2]]
    );
}
