//! The rules of chess, and a player for the computer.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const P: i8 = 1;
pub const N: i8 = 2;
pub const B: i8 = 3;
pub const R: i8 = 4;
pub const Q: i8 = 5;
pub const K: i8 = 6;

/// Squares count from a1 = 0 to h8 = 63.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    /// The new piece of a pawn that reaches the other side, or 0.
    pub promo: i8,
}

/// White pieces are positive, black ones negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Board {
    pub sq: [i8; 64],
    pub white: bool,
    /// White short and long, black short and long.
    pub castle: [bool; 4],
    pub ep: Option<u8>,
}

const LINES: [(i8, i8); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
const JUMPS: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];

fn step(s: u8, (dx, dy): (i8, i8)) -> Option<u8> {
    let (x, y) = ((s % 8) as i8 + dx, (s / 8) as i8 + dy);
    ((0..8).contains(&x) && (0..8).contains(&y)).then_some((y * 8 + x) as u8)
}

impl Default for Board {
    fn default() -> Self {
        Board::read("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -").unwrap()
    }
}

impl Board {
    /// Reads the usual notation of positions (FEN).
    pub fn read(t: &str) -> Option<Board> {
        let mut p = t.split_whitespace();
        let mut b = Board { sq: [0; 64], white: true, castle: [false; 4], ep: None };
        let (mut x, mut y) = (0, 7i32);
        for c in p.next()?.chars() {
            match c {
                '/' => (x, y) = (0, y - 1),
                '1'..='8' => x += c as i32 - '0' as i32,
                _ => {
                    let k = "pnbrqk".find(c.to_ascii_lowercase())? as i8 + 1;
                    *b.sq.get_mut((y * 8 + x) as usize)? = if c.is_uppercase() { k } else { -k };
                    x += 1;
                }
            }
        }
        b.white = p.next()? == "w";
        let c = p.next()?;
        b.castle = ['K', 'Q', 'k', 'q'].map(|k| c.contains(k));
        let e = p.next()?.as_bytes();
        b.ep = (e.len() == 2).then(|| (e[1] - b'1') * 8 + (e[0] - b'a'));
        Some(b)
    }
    pub fn king(&self, white: bool) -> u8 {
        let k = if white { K } else { -K };
        self.sq.iter().position(|p| *p == k).unwrap_or(0) as u8
    }
    pub fn attacked(&self, s: u8, by_white: bool) -> bool {
        let c = if by_white { 1 } else { -1 };
        if JUMPS.iter().any(|d| step(s, *d).is_some_and(|t| self.sq[t as usize] == N * c)) {
            return true;
        }
        if [-1, 1].iter().any(|dx| step(s, (*dx, -c)).is_some_and(|t| self.sq[t as usize] == P * c)) {
            return true;
        }
        LINES.iter().enumerate().any(|(i, d)| {
            let slider = if i < 4 { R } else { B };
            let (mut at, mut far) = (s, false);
            while let Some(t) = step(at, *d) {
                let p = self.sq[t as usize] * c;
                if p != 0 {
                    return p == slider || p == Q || (p == K && !far);
                }
                (at, far) = (t, true);
            }
            false
        })
    }
    pub fn check(&self) -> bool {
        self.attacked(self.king(self.white), !self.white)
    }
    /// All moves that the pieces can make, also those that leave the king in check.
    fn pseudo(&self, only_takes: bool, out: &mut Vec<Move>) {
        let c = if self.white { 1i8 } else { -1 };
        for s in 0..64u8 {
            let p = self.sq[s as usize] * c;
            if p <= 0 {
                continue;
            }
            let mut add = |to: u8, promo: i8| out.push(Move { from: s, to, promo });
            match p {
                P => {
                    let last = if self.white { 7 } else { 0 };
                    let mut pawn = |to: u8| {
                        if to / 8 == last { [Q, R, B, N].iter().for_each(|k| add(to, *k)) } else { add(to, 0) }
                    };
                    for dx in [-1, 1] {
                        if let Some(t) = step(s, (dx, c))
                            && (self.sq[t as usize] * c < 0 || self.ep == Some(t))
                        {
                            pawn(t);
                        }
                    }
                    if let Some(t) = step(s, (0, c)).filter(|t| self.sq[*t as usize] == 0) {
                        if !only_takes || t / 8 == last {
                            pawn(t);
                        }
                        let start = if self.white { 1 } else { 6 };
                        if s / 8 == start
                            && !only_takes
                            && let Some(u) = step(t, (0, c)).filter(|u| self.sq[*u as usize] == 0)
                        {
                            pawn(u);
                        }
                    }
                }
                N | K => {
                    for d in if p == N { &JUMPS } else { &LINES } {
                        if let Some(t) = step(s, *d) {
                            let o = self.sq[t as usize] * c;
                            if o < 0 || (o == 0 && !only_takes) {
                                add(t, 0);
                            }
                        }
                    }
                    if p == K && !only_takes {
                        let i = if self.white { 0 } else { 2 };
                        let free = |r: std::ops::Range<u8>| r.into_iter().all(|t| self.sq[t as usize] == 0);
                        let safe = |t: u8| !self.attacked(t, !self.white);
                        if self.castle[i] && free(s + 1..s + 3) && safe(s) && safe(s + 1) {
                            add(s + 2, 0);
                        }
                        if self.castle[i + 1] && free(s - 3..s) && safe(s) && safe(s - 1) {
                            add(s - 2, 0);
                        }
                    }
                }
                _ => {
                    let dirs = match p {
                        R => &LINES[..4],
                        B => &LINES[4..],
                        _ => &LINES[..],
                    };
                    for d in dirs {
                        let mut at = s;
                        while let Some(t) = step(at, *d) {
                            let o = self.sq[t as usize] * c;
                            if o < 0 || (o == 0 && !only_takes) {
                                add(t, 0);
                            }
                            if o != 0 {
                                break;
                            }
                            at = t;
                        }
                    }
                }
            }
        }
    }
    pub fn play(&self, m: Move) -> Board {
        let mut b = *self;
        let (f, t) = (m.from as usize, m.to as usize);
        let p = b.sq[f];
        b.sq[f] = 0;
        b.sq[t] = if m.promo != 0 { m.promo * p.signum() } else { p };
        if p.abs() == P && self.ep == Some(m.to) {
            b.sq[if self.white { t - 8 } else { t + 8 }] = 0;
        }
        b.ep = (p.abs() == P && f.abs_diff(t) == 16).then_some(((f + t) / 2) as u8);
        if p.abs() == K && f.abs_diff(t) == 2 {
            let (from, to) = if t > f { (f + 3, f + 1) } else { (f - 4, f - 1) };
            b.sq[to] = b.sq[from];
            b.sq[from] = 0;
        }
        for s in [f, t] {
            match s {
                0 => b.castle[1] = false,
                4 => (b.castle[0], b.castle[1]) = (false, false),
                7 => b.castle[0] = false,
                56 => b.castle[3] = false,
                60 => (b.castle[2], b.castle[3]) = (false, false),
                63 => b.castle[2] = false,
                _ => {}
            }
        }
        b.white = !self.white;
        b
    }
    fn legal(&self, m: Move) -> bool {
        let b = self.play(m);
        !b.attacked(b.king(self.white), b.white)
    }
    pub fn moves(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(48);
        self.pseudo(false, &mut v);
        v.retain(|m| self.legal(*m));
        v
    }
    /// Neither side has enough left to win.
    pub fn too_few(&self) -> bool {
        let left: Vec<i8> = self.sq.iter().map(|p| p.abs()).filter(|p| *p != 0 && *p != K).collect();
        left.is_empty() || (left.len() == 1 && (left[0] == N || left[0] == B))
    }
    /// Two positions are the same for the rule of three if the same moves are possible.
    fn key(&self) -> Board {
        let mut b = *self;
        if b.ep.is_some_and(|e| !b.moves().iter().any(|m| m.to == e && b.sq[m.from as usize].abs() == P)) {
            b.ep = None;
        }
        b
    }
    /// The move as players write it, such as `Nf3` or `exd8=Q+`.
    pub fn write(&self, m: Move) -> String {
        let p = self.sq[m.from as usize].abs();
        let square = |s: u8| format!("{}{}", (b'a' + s % 8) as char, s / 8 + 1);
        let takes = self.sq[m.to as usize] != 0 || (p == P && self.ep == Some(m.to));
        let mut t = String::new();
        if p == K && m.from.abs_diff(m.to) == 2 {
            t += if m.to > m.from { "O-O" } else { "O-O-O" };
        } else {
            if p == P {
                if takes {
                    t.push((b'a' + m.from % 8) as char);
                }
            } else {
                t.push(b" PNBRQK"[p as usize] as char);
                let twins: Vec<u8> = self.moves().iter().filter(|o| o.to == m.to && o.from != m.from && self.sq[o.from as usize].abs() == p).map(|o| o.from).collect();
                if !twins.is_empty() {
                    let own = square(m.from);
                    if twins.iter().all(|s| s % 8 != m.from % 8) {
                        t += &own[..1];
                    } else if twins.iter().all(|s| s / 8 != m.from / 8) {
                        t += &own[1..];
                    } else {
                        t += &own;
                    }
                }
            }
            if takes {
                t.push('x');
            }
            t += &square(m.to);
            if m.promo != 0 {
                t.push('=');
                t.push(b" PNBRQK"[m.promo as usize] as char);
            }
        }
        let b = self.play(m);
        if b.check() {
            t.push(if b.moves().is_empty() { '#' } else { '+' });
        }
        t
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Who has won.
    Mate { white: bool },
    Stalemate,
    Repeated,
    FiftyMoves,
    TooFew,
}

/// Every position of a game, the last one included.
pub fn replay(moves: &[Move]) -> Vec<Board> {
    let mut all = vec![Board::default()];
    for m in moves {
        let b = all[all.len() - 1];
        // Moves out of a damaged file.
        if !b.moves().contains(m) {
            break;
        }
        all.push(b.play(*m));
    }
    all
}

pub fn end(all: &[Board]) -> Option<End> {
    let b = all.last()?;
    if b.moves().is_empty() {
        return Some(if b.check() { End::Mate { white: !b.white } } else { End::Stalemate });
    }
    if b.too_few() {
        return Some(End::TooFew);
    }
    let k = b.key();
    if all.iter().filter(|o| o.white == b.white && o.sq == b.sq && o.key() == k).count() >= 3 {
        return Some(End::Repeated);
    }
    // Moves since a pawn moved or something was taken.
    let count = |b: &Board| b.sq.iter().filter(|p| **p != 0).count();
    let pawns = |b: &Board| b.sq.map(|p| if p.abs() == P { p } else { 0 });
    let quiet = all.iter().rev().take_while(|o| count(o) == count(b) && pawns(o) == pawns(b)).count();
    (quiet > 100).then_some(End::FiftyMoves)
}

// The computer's player ------------------------------------------------------------------

const WORTH: [i32; 7] = [0, 100, 320, 330, 500, 900, 0];
/// Good places for each piece, seen from white, with the eighth rank first.
#[rustfmt::skip]
const PLACE: [[i32; 64]; 6] = [
    [0,0,0,0,0,0,0,0, 50,50,50,50,50,50,50,50, 10,10,20,30,30,20,10,10, 5,5,10,25,25,10,5,5, 0,0,0,20,20,0,0,0, 5,-5,-10,0,0,-10,-5,5, 5,10,10,-20,-20,10,10,5, 0,0,0,0,0,0,0,0],
    [-50,-40,-30,-30,-30,-30,-40,-50, -40,-20,0,0,0,0,-20,-40, -30,0,10,15,15,10,0,-30, -30,5,15,20,20,15,5,-30, -30,0,15,20,20,15,0,-30, -30,5,10,15,15,10,5,-30, -40,-20,0,5,5,0,-20,-40, -50,-40,-30,-30,-30,-30,-40,-50],
    [-20,-10,-10,-10,-10,-10,-10,-20, -10,0,0,0,0,0,0,-10, -10,0,5,10,10,5,0,-10, -10,5,5,10,10,5,5,-10, -10,0,10,10,10,10,0,-10, -10,10,10,10,10,10,10,-10, -10,5,0,0,0,0,5,-10, -20,-10,-10,-10,-10,-10,-10,-20],
    [0,0,0,0,0,0,0,0, 5,10,10,10,10,10,10,5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, 0,0,0,5,5,0,0,0],
    [-20,-10,-10,-5,-5,-10,-10,-20, -10,0,0,0,0,0,0,-10, -10,0,5,5,5,5,0,-10, -5,0,5,5,5,5,0,-5, 0,0,5,5,5,5,0,-5, -10,5,5,5,5,5,0,-10, -10,0,5,0,0,0,0,-10, -20,-10,-10,-5,-5,-10,-10,-20],
    [-30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -20,-30,-30,-40,-40,-30,-30,-20, -10,-20,-20,-20,-20,-20,-20,-10, 20,20,0,0,0,0,20,20, 20,30,10,0,0,10,30,20],
];
const MATE: i32 = 100_000;

/// How good the position is for the side that moves.
fn judge(b: &Board) -> i32 {
    let mut sum = [0i32; 2];
    let mut force = [0i32; 2];
    let mut kings = [0usize; 2];
    for (s, &p) in b.sq.iter().enumerate() {
        if p == 0 {
            continue;
        }
        let (side, k) = ((p < 0) as usize, p.unsigned_abs() as usize);
        let at = if p > 0 { s ^ 56 } else { s };
        if k as i8 == K {
            kings[side] = at;
            continue;
        }
        sum[side] += WORTH[k] + PLACE[k - 1][at];
        if k as i8 != P {
            force[side] += WORTH[k];
        }
    }
    for side in 0..2 {
        let at = kings[side];
        if force[1 - side] > 1300 {
            sum[side] += PLACE[5][at];
        } else {
            // Near the end the king belongs in the middle.
            let edge = |v: usize| (v as i32 * 2 - 7).abs();
            sum[side] -= (edge(at % 8) + edge(at / 8)) * 4;
        }
    }
    let d = sum[0] - sum[1];
    if b.white { d } else { -d }
}

struct Search {
    left: u64,
}
impl Search {
    fn order(b: &Board, v: &mut [Move]) {
        v.sort_by_key(|m| {
            let prey = WORTH[b.sq[m.to as usize].unsigned_abs() as usize];
            -(if prey > 0 { prey * 10 - WORTH[b.sq[m.from as usize].unsigned_abs() as usize] + 10_000 } else { 0 } + m.promo as i32 * 1000)
        });
    }
    /// Goes on until nothing can be taken any more.
    fn quiet(&mut self, b: &Board, mut a: i32, z: i32) -> i32 {
        self.left = self.left.saturating_sub(1);
        let now = judge(b);
        if now >= z || self.left == 0 {
            return now;
        }
        a = a.max(now);
        let mut v = Vec::with_capacity(16);
        b.pseudo(true, &mut v);
        Self::order(b, &mut v);
        for m in v {
            if b.legal(m) {
                let s = -self.quiet(&b.play(m), -z, -a);
                if s >= z {
                    return s;
                }
                a = a.max(s);
            }
        }
        a
    }
    fn look(&mut self, b: &Board, depth: i32, ply: i32, mut a: i32, z: i32) -> i32 {
        let check = b.check();
        // A check is always answered before judging.
        let depth = if check && ply < 20 { depth + 1 } else { depth };
        if depth <= 0 {
            return self.quiet(b, a, z);
        }
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            return 0;
        }
        let mut v = Vec::with_capacity(48);
        b.pseudo(false, &mut v);
        Self::order(b, &mut v);
        let mut any = false;
        for m in v {
            if !b.legal(m) {
                continue;
            }
            any = true;
            let s = -self.look(&b.play(m), depth - 1, ply + 1, -z, -a);
            if s >= z {
                return s;
            }
            a = a.max(s);
        }
        if any { a } else if check { ply - MATE } else { 0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Easy,
    #[default]
    Medium,
    Hard,
}

/// Chooses a move for the side whose turn it is.
pub fn think(all: &[Board], level: Level, rng: &mut Rng) -> Option<Move> {
    let b = *all.last()?;
    let mut v = b.moves();
    rng.shuffle(&mut v);
    Search::order(&b, &mut v);
    if v.len() < 2 {
        return v.first().copied();
    }
    if level == Level::Easy {
        // Sees what can be taken at once, and is often wrong about the rest.
        let mut s = Search { left: u64::MAX };
        return v.into_iter().max_by_key(|m| {
            let n = b.play(*m);
            let mate = n.check() && n.moves().is_empty();
            if mate { MATE } else { -s.quiet(&n, -MATE, MATE) + rng.below(220) as i32 }
        });
    }
    // The browser has only one thread for this, so it gets less time.
    let hard = if cfg!(target_arch = "wasm32") { 400_000 } else { 1_200_000 };
    let (most, nodes) = if level == Level::Medium { (3, 60_000) } else { (12, hard) };
    let mut s = Search { left: nodes };
    let mut best = v[0];
    for depth in 1..=most {
        let (mut a, mut now) = (-MATE * 2, v[0]);
        for m in &v {
            let n = b.play(*m);
            // Coming back to an old position leads to a draw.
            let score = if all.contains(&n) { 0 } else { -s.look(&n, depth - 1, 1, -MATE * 2, -a) };
            if s.left == 0 {
                return Some(best);
            }
            if score > a {
                (a, now) = (score, *m);
            }
        }
        best = now;
        // The best one first makes the next round quicker.
        let i = v.iter().position(|m| *m == best).unwrap();
        v[..=i].rotate_right(1);
        if a.abs() > MATE - 100 {
            break;
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(b: &Board, depth: u32) -> u64 {
        let v = b.moves();
        if depth == 1 { v.len() as u64 } else { v.iter().map(|m| count(&b.play(*m), depth - 1)).sum() }
    }

    /// The numbers of possible games are well known, and only right if every rule is.
    #[test]
    fn finds_exactly_the_legal_moves() {
        for (t, depth, want) in [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -", 4, 197_281),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -", 3, 97_862),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -", 5, 674_624),
            ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq -", 4, 422_333),
            ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -", 3, 62_379),
        ] {
            assert_eq!(count(&Board::read(t).unwrap(), depth), want, "{t}");
        }
    }

    fn at(t: &str) -> u8 {
        let b = t.as_bytes();
        (b[1] - b'1') * 8 + b[0] - b'a'
    }
    fn m(t: &str) -> Move {
        Move { from: at(&t[..2]), to: at(&t[2..4]), promo: 0 }
    }

    #[test]
    fn games_end_as_they_should() {
        let fool = replay(&["f2f3", "e7e5", "g2g4", "d8h4"].map(m));
        assert_eq!(end(&fool), Some(End::Mate { white: false }));
        assert_eq!(fool[3].write(m("d8h4")), "Qh4#");
        let back: Vec<Move> = ["g1f3", "g8f6", "f3g1", "f6g8"].map(m).repeat(2);
        assert_eq!(end(&replay(&back)), Some(End::Repeated));
        assert_eq!(end(&replay(&back[..7])), None);
        let one = |t| end(&[Board::read(t).unwrap()]);
        assert_eq!(one("7k/5Q2/6K1/8/8/8/8/8 b - -"), Some(End::Stalemate));
        assert_eq!(one("7k/8/6K1/8/8/8/8/6N1 b - -"), Some(End::TooFew));
        assert_eq!(one("7k/8/6K1/8/8/8/8/6R1 b - -"), None);
        // A move that is not possible ends a damaged game.
        assert_eq!(replay(&[m("e2e4"), m("e2e4")]).len(), 2);
    }

    #[test]
    fn moves_are_written_as_usual() {
        let b = Board::read("r3k2r/1P6/8/8/3pP3/8/N3N3/R3K2R b KQkq e3").unwrap();
        assert_eq!(b.write(m("d4e3")), "dxe3");
        assert_eq!(b.write(m("e8g8")), "O-O");
        let b = Board { white: true, ep: None, ..b };
        assert_eq!(b.write(m("a2c3")), "Nac3");
        assert_eq!(b.write(Move { promo: Q, ..m("b7a8") }), "bxa8=Q+");
        assert_eq!(b.write(m("e1c1")), "O-O-O");
    }

    #[test]
    fn the_computer_takes_and_mates() {
        let mut r = Rng::new(1);
        for level in [Level::Easy, Level::Medium, Level::Hard] {
            let b = Board::read("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - -").unwrap();
            assert_eq!(b.write(think(&[b], level, &mut r).unwrap()), "Rd8#", "{level:?}");
        }
        for level in [Level::Medium, Level::Hard] {
            let b = Board::read("k7/8/8/3q4/8/2N5/8/K7 w - -").unwrap();
            assert_eq!(b.write(think(&[b], level, &mut r).unwrap()), "Nxd5", "{level:?}");
        }
        // Mate in two.
        let b = Board::read("7k/8/8/8/8/8/R7/1R2K3 w - -").unwrap();
        let mut all = vec![b];
        for _ in 0..3 {
            let b = all[all.len() - 1];
            all.push(b.play(think(&all, Level::Hard, &mut r).unwrap()));
            if end(&all).is_some() {
                break;
            }
        }
        assert_eq!(end(&all), Some(End::Mate { white: true }));
    }

    #[test]
    fn stronger_levels_win() {
        for seed in 0..2 {
            let mut r = Rng::new(seed);
            let mut all = vec![Board::default()];
            let strong = seed == 0;
            while end(&all).is_none() && all.len() < 240 {
                let level = if all[all.len() - 1].white == strong { Level::Medium } else { Level::Easy };
                let b = all[all.len() - 1];
                all.push(b.play(think(&all, level, &mut r).unwrap()));
            }
            let lost = End::Mate { white: !strong };
            assert_ne!(end(&all), Some(lost));
            let mut s = judge(&all[all.len() - 1]);
            if all[all.len() - 1].white != strong {
                s = -s;
            }
            assert!(end(&all) == Some(End::Mate { white: strong }) || s > 300, "{:?} {s}", end(&all));
        }
    }
}
