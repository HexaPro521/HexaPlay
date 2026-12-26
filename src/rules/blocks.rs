//! The rules of the falling blocks.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const W: i32 = 10;
pub const H: i32 = 20;
/// Cells that came from somebody else.
pub const SENT: u8 = 8;
/// The size of the square each shape turns in, and its cells.
const SHAPES: [(i32, [(i32, i32); 4]); 7] = [
    (4, [(0, 1), (1, 1), (2, 1), (3, 1)]),
    (2, [(0, 0), (1, 0), (0, 1), (1, 1)]),
    (3, [(1, 0), (0, 1), (1, 1), (2, 1)]),
    (3, [(1, 0), (2, 0), (0, 1), (1, 1)]),
    (3, [(0, 0), (1, 0), (1, 1), (2, 1)]),
    (3, [(0, 0), (0, 1), (1, 1), (2, 1)]),
    (3, [(2, 0), (0, 1), (1, 1), (2, 1)]),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: u8,
    pub turn: u8,
    pub x: i32,
    pub y: i32,
}
impl Piece {
    fn new(kind: u8) -> Piece {
        Piece { kind, turn: 0, x: (W - SHAPES[kind as usize].0) / 2, y: if kind == 0 { -1 } else { 0 } }
    }
    pub fn cells(&self) -> [(i32, i32); 4] {
        let (n, c) = SHAPES[self.kind as usize];
        c.map(|(mut x, mut y)| {
            for _ in 0..self.turn {
                (x, y) = (n - 1 - y, x);
            }
            (x + self.x, y + self.y)
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blocks {
    /// Row by row from the top: 0 is empty, otherwise the kind of piece plus one.
    pub cells: Vec<u8>,
    pub piece: Piece,
    pub next: u8,
    bag: Vec<u8>,
    pub lines: u32,
    pub score: u32,
    pub over: bool,
}
impl Blocks {
    pub fn new(rng: &mut Rng) -> Blocks {
        let mut b = Blocks { cells: vec![0; (W * H) as usize], piece: Piece::new(0), next: 0, bag: vec![], lines: 0, score: 0, over: false };
        b.piece = Piece::new(b.draw(rng));
        b.next = b.draw(rng);
        b
    }
    /// For saved games: whether nothing in them can go wrong.
    pub fn whole(&self) -> bool {
        let p = &self.piece;
        self.cells.len() == (W * H) as usize && self.cells.iter().all(|c| *c <= 7) && p.kind < 7 && p.turn < 4 && self.next < 7 && self.bag.iter().all(|k| *k < 7) && p.x.abs() <= W && p.y.abs() <= H && (self.over || self.fits(p))
    }
    /// All seven come before one comes again.
    fn draw(&mut self, rng: &mut Rng) -> u8 {
        if self.bag.is_empty() {
            self.bag = (0..7).collect();
            rng.shuffle(&mut self.bag);
        }
        self.bag.pop().unwrap()
    }
    pub fn at(&self, x: i32, y: i32) -> u8 {
        self.cells[(y * W + x) as usize]
    }
    fn fits(&self, p: &Piece) -> bool {
        p.cells().iter().all(|&(x, y)| (0..W).contains(&x) && y < H && (y < 0 || self.at(x, y) == 0))
    }
    fn go(&mut self, p: Piece) -> bool {
        let ok = !self.over && self.fits(&p);
        if ok {
            self.piece = p;
        }
        ok
    }
    pub fn slide(&mut self, by: i32) -> bool {
        self.go(Piece { x: self.piece.x + by, ..self.piece })
    }
    /// Turns to the right. Next to a wall or another block, the piece makes room for itself.
    pub fn turn(&mut self) -> bool {
        let p = Piece { turn: (self.piece.turn + 1) % 4, ..self.piece };
        [(0, 0), (-1, 0), (1, 0), (0, -1), (-2, 0), (2, 0)].iter().any(|(x, y)| self.go(Piece { x: p.x + x, y: p.y + y, ..p }))
    }
    /// One row down. A piece that lies on something stays there. True if it did.
    pub fn fall(&mut self, rng: &mut Rng) -> bool {
        if self.over || self.go(Piece { y: self.piece.y + 1, ..self.piece }) {
            return false;
        }
        for (x, y) in self.piece.cells() {
            // Above the top, there is no room left.
            if y < 0 {
                self.over = true;
            } else {
                self.cells[(y * W + x) as usize] = self.piece.kind + 1;
            }
        }
        let kept: Vec<u8> = self.cells.chunks(W as usize).filter(|r| r.contains(&0)).flatten().copied().collect();
        let gone = H as usize - kept.len() / W as usize;
        self.cells = vec![0; gone * W as usize];
        self.cells.extend(kept);
        self.score += [0, 100, 300, 500, 800][gone.min(4)] * self.level();
        self.lines += gone as u32;
        self.piece = Piece::new(self.next);
        self.next = self.draw(rng);
        self.over |= !self.fits(&self.piece);
        true
    }
    pub fn drop(&mut self, rng: &mut Rng) {
        while !self.over && !self.fall(rng) {
            self.score += 2;
        }
    }
    /// Where the piece would land.
    pub fn shadow(&self) -> Piece {
        let mut p = self.piece;
        while self.fits(&Piece { y: p.y + 1, ..p }) {
            p.y += 1;
        }
        p
    }
    /// Rows with one gap come up from below, sent by somebody else.
    pub fn rise(&mut self, rows: usize, gap: usize) {
        let rows = rows.min(H as usize);
        if self.over || rows == 0 {
            return;
        }
        let w = W as usize;
        self.over = self.cells[..rows * w].iter().any(|c| *c > 0);
        self.cells.drain(..rows * w);
        for _ in 0..rows {
            self.cells.extend((0..w).map(|x| if x == gap % w { 0 } else { SENT }));
        }
        // The falling piece gets out of the way.
        while !self.over && !self.fits(&self.piece) {
            self.piece.y -= 1;
            self.over = self.piece.y < -3;
        }
    }
    pub fn level(&self) -> u32 {
        1 + self.lines / 10
    }
    /// Seconds from one row to the next.
    pub fn pace(&self) -> f64 {
        (0.8 * 0.85f64.powi(self.level() as i32 - 1)).max(0.06)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_from_below() {
        let mut b = Blocks::new(&mut Rng::new(1));
        b.rise(3, 4);
        assert_eq!((b.at(4, 19), b.at(3, 19), b.at(3, 16), b.over), (0, SENT, 0, false));
        b.rise(17, 2);
        assert!(!b.over || b.piece.y < 0);
        b.rise(1, 2);
        assert!(b.over);
    }

    #[test]
    fn full_rows_go_away() {
        let mut r = Rng::new(1);
        let mut b = Blocks::new(&mut r);
        // Two rows with one gap on the right, for a standing bar; something above them.
        for y in H - 2..H {
            for x in 0..W - 1 {
                b.cells[(y * W + x) as usize] = 3;
            }
        }
        b.cells[((H - 3) * W) as usize] = 5;
        b.piece = Piece::new(0);
        assert!(b.turn());
        while b.slide(1) {}
        assert!(b.shadow().cells().iter().all(|c| c.0 == W - 1));
        b.drop(&mut r);
        assert_eq!((b.lines, b.at(0, H - 1), b.at(W - 1, H - 1), b.at(W - 1, H - 2), b.at(0, H - 2)), (2, 5, 1, 1, 0));
        assert!(b.score > 300 && b.whole());
    }
    #[test]
    fn any_game_ends_and_stays_whole() {
        for seed in 0..60 {
            let mut r = Rng::new(seed);
            let mut b = Blocks::new(&mut r);
            for i in 0..20_000 {
                match r.below(6) {
                    0 => drop(b.slide(-1)),
                    1 => drop(b.slide(1)),
                    2 => drop(b.turn()),
                    3 => b.drop(&mut r),
                    _ => drop(b.fall(&mut r)),
                }
                assert!(b.whole(), "seed {seed}, step {i}");
                if b.over {
                    break;
                }
            }
            assert!(b.over);
        }
    }
    #[test]
    fn four_turns_come_back_and_all_kinds_come() {
        let mut r = Rng::new(3);
        let mut b = Blocks::new(&mut r);
        let mut seen = [0; 7];
        for _ in 0..70 {
            seen[b.draw(&mut r) as usize] += 1;
        }
        assert!(seen.iter().all(|n| (9..=11).contains(n)), "{seen:?}");
        for k in 0..7 {
            b.piece = Piece { y: 5, ..Piece::new(k) };
            let was = b.piece;
            (0..4).for_each(|_| assert!(b.turn()));
            assert_eq!(b.piece, was);
        }
    }
}
