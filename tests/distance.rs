//! The edit distance with adjacent transpositions, over characters, in rows the caller
//! lends.
//!
//! The distance is the optimal string alignment one: an insertion, a deletion, a
//! substitution or a swap of two neighbours each cost one, and no substring is edited twice.
//! That is the one a near-miss matcher asks, and it differs from the unrestricted
//! Damerau-Levenshtein distance on inputs like `ca` and `abc`.

#![cfg(feature = "edit_distance")]

use str_extensions::distance::{distance, rows_for, within};
use str_extensions::{Maybe, Outcome};

/// The distance, with rows sized for it.
fn exact(a: &str, b: &str) -> usize {
    let mut rows = vec![0usize; rows_for(a.chars().count().max(b.chars().count()))];
    match distance(a, b, rows.as_mut_slice()) {
        Outcome::Ok(d) => d,
        Outcome::Err(e) => panic!("rows sized by rows_for were refused: {e:?}"),
    }
}

/// The distance if it is at most `bound`.
fn bounded(a: &str, b: &str, bound: usize) -> Maybe<usize> {
    let mut rows = vec![0usize; rows_for(bound)];
    match within(a, b, bound, rows.as_mut_slice()) {
        Outcome::Ok(d) => d,
        Outcome::Err(e) => panic!("rows sized by rows_for were refused: {e:?}"),
    }
}

/// The full matrix, written the plain way, as the oracle the lent rows are checked against.
fn oracle(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[n][m]
}

const WORDS: &[&str] = &[
    "", "a", "b", "ab", "ba", "abc", "acb", "bca", "ca", "kitten", "sitting", "disk", "dsik",
    "status", "stauts", "satus", "statuses", "search", "serach", "release", "relaese", "äö",
    "öä", "日本語", "日語本", "aaaa", "aaab", "abab", "baba",
];

#[test]
fn the_distances_everyone_knows() {
    assert_eq!(exact("kitten", "sitting"), 3);
    assert_eq!(exact("", "abc"), 3);
    assert_eq!(exact("abc", ""), 3);
    assert_eq!(exact("", ""), 0);
    assert_eq!(exact("same", "same"), 0);
}

#[test]
fn a_swap_of_two_neighbours_costs_one() {
    assert_eq!(exact("ab", "ba"), 1);
    assert_eq!(exact("disk", "dsik"), 1);
    assert_eq!(exact("status", "stauts"), 1);
    // Over characters, not bytes.
    assert_eq!(exact("äö", "öä"), 1);
    assert_eq!(exact("日本語", "日語本"), 1);
}

#[test]
fn no_substring_is_edited_twice() {
    // `ca` to `abc` is two under the unrestricted distance (swap, then insert between the
    // swapped pair) and three here, which is the property that names this distance.
    assert_eq!(exact("ca", "abc"), 3);
}

#[test]
fn the_lent_rows_agree_with_the_full_matrix_on_every_pair() {
    for a in WORDS {
        for b in WORDS {
            assert_eq!(exact(a, b), oracle(a, b), "{a:?} {b:?}");
        }
    }
}

#[test]
fn it_is_symmetric() {
    for a in WORDS {
        for b in WORDS {
            assert_eq!(exact(a, b), exact(b, a), "{a:?} {b:?}");
        }
    }
}

#[test]
fn within_a_bound_answers_the_distance_or_says_it_is_further() {
    for a in WORDS {
        for b in WORDS {
            let d = oracle(a, b);
            // Past both lengths, where the band stops growing with the bound.
            let longest = a.chars().count().max(b.chars().count());
            for bound in 0..=longest + 2 {
                let got = bounded(a, b, bound);
                if d <= bound {
                    assert!(got == Maybe::Is(d), "{a:?} {b:?} at {bound}: wanted {d}");
                } else {
                    assert!(got == Maybe::Isnt, "{a:?} {b:?} at {bound}: {d} is past it");
                }
            }
        }
    }
}

#[test]
fn a_near_miss_is_found_within_a_small_bound() {
    assert!(bounded("dsik", "disk", 1) == Maybe::Is(1));
    assert!(bounded("serach", "search", 1) == Maybe::Is(1));
    assert!(bounded("kitten", "sitting", 2) == Maybe::Isnt);
    assert!(bounded("kitten", "sitting", 3) == Maybe::Is(3));
    // Lengths further apart than the bound are further apart than it.
    assert!(bounded("a", "abcdef", 2) == Maybe::Isnt);
}

#[test]
fn the_rows_a_bound_needs_are_three_bands() {
    assert_eq!(rows_for(0), 3);
    assert_eq!(rows_for(1), 9);
    assert_eq!(rows_for(2), 15);
    // A caller sizes a fixed array with it, so it is evaluated at compile time.
    const TWO: usize = rows_for(2);
    let _rows: [usize; 15] = [0usize; TWO];
}

/// Every string over `{a, b, c}` up to `len` long.
fn every_string(len: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut frontier = vec![String::new()];
    for _ in 0..len {
        let mut next = Vec::new();
        for s in &frontier {
            for c in ['a', 'b', 'c'] {
                let mut longer = s.clone();
                longer.push(c);
                next.push(longer);
            }
        }
        all.extend(next.iter().cloned());
        frontier = next;
    }
    all
}

#[test]
fn the_lent_rows_agree_with_the_full_matrix_on_every_short_pair() {
    // Every pair over three letters up to five long, which reaches every swap, every edge
    // cell and every cursor position a band of these widths has, rather than the pairs
    // someone thought of.
    let words = every_string(5);
    let mut rows = vec![usize::MAX; rows_for(5)];
    for a in &words {
        for b in &words {
            let d = oracle(a, b);
            let got = match distance(a, b, rows.as_mut_slice()) {
                Outcome::Ok(d) => d,
                Outcome::Err(e) => panic!("{e:?}"),
            };
            assert_eq!(got, d, "{a:?} {b:?}");
        }
    }
}

#[test]
fn within_agrees_with_the_full_matrix_on_every_short_pair_and_bound() {
    let words = every_string(4);
    for bound in 0..=6 {
        // Dirty, so a read of a cell not written first shows.
        let mut rows = vec![usize::MAX; rows_for(bound)];
        for a in &words {
            for b in &words {
                let d = oracle(a, b);
                let got = match within(a, b, bound, rows.as_mut_slice()) {
                    Outcome::Ok(got) => got,
                    Outcome::Err(e) => panic!("{e:?}"),
                };
                let wanted = if d <= bound { Maybe::Is(d) } else { Maybe::Isnt };
                assert!(got == wanted, "{a:?} {b:?} at {bound}: wanted {d}");
            }
        }
    }
}

#[test]
fn rows_too_few_are_refused_with_both_numbers() {
    let mut rows = [0usize; 8];
    match within("disk", "dsik", 1, &mut rows) {
        Outcome::Err(e) => {
            assert_eq!(e.had, 8);
            assert_eq!(e.wanted, 9);
        },
        Outcome::Ok(_) => panic!("eight rows are one short of what a bound of one needs"),
    }

    // The boundary.
    let mut enough = [0usize; 9];
    assert!(within("disk", "dsik", 1, &mut enough).unwrap() == Maybe::Is(1));

    let mut short = [0usize; 2];
    assert!(distance("ab", "ba", &mut short).is_err());
}

#[test]
fn a_bound_past_both_lengths_needs_only_what_the_lengths_do() {
    // The distance is never more than the longer length, so a bound past it answers the
    // same and needs no wider a band.
    let mut rows = [0usize; rows_for(2)];
    assert!(within("ab", "ba", 100, &mut rows).unwrap() == Maybe::Is(1));
    assert!(within("ab", "cd", 100, &mut rows).unwrap() == Maybe::Is(2));
    assert!(within("", "", 100, &mut rows).unwrap() == Maybe::Is(0));
}

#[test]
fn the_largest_bound_answers_rather_than_overflowing() {
    // A caller with no bound in mind passes the largest there is. Sizing the band from it
    // overflowed, a panic in a debug build and a wrapped size and an out-of-bounds index in
    // a release one.
    let mut rows = [0usize; rows_for(2)];
    assert!(within("ab", "ba", usize::MAX, &mut rows).unwrap() == Maybe::Is(1));
    assert!(within("ab", "ba", usize::MAX / 2 + 1, &mut rows).unwrap() == Maybe::Is(1));
    assert_eq!(rows_for(usize::MAX), usize::MAX, "saturated, so no lend holds it");
    assert_eq!(rows_for(usize::MAX / 2), usize::MAX);
}

#[test]
fn rows_left_dirty_by_one_call_do_not_change_the_next() {
    // A caller reuses one lend across a list of candidates, so whatever the last call left
    // in the rows has to be overwritten rather than read.
    let mut rows = [usize::MAX; 15];
    assert!(within("status", "stauts", 2, &mut rows).unwrap() == Maybe::Is(1));
    assert!(within("abc", "abc", 2, &mut rows).unwrap() == Maybe::Is(0));
    let mut rows = [7usize; 15];
    assert!(within("ab", "ba", 2, &mut rows).unwrap() == Maybe::Is(1));
}
