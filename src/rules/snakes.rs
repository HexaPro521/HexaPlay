//! Several snakes in one field. The last one alive wins. The same steps give the same game on every screen.

use crate::rng::Rng;
use crate::rules::small::Dir;
use std::collections::VecDeque;

pub const W: i32 = 32;
pub const H: i32 = 20;
/// Steps before the snakes set off.
pub const READY: u32 = 14;

pub struct Snake {
    /// Head first.
    pub body: VecDeque<(i32, i32)>,
    pub dir: Dir,
    next: VecDeque<Dir>,
    pub alive: bool,
    pub eaten: i32,
}
pub struct Snakes {
    pub all: Vec<Snake>,
    pub food: Vec<(i32, i32)>,
    pub steps: u32,
    /// No food, and nothing behind them ever goes away, not even that of those who are out.
    pub trails: bool,
    rng: Rng,
}

fn go(d: Dir) -> (i32, i32) {
    match d {
        Dir::Left => (-1, 0),
        Dir::Right => (1, 0),
        Dir::Up => (0, -1),
        Dir::Down => (0, 1),
    }
}

impl Snakes {
    pub fn new(n: usize, seed: u64, trails: bool) -> Snakes {
        let all = (0..n as i32)
            .map(|i| {
                // One half on each side, facing the middle.
                let (left, rows) = (i % 2 == 0, (n as i32 + 1) / 2);
                let y = H * (2 * (i / 2) + 1) / (2 * rows);
                let body = (0..4).map(|k| (if left { 5 - k } else { W - 6 + k }, y)).collect();
                Snake { body, dir: if left { Dir::Right } else { Dir::Left }, next: VecDeque::new(), alive: true, eaten: 0 }
            })
            .collect();
        let mut s = Snakes { all, food: vec![], steps: 0, trails, rng: Rng::new(seed) };
        s.feed();
        s
    }
    fn feed(&mut self) {
        if self.trails {
            return;
        }
        let want = 2 + self.all.len() / 2;
        for _ in 0..200 {
            if self.food.len() >= want {
                return;
            }
            let p = (self.rng.below(W as usize) as i32, self.rng.below(H as usize) as i32);
            if !self.food.contains(&p) && !self.all.iter().any(|s| s.body.contains(&p)) {
                self.food.push(p);
            }
        }
    }
    pub fn turn(&mut self, who: usize, d: Dir) {
        let s = &mut self.all[who];
        let last = *s.next.back().unwrap_or(&s.dir);
        let (a, b) = (go(last), go(d));
        if s.next.len() < 3 && d != last && (a.0 + b.0, a.1 + b.1) != (0, 0) {
            s.next.push_back(d);
        }
    }
    pub fn step(&mut self) {
        self.steps += 1;
        if self.steps <= READY || self.over() {
            return;
        }
        // All move at once, and only then is looked who has hit something.
        for s in self.all.iter_mut().filter(|s| s.alive) {
            s.dir = s.next.pop_front().unwrap_or(s.dir);
            let (d, h) = (go(s.dir), s.body[0]);
            let head = (h.0 + d.0, h.1 + d.1);
            s.body.push_front(head);
            if let Some(i) = self.food.iter().position(|f| *f == head) {
                self.food.remove(i);
                s.eaten += 1;
            } else if !self.trails {
                s.body.pop_back();
            }
        }
        let dead: Vec<usize> = (0..self.all.len())
            .filter(|&i| {
                let h = self.all[i].body[0];
                let out = !(0..W).contains(&h.0) || !(0..H).contains(&h.1);
                self.all[i].alive && (out || self.all.iter().enumerate().any(|(j, o)| (o.alive || self.trails) && o.body.iter().skip((i == j) as usize).any(|b| *b == h)))
            })
            .collect();
        for i in dead {
            self.all[i].alive = false;
        }
        self.feed();
    }
    pub fn over(&self) -> bool {
        self.all.iter().filter(|s| s.alive).count() <= 1
    }
    /// None while it runs, or if the last ones ended together.
    pub fn winner(&self) -> Option<usize> {
        self.all.iter().position(|s| s.alive).filter(|_| self.over())
    }
    /// Seconds from step to step. Slowly gets faster.
    pub fn pace(&self) -> f64 {
        (0.15 - self.steps as f64 * 0.00008).max(0.08)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wall_ends_it_and_the_other_wins() {
        let mut s = Snakes::new(2, 1, false);
        (0..READY).for_each(|_| s.step());
        assert_eq!(s.all[0].body[0], (5, H / 2));
        // Not backwards, then up into the wall.
        s.turn(0, Dir::Left);
        s.turn(0, Dir::Up);
        s.turn(1, Dir::Down);
        s.turn(1, Dir::Left);
        for _ in 0..40 {
            s.step();
        }
        assert!(s.over() && !s.all[0].alive);
        assert_eq!(s.winner(), Some(1));
    }
    #[test]
    fn trails_stay() {
        let mut s = Snakes::new(2, 1, true);
        (0..READY + 6).for_each(|_| s.step());
        assert_eq!((s.all[0].body.len(), s.food.len()), (10, 0));
    }
    #[test]
    fn heads_that_meet_both_lose() {
        let mut s = Snakes::new(2, 1, false);
        s.food.clear();
        for _ in 0..60 {
            s.step();
        }
        assert!(s.over());
        assert_eq!(s.winner(), None);
    }
    #[test]
    fn everybody_starts_in_the_field() {
        for n in 1..=6 {
            let s = Snakes::new(n, 3, false);
            let mut all: Vec<_> = s.all.iter().flat_map(|s| s.body.iter().copied()).collect();
            assert!(all.iter().all(|c| (0..W).contains(&c.0) && (0..H).contains(&c.1)));
            all.sort();
            all.dedup();
            assert_eq!(all.len(), 4 * n);
        }
    }
}
