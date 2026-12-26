//! Making and solving sudokus.

use crate::rng::Rng;

/// 81 numbers, 0 for empty.
pub type Grid = [u8; 81];

pub fn sees(a: usize, b: usize) -> bool {
    a != b && (a / 9 == b / 9 || a % 9 == b % 9 || (a / 27 == b / 27 && a % 9 / 3 == b % 9 / 3))
}
/// A bit for each number that is still possible.
fn free(g: &Grid, i: usize) -> u16 {
    let mut m = 0x1FF;
    for j in 0..9 {
        for k in [i / 9 * 9 + j, j * 9 + i % 9, i / 27 * 27 + i % 9 / 3 * 3 + j / 3 * 9 + j % 3] {
            if g[k] > 0 {
                m &= !(1 << (g[k] - 1));
            }
        }
    }
    m
}
/// Fills the grid and counts its solutions, up to `most`. The last one found stays in the grid.
fn solve(g: &mut Grid, most: u32, rng: &mut Option<&mut Rng>) -> u32 {
    let Some((i, m)) = (0..81).filter(|&i| g[i] == 0).map(|i| (i, free(g, i))).min_by_key(|x| x.1.count_ones()) else { return 1 };
    let mut n: Vec<u8> = (1..=9).filter(|d| m >> (d - 1) & 1 == 1).collect();
    if let Some(r) = rng {
        r.shuffle(&mut n);
    }
    let mut found = 0;
    for d in n {
        g[i] = d;
        found += solve(g, most - found, rng);
        if found >= most {
            return found;
        }
    }
    g[i] = 0;
    found
}
pub fn solutions(g: &Grid) -> u32 {
    solve(&mut g.clone(), 2, &mut None)
}
pub fn solved(g: &Grid) -> Option<Grid> {
    let mut s = *g;
    (solve(&mut s, 1, &mut None) == 1).then_some(s)
}
/// A puzzle with exactly one solution and about `clues` numbers.
pub fn make(rng: &mut Rng, clues: usize) -> Grid {
    let mut g = [0; 81];
    solve(&mut g, 1, &mut Some(rng));
    let mut order: Vec<usize> = (0..41).collect();
    rng.shuffle(&mut order);
    let mut left = 81;
    for i in order {
        if left <= clues {
            break;
        }
        // Two opposite numbers at a time, as printed sudokus have it.
        let (j, old) = (80 - i, g);
        (g[i], g[j]) = (0, 0);
        if solutions(&g) == 1 { left -= if i == j { 1 } else { 2 } } else { g = old }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puzzles_have_one_solution() {
        for seed in 0..12 {
            for clues in [40, 32, 25] {
                let g = make(&mut Rng::new(seed), clues);
                let n = g.iter().filter(|d| **d > 0).count();
                assert_eq!(solutions(&g), 1);
                assert!((clues.saturating_sub(1)..=clues + 6).contains(&n), "{n} instead of {clues}");
                let s = solved(&g).unwrap();
                assert!((0..81).all(|i| s[i] > 0 && (g[i] == 0 || g[i] == s[i]) && (0..81).all(|j| !sees(i, j) || s[i] != s[j])));
            }
        }
        assert_eq!(solutions(&[0; 81]), 2);
    }
}
