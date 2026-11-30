//! The edit distance with adjacent transpositions, over characters, in rows the caller
//! lends.
//!
//! Optimal string alignment: an insertion, a deletion, a substitution or a swap of two
//! neighbours costs one each, and no substring is edited twice. It is the distance a
//! near-miss matcher asks, where `dsik` is one from `disk`.
//!
//! The work is three rows of a band around the diagonal, lent by the caller. Asked for
//! [`within`] a bound, the band is as wide as the bound allows, so the work grows with the
//! bound and not with the length of the other text, and a pair whose lengths differ by more
//! than the bound is answered without any; asked for the [`distance`] itself, the band covers
//! the whole table. [`rows_for`] says how many cells either takes, and is a `const fn`, so a
//! fixed array sizes itself with it. Neither std nor alloc.

use notko::lend::{Exhausted, Lend};
use notko::maybe::Maybe;
use notko::outcome::Outcome;

/// The cells a band of `bound` takes: three rows of `2 * bound + 1`.
///
/// Saturates rather than wrapping, so a bound too large to size answers `usize::MAX`, which
/// no lend holds. A bound past the longer text's length needs no more than that length:
/// [`within`] clamps it first, so `rows_for(n.max(m))` is always enough.
pub const fn rows_for(bound: usize) -> usize {
    bound.saturating_mul(2).saturating_add(1).saturating_mul(3)
}

/// The distance between `a` and `b`, in rows of at least [`rows_for`] the longer one's
/// length in characters.
///
/// That is about twice the cells a plain three-row table over the shorter text takes, the
/// price of one band serving both this and [`within`]. Where a bound is known, `within` with
/// it takes only what the bound needs.
///
/// ```
/// use str_extensions::distance::{distance, rows_for};
///
/// let mut rows = [0usize; rows_for(7)];
/// assert_eq!(distance("kitten", "sitting", &mut rows).unwrap(), 3);
/// ```
pub fn distance<L>(a: &str, b: &str, rows: &mut L) -> Outcome<usize, Exhausted>
where
    L: Lend<usize> + ?Sized,
{
    let n = a.chars().count();
    let m = b.chars().count();
    match band(a, b, n, m, n.max(m), rows.lend()) {
        Outcome::Ok(Maybe::Is(d)) => Outcome::Ok(d),
        // The band covers the whole table, so nothing is past it.
        Outcome::Ok(Maybe::Isnt) => unreachable!("a band as wide as the table missed a cell"),
        Outcome::Err(e) => Outcome::Err(e),
    }
}

/// The distance between `a` and `b` where it is at most `bound`, and `Isnt` where it is
/// more, in rows of at least [`rows_for`] the bound, or the longer text's length in
/// characters where that is less.
///
/// ```
/// use str_extensions::distance::{rows_for, within};
/// use str_extensions::Maybe;
///
/// let mut rows = [0usize; rows_for(1)];
/// assert!(within("dsik", "disk", 1, &mut rows).unwrap() == Maybe::Is(1));
/// assert!(within("kitten", "sitting", 1, &mut rows).unwrap() == Maybe::Isnt);
/// ```
pub fn within<L>(a: &str, b: &str, bound: usize, rows: &mut L) -> Outcome<Maybe<usize>, Exhausted>
where
    L: Lend<usize> + ?Sized,
{
    let n = a.chars().count();
    let m = b.chars().count();
    band(a, b, n, m, bound, rows.lend())
}

/// The table of the distance, kept only within `bound` of its diagonal.
///
/// Cell `(i, j)` of row `i` sits at `j + bound - i` in its row, so the cell above it is one
/// to the right in the row before, the one to its left one to the left, the diagonal one in
/// the same place in the row before, and the one two back on the diagonal, which a swap
/// reads, in the same place two rows back. Cells past the band read as `bound + 1`, which is
/// also where every value is capped: nothing past the bound is told apart from anything
/// else past it, which is what the answer needs and what keeps the sums from overflowing.
fn band(a: &str, b: &str, n: usize, m: usize, bound: usize, rows: &mut [usize]) -> Outcome<Maybe<usize>, Exhausted> {
    // The distance never exceeds the longer length, so a bound past it is that length: the
    // answer is the same and the band no wider than the table.
    let bound = bound.min(n.max(m));
    let wanted = rows_for(bound);
    if rows.len() < wanted {
        return Outcome::Err(Exhausted {
            wanted,
            had: rows.len(),
        });
    }
    if n.abs_diff(m) > bound {
        return Outcome::Ok(Maybe::Isnt);
    }

    let width = 2 * bound + 1;
    let past = bound + 1;
    let (two_back, rest) = rows[..wanted].split_at_mut(width);
    let (back, here) = rest.split_at_mut(width);
    let mut rows = [two_back, back, here];

    // Row 0: the distance from nothing to the first `j` characters of `b` is `j`.
    rows[1].fill(past);
    for j in 0..=m.min(bound) {
        rows[1][j + bound] = j;
    }
    rows[0].fill(past);

    // `b` is read from the first character the band reaches in each row, and the band moves
    // one character right per row once it starts to, so a cursor keeps up with it rather
    // than every row walking `b` from its start.
    let mut b_from = 0usize; // byte offset of character `b_index`
    let mut b_index = 0usize; // character index the cursor is at, 0-based
    let mut a_before: Option<char> = None;

    for (i0, a_here) in a.chars().enumerate() {
        let i = i0 + 1;
        rows[2].fill(past);
        if i <= bound {
            rows[2][bound - i] = i;
        }

        let lo = i.saturating_sub(bound).max(1);
        let hi = (i + bound).min(m);
        // The character before `lo` is read too, for a swap, so the cursor stops one short.
        let start = lo.saturating_sub(2);
        while b_index < start {
            let c = b[b_from..].chars().next().expect("the band stays inside `b`");
            b_from += c.len_utf8();
            b_index += 1;
        }

        let mut b_before: Option<char> = None;
        let mut chars = b[b_from..].chars();
        // Step to character `lo - 1`, keeping the one before it.
        for _ in start..lo - 1 {
            b_before = chars.next();
        }

        if lo <= hi {
            for j in lo..=hi {
                let b_here = chars.next().expect("the band stays inside `b`");
                let s = j + bound - i;
                let cost = usize::from(a_here != b_here);

                let up = if s + 1 < width { rows[1][s + 1] } else { past };
                let left = if s >= 1 { rows[2][s - 1] } else { past };
                let mut cell = (up + 1).min(left + 1).min(rows[1][s] + cost);
                if a_before == Some(b_here) && b_before == Some(a_here) {
                    cell = cell.min(rows[0][s] + 1);
                }
                rows[2][s] = cell.min(past);
                b_before = Some(b_here);
            }
        }

        rows.rotate_left(1);
        a_before = Some(a_here);
    }

    // After the last row's rotation it sits in the middle slot.
    let d = rows[1][m + bound - n];
    Outcome::Ok(if d <= bound { Maybe::Is(d) } else { Maybe::Isnt })
}
