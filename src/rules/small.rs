//! The rules of mines, 2048 and snake.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

// Mines ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub mine: bool,
    pub open: bool,
    pub flag: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub mines: usize,
    pub cells: Vec<Cell>,
    /// The mine that ended the game.
    pub hit: Option<usize>,
}
impl Field {
    pub fn new(w: usize, h: usize, mines: usize) -> Field {
        Field { w, h, mines, cells: vec![Cell::default(); w * h], hit: None }
    }
    pub fn whole(&self) -> bool {
        self.w > 3 && self.h > 3 && self.cells.len() == self.w * self.h && self.mines + 9 < self.cells.len() && self.hit.is_none_or(|h| h < self.cells.len())
    }
    pub fn around(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (w, h, x, y) = (self.w as i32, self.h as i32, (i % self.w) as i32, (i / self.w) as i32);
        (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy))).filter(move |p| *p != (x, y) && (0..w).contains(&p.0) && (0..h).contains(&p.1)).map(move |(x, y)| (y * w + x) as usize)
    }
    pub fn count(&self, i: usize) -> usize {
        self.around(i).filter(|&j| self.cells[j].mine).count()
    }
    pub fn started(&self) -> bool {
        self.cells.iter().any(|c| c.mine)
    }
    pub fn won(&self) -> bool {
        self.started() && self.hit.is_none() && self.cells.iter().all(|c| c.mine || c.open)
    }
    pub fn over(&self) -> bool {
        self.hit.is_some() || self.won()
    }
    pub fn flags(&self) -> usize {
        self.cells.iter().filter(|c| c.flag).count()
    }
    pub fn flag(&mut self, i: usize) {
        if !self.over() && !self.cells[i].open {
            self.cells[i].flag ^= true;
        }
    }
    /// Opens a cell. On an open number with all its flags set, opens the rest around it.
    pub fn open(&mut self, i: usize, rng: &mut Rng) {
        if self.over() || self.cells[i].flag {
            return;
        }
        if !self.started() {
            // The first one and those around it are always free.
            let mut spots: Vec<usize> = (0..self.cells.len()).filter(|&j| j != i && !self.around(i).any(|k| k == j)).collect();
            rng.shuffle(&mut spots);
            spots.truncate(self.mines);
            spots.into_iter().for_each(|j| self.cells[j].mine = true);
        }
        let mut todo = vec![i];
        if self.cells[i].open {
            if self.around(i).filter(|&j| self.cells[j].flag).count() != self.count(i) {
                return;
            }
            todo = self.around(i).collect();
        }
        while let Some(j) = todo.pop() {
            if self.cells[j].open || self.cells[j].flag {
                continue;
            }
            self.cells[j].open = true;
            if self.cells[j].mine {
                self.hit = Some(j);
                return;
            }
            if self.count(j) == 0 {
                todo.extend(self.around(j));
            }
        }
    }
}

// 2048 -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}
/// Where a tile came from in the last move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    pub from: usize,
    pub to: usize,
    pub value: u32,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tiles {
    pub cells: [u32; 16],
    pub score: u32,
}
impl Tiles {
    pub fn new(rng: &mut Rng) -> Tiles {
        let mut t = Tiles::default();
        t.add(rng);
        t.add(rng);
        t
    }
    pub fn whole(&self) -> bool {
        self.cells.iter().all(|c| *c == 0 || (c.is_power_of_two() && *c > 1)) && self.cells.iter().any(|c| *c > 0)
    }
    pub fn add(&mut self, rng: &mut Rng) -> Option<usize> {
        let free: Vec<usize> = (0..16).filter(|&i| self.cells[i] == 0).collect();
        let i = *free.get(rng.below(free.len().max(1)))?;
        self.cells[i] = if rng.below(10) == 0 { 4 } else { 2 };
        Some(i)
    }
    /// Pushes all tiles to one side. Empty if nothing moves.
    pub fn push(&mut self, d: Dir) -> Vec<Slide> {
        let old = self.cells;
        let mut out = vec![];
        for line in 0..4 {
            let at = |k: usize| match d {
                Dir::Left => line * 4 + k,
                Dir::Right => line * 4 + 3 - k,
                Dir::Up => k * 4 + line,
                Dir::Down => (3 - k) * 4 + line,
            };
            // The place to fill next, and whether the tile before it can still grow.
            let (mut n, mut open) = (0, false);
            for k in 0..4 {
                let v = old[at(k)];
                if v == 0 {
                    continue;
                }
                self.cells[at(k)] = 0;
                if open && self.cells[at(n - 1)] == v {
                    self.cells[at(n - 1)] = v * 2;
                    self.score += v * 2;
                    out.push(Slide { from: at(k), to: at(n - 1), value: v });
                    open = false;
                } else {
                    self.cells[at(n)] = v;
                    out.push(Slide { from: at(k), to: at(n), value: v });
                    n += 1;
                    open = true;
                }
            }
        }
        if self.cells == old { vec![] } else { out }
    }
    pub fn stuck(&self) -> bool {
        [Dir::Left, Dir::Right, Dir::Up, Dir::Down].iter().all(|d| self.clone().push(*d).is_empty())
    }
}

// Snake ----------------------------------------------------------------------------------

pub const SNAKE: (i32, i32) = (22, 16);
#[derive(Clone, Debug, PartialEq)]
pub struct Snake {
    /// The head comes first.
    pub body: VecDeque<(i32, i32)>,
    pub dir: Dir,
    /// Turns that were asked for and wait for the next steps.
    pub next: VecDeque<Dir>,
    pub food: (i32, i32),
    pub over: bool,
}
impl Snake {
    pub fn new(rng: &mut Rng) -> Snake {
        let mut s = Snake { body: [(6, 8), (5, 8), (4, 8)].into(), dir: Dir::Right, next: VecDeque::new(), food: (0, 0), over: false };
        s.place(rng);
        s
    }
    pub fn score(&self) -> u32 {
        self.body.len() as u32 - 3
    }
    fn place(&mut self, rng: &mut Rng) {
        let free: Vec<_> = (0..SNAKE.0).flat_map(|x| (0..SNAKE.1).map(move |y| (x, y))).filter(|p| !self.body.contains(p)).collect();
        if free.is_empty() { self.over = true } else { self.food = free[rng.below(free.len())] }
    }
    pub fn turn(&mut self, d: Dir) {
        let last = self.next.back().copied().unwrap_or(self.dir);
        let flat = |d| matches!(d, Dir::Left | Dir::Right);
        if flat(last) != flat(d) && self.next.len() < 3 {
            self.next.push_back(d);
        }
    }
    pub fn step(&mut self, rng: &mut Rng) {
        if self.over {
            return;
        }
        if let Some(d) = self.next.pop_front() {
            self.dir = d;
        }
        let (x, y) = self.body[0];
        let to = match self.dir {
            Dir::Left => (x - 1, y),
            Dir::Right => (x + 1, y),
            Dir::Up => (x, y - 1),
            Dir::Down => (x, y + 1),
        };
        let eats = to == self.food;
        // The end of the tail moves away in the same step.
        let blocked = self.body.iter().take(self.body.len() - !eats as usize).any(|p| *p == to);
        if blocked || !(0..SNAKE.0).contains(&to.0) || !(0..SNAKE.1).contains(&to.1) {
            self.over = true;
            return;
        }
        self.body.push_front(to);
        if eats {
            self.place(rng);
        } else {
            self.body.pop_back();
        }
    }
    /// Seconds from one step to the next.
    pub fn pace(&self) -> f64 {
        (0.15 - self.score() as f64 * 0.002).max(0.07)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mines_start_safe_and_can_be_won() {
        for seed in 0..50 {
            let mut r = Rng::new(seed);
            let mut f = Field::new(9, 9, 10);
            f.open(40, &mut r);
            assert_eq!(f.cells.iter().filter(|c| c.mine).count(), 10);
            assert!(f.hit.is_none() && f.count(40) == 0 && f.around(40).all(|j| f.cells[j].open));
            // A flag protects a cell.
            let mine = (0..81).find(|&i| f.cells[i].mine).unwrap();
            f.flag(mine);
            f.open(mine, &mut r);
            assert!(f.hit.is_none());
            let mut g = f.clone();
            for i in 0..81 {
                if !g.cells[i].mine && !g.cells[i].open {
                    g.open(i, &mut r);
                }
            }
            assert!(g.won());
            f.flag(mine);
            f.open(mine, &mut r);
            assert!(f.hit == Some(mine) && f.over() && !f.won());
        }
    }

    #[test]
    fn numbers_with_all_flags_open_the_rest() {
        let mut f = Field::new(4, 4, 1);
        f.cells[0].mine = true;
        f.cells[5].open = true;
        let mut r = Rng::new(1);
        f.open(5, &mut r);
        assert!(!f.cells[1].open);
        f.flag(0);
        f.open(5, &mut r);
        assert!(f.won());
    }

    #[test]
    fn tiles_merge_once() {
        let row = |a: [u32; 4], d| {
            let mut t = Tiles::default();
            t.cells[..4].copy_from_slice(&a);
            let moved = !t.push(d).is_empty();
            (<[u32; 4]>::try_from(&t.cells[..4]).unwrap(), t.score, moved)
        };
        assert_eq!(row([2, 2, 2, 2], Dir::Left), ([4, 4, 0, 0], 8, true));
        assert_eq!(row([4, 2, 2, 0], Dir::Left), ([4, 4, 0, 0], 4, true));
        assert_eq!(row([2, 2, 2, 0], Dir::Right), ([0, 0, 2, 4], 4, true));
        assert_eq!(row([2, 0, 0, 2], Dir::Left), ([4, 0, 0, 0], 4, true));
        assert_eq!(row([2, 4, 2, 4], Dir::Left), ([2, 4, 2, 4], 0, false));
        let mut r = Rng::new(5);
        let mut t = Tiles::new(&mut r);
        let mut n = 0;
        while !t.stuck() {
            let before: u32 = t.cells.iter().sum();
            if !t.push([Dir::Left, Dir::Down, Dir::Right, Dir::Up][n % 4]).is_empty() {
                assert_eq!(t.cells.iter().sum::<u32>(), before);
                assert!(t.add(&mut r).is_some());
            }
            n += 1;
        }
        assert!(t.whole());
    }

    #[test]
    fn the_snake_grows_and_ends() {
        let mut r = Rng::new(3);
        let mut s = Snake::new(&mut r);
        s.food = (7, 8);
        s.step(&mut r);
        assert_eq!((s.score(), s.body[0]), (1, (7, 8)));
        // Straight back is not possible, but two quick turns are.
        s.turn(Dir::Left);
        assert!(s.next.is_empty());
        s.food = (0, 0);
        s.turn(Dir::Up);
        s.turn(Dir::Left);
        s.step(&mut r);
        s.step(&mut r);
        assert!(!s.over && s.body[0] == (6, 7));
        for _ in 0..10 {
            s.step(&mut r);
        }
        assert!(s.over);
        // Following the own tail is allowed.
        let mut s = Snake { body: [(1, 1), (1, 2), (2, 2), (2, 1)].into(), dir: Dir::Right, next: VecDeque::new(), food: (9, 9), over: false };
        s.step(&mut r);
        assert!(!s.over);
    }
}
