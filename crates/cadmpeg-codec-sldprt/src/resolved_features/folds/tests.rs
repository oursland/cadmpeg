// SPDX-License-Identifier: Apache-2.0
//! Tests for the `folds` module.

use super::listed;

#[test]
fn each_bend_of_a_fold_is_listed_by_exactly_one_component() {
    let lists = [vec![626], vec![1308, 1353], vec![2331]];
    assert!(listed(&[1353, 626, 2331, 1308], &lists));
    assert!(listed(&[2331], &lists));
}

#[test]
fn a_bend_no_component_lists_or_two_components_list_is_not_listed() {
    let lists = [vec![626], vec![1308, 626]];
    assert!(!listed(&[1308, 626], &lists));
    assert!(!listed(&[1308, 787], &lists));
    assert!(!listed(&[], &lists));
}
