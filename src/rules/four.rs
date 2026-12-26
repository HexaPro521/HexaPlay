//! Four in a row: seven columns, six rows. Each side is a set of bits, seven for a column.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const W: usize = 7;
pub const H: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Four {
    /// The columns that were played, the first side begins.
    pub moves: Vec<u8>,
    #[serde(skip)]
    side: [u64; 2],
}

fn bit(col: usize, row: usize) -> u64 {
    1 << (col * 7 + row)
}
fn wins(b: u64) -> bool {
    [1, 7, 6, 8].iter().any(|d| {
        let m = b & (b >> d);
        m & (m >> (2 * d)) != 0
    })
}
fn height(all: u64, col: usize) -> usize {
    (all >> (col * 7) & 0x3F).count_ones() as usize
}
/// The middle columns first: they are better, and good moves first make the search short.
const ORDER: [usize; W] = [3, 2, 4, 1, 5, 0, 6];

/// How good it is for `me`, who moves next. Above 100 is a win, more if it is sooner.
fn search(me: u64, you: u64, depth: u32, mut low: i32, high: i32) -> i32 {
    let all = me | you;
    let mut any = false;
    for c in ORDER {
        let h = height(all, c);
        if h < H {
            any = true;
            if wins(me | bit(c, h)) {
                return 1000 + depth as i32;
            }
        }
    }
    if !any {
        return 0;
    }
    if depth == 0 {
        // Places in the middle belong to more rows of four.
        let worth = |b: u64| (0..W).map(|c| (b >> (c * 7) & 0x3F).count_ones() as i32 * [0, 1, 2, 4, 2, 1, 0][c]).sum::<i32>();
        return worth(me) - worth(you);
    }
    for c in ORDER {
        let h = height(all, c);
        if h < H {
            low = low.max(-search(you, me | bit(c, h), depth - 1, -high, -low));
            if low >= high {
                break;
            }
        }
    }
    low
}

impl Four {
    /// Rebuilds the board from the moves of a file. None if they are not possible.
    pub fn whole(&self) -> Option<Four> {
        let mut f = Four::default();
        self.moves.iter().all(|c| f.play(*c as usize)).then_some(f)
    }
    pub fn turn(&self) -> usize {
        self.moves.len() % 2
    }
    pub fn at(&self, col: usize, row: usize) -> Option<usize> {
        (0..2).find(|s| self.side[*s] & bit(col, row) != 0)
    }
    pub fn height(&self, col: usize) -> usize {
        height(self.side[0] | self.side[1], col)
    }
    pub fn play(&mut self, col: usize) -> bool {
        if col >= W || self.height(col) == H || self.over() {
            return false;
        }
        self.side[self.turn()] |= bit(col, self.height(col));
        self.moves.push(col as u8);
        true
    }
    pub fn undo(&mut self) {
        if let Some(c) = self.moves.pop() {
            let c = c as usize;
            let b = bit(c, self.height(c) - 1);
            self.side.iter_mut().for_each(|s| *s &= !b);
        }
    }
    pub fn winner(&self) -> Option<usize> {
        (0..2).find(|s| wins(self.side[*s]))
    }
    pub fn over(&self) -> bool {
        self.moves.len() == W * H || self.winner().is_some()
    }
    /// The discs of the finished row.
    pub fn row(&self) -> Vec<(usize, usize)> {
        let Some(s) = self.winner() else { return vec![] };
        let has = |c: i32, r: i32| (0..W as i32).contains(&c) && (0..H as i32).contains(&r) && self.side[s] & bit(c as usize, r as usize) != 0;
        let mut out = vec![];
        for c in 0..W as i32 {
            for r in 0..H as i32 {
                for (x, y) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                    if (0..4).all(|i| has(c + x * i, r + y * i)) {
                        out.extend((0..4).map(|i| ((c + x * i) as usize, (r + y * i) as usize)));
                    }
                }
            }
        }
        out
    }
    /// The computer's column. Equal moves are chosen by chance.
    pub fn think(&self, level: usize, rng: &mut Rng) -> usize {
        let (me, you) = (self.side[self.turn()], self.side[1 - self.turn()]);
        let depth = [1, 4, 9][level.min(2)];
        let mut best = (i32::MIN, vec![]);
        for c in ORDER {
            let h = self.height(c);
            if h == H {
                continue;
            }
            let now = me | bit(c, h);
            let v = if wins(now) { 5000 } else { -search(you, now, depth, -9999, 9999) };
            if v > best.0 {
                best = (v, vec![c]);
            } else if v == best.0 {
                best.1.push(c);
            }
        }
        best.1[rng.below(best.1.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(moves: &[u8]) -> Four {
        Four { moves: moves.to_vec(), ..Default::default() }.whole().unwrap()
    }
    #[test]
    fn rows_in_all_directions_win() {
        for (m, who) in [(&[0, 0, 1, 1, 2, 2, 3][..], 0), (&[0, 1, 0, 1, 0, 1, 0], 0), (&[0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3], 0), (&[6, 3, 2, 2, 1, 1, 0, 1, 0, 0, 5, 0], 1)] {
            let g = game(m);
            assert_eq!((g.winner(), g.row().len(), g.over()), (Some(who), 4, true), "{m:?}");
            let mut before = g.clone();
            before.undo();
            assert_eq!(before.winner(), None);
        }
        // The top of one column does not touch the foot of the next.
        assert_eq!(game(&[0, 0, 0, 0, 0, 0, 1, 6, 1, 6]).winner(), None);
        assert!(Four { moves: vec![0; 7], ..Default::default() }.whole().is_none());
    }
    #[test]
    fn the_computer_wins_and_defends() {
        let mut rng = Rng::new(5);
        for level in 0..3 {
            assert_eq!(game(&[0, 6, 0, 6, 0, 5]).think(level, &mut rng), 0);
            assert_eq!(game(&[0, 6, 0, 6, 0]).think(level, &mut rng), 0);
        }
        // The strong one beats the weak one nearly always, whoever begins.
        let mut won = 0;
        for round in 0..20 {
            let mut g = Four::default();
            while !g.over() {
                let level = if g.turn() == round % 2 { 2 } else { 0 };
                let c = g.think(level, &mut rng);
                assert!(g.play(c));
            }
            won += (g.winner() == Some(round % 2)) as usize;
        }
        println!("won {won} of 20");
        assert!(won >= 17, "{won}");
    }
}
