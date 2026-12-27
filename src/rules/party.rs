//! The rules of the games where people choose one thing after the other. Everything that can be chosen has a number.
//! The same choices give the same game on every screen; chance comes only from the seed.

use crate::rng::Rng;

pub enum End {
    /// Who, and what happened, such as "Five in a row."
    Win(usize, String),
    Draw(&'static str),
    /// The most points win.
    Points,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tap {
    No,
    /// The first half of a move: what to move.
    Pick,
    Go,
}
pub trait Play {
    /// What this player may do with a thing. `pick` is what they picked before.
    fn can(&self, who: usize, pick: Option<usize>, i: usize) -> Tap;
    /// Does it, after `can` said so.
    fn act(&mut self, who: usize, pick: Option<usize>, i: usize);
    /// None if it is over, or everybody plays at once.
    fn turn(&self) -> Option<usize>;
    fn end(&self) -> Option<End>;
    fn name(&self, i: usize) -> String;
    fn points(&self) -> Option<Vec<i32>> {
        None
    }
    /// Sent along with every choice, so that one that comes too late does not count for the next question.
    fn tag(&self) -> Option<usize> {
        None
    }
    /// The one whose turn it is has left.
    fn skip(&mut self) {}
    fn note(&self, _names: &[String]) -> String {
        String::new()
    }
}
fn next(turn: usize, n: usize) -> usize {
    (turn + 1) % n
}
const ROUND: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
fn on(x: i32, y: i32, w: usize, h: usize) -> bool {
    x >= 0 && y >= 0 && x < w as i32 && y < h as i32
}

// So many in a row -----------------------------------------------------------------------

pub struct Row {
    pub n: usize,
    pub need: usize,
    pub cells: Vec<Option<usize>>,
    pub last: Option<usize>,
    pub line: Vec<usize>,
    turn: usize,
}
impl Row {
    pub fn new(n: usize, need: usize) -> Row {
        Row { n, need, cells: vec![None; n * n], last: None, line: vec![], turn: 0 }
    }
}
impl Play for Row {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && self.cells.get(i) == Some(&None) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        self.cells[i] = Some(who);
        self.last = Some(i);
        self.turn = 1 - who;
        let n = self.n;
        for (dx, dy) in &ROUND[..4] {
            let run = |s: i32| (1..n as i32).map(move |k| ((i % n) as i32 + dx * k * s, (i / n) as i32 + dy * k * s)).take_while(|p| on(p.0, p.1, n, n) && self.cells[p.1 as usize * n + p.0 as usize] == Some(who)).map(|p| p.1 as usize * n + p.0 as usize);
            let line: Vec<usize> = run(1).chain(run(-1)).chain([i]).collect();
            if line.len() >= self.need {
                self.line = line;
                return;
            }
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        if let Some(i) = self.line.first() {
            return Some(End::Win(self.cells[*i].unwrap_or(0), format!("{} in a row.", if self.need == 3 { "Three" } else { "Five" })));
        }
        self.cells.iter().all(|c| c.is_some()).then_some(End::Draw("The board is full: a draw"))
    }
    fn name(&self, i: usize) -> String {
        format!("Row {} column {}", i / self.n + 1, i % self.n + 1)
    }
}

// Reversi --------------------------------------------------------------------------------

pub struct Reversi {
    pub cells: [Option<usize>; 64],
    pub last: Option<usize>,
    pub turned: Vec<usize>,
    turn: usize,
    passed: bool,
}
impl Default for Reversi {
    fn default() -> Self {
        let mut cells = [None; 64];
        for (i, s) in [(27, 1), (28, 0), (35, 0), (36, 1)] {
            cells[i] = Some(s);
        }
        Reversi { cells, last: None, turned: vec![], turn: 0, passed: false }
    }
}
impl Reversi {
    fn turns(&self, who: usize, i: usize) -> Vec<usize> {
        let mut all = vec![];
        if i >= 64 || self.cells[i].is_some() {
            return all;
        }
        for (dx, dy) in ROUND {
            let (mut x, mut y) = ((i % 8) as i32 + dx, (i / 8) as i32 + dy);
            let mut line = vec![];
            while on(x, y, 8, 8) {
                let k = (y * 8 + x) as usize;
                match self.cells[k] {
                    Some(s) if s != who => line.push(k),
                    Some(_) => {
                        all.append(&mut line);
                        break;
                    }
                    None => break,
                }
                (x, y) = (x + dx, y + dy);
            }
        }
        all
    }
    fn stuck(&self, who: usize) -> bool {
        (0..64).all(|i| self.turns(who, i).is_empty())
    }
}
impl Play for Reversi {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn == who && !self.turns(who, i).is_empty() { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        self.turned = self.turns(who, i);
        for k in self.turned.iter().chain([&i]) {
            self.cells[*k] = Some(who);
        }
        self.last = Some(i);
        self.passed = self.stuck(1 - who);
        self.turn = if self.passed { who } else { 1 - who };
    }
    fn turn(&self) -> Option<usize> {
        (!self.stuck(self.turn)).then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        self.stuck(self.turn).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        square(i)
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some((0..2).map(|s| self.cells.iter().filter(|c| **c == Some(s)).count() as i32).collect())
    }
    fn note(&self, names: &[String]) -> String {
        if self.passed { format!("{} cannot move.", names[1 - self.turn]) } else { String::new() }
    }
}
fn square(i: usize) -> String {
    format!("{}{}", (b'a' + (i % 8) as u8) as char, 8 - i / 8)
}

// Checkers -------------------------------------------------------------------------------

/// 0 is empty, 1 and 2 are the first player's man and king, 3 and 4 the second's.
pub struct Checkers {
    pub cells: [u8; 64],
    pub last: Vec<usize>,
    turn: usize,
    /// This piece has to take on.
    pub on: Option<usize>,
    quiet: u32,
}
impl Default for Checkers {
    fn default() -> Self {
        let cells = std::array::from_fn(|i| match (i / 8, (i / 8 + i % 8) % 2) { (0..=2, 1) => 3, (5..=7, 1) => 1, _ => 0 });
        Checkers { cells, last: vec![], turn: 0, on: None, quiet: 0 }
    }
}
impl Checkers {
    pub fn side(&self, i: usize) -> Option<usize> {
        (self.cells[i] > 0).then(|| (self.cells[i] as usize - 1) / 2)
    }
    /// From, to, and what is taken.
    pub fn moves(&self, who: usize) -> Vec<(usize, usize, Option<usize>)> {
        let mut all = vec![];
        for i in (0..64).filter(|i| self.side(*i) == Some(who) && self.on.is_none_or(|o| o == *i)) {
            let king = self.cells[i] % 2 == 0;
            for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                if !king && dy != [-1, 1][who] {
                    continue;
                }
                let at = |k: i32| {
                    let (x, y) = ((i % 8) as i32 + dx * k, (i / 8) as i32 + dy * k);
                    on(x, y, 8, 8).then_some((y * 8 + x) as usize)
                };
                let Some(a) = at(1) else { continue };
                match self.side(a) {
                    None if self.on.is_none() => all.push((i, a, None)),
                    Some(s) if s != who => {
                        if let Some(b) = at(2).filter(|b| self.cells[*b] == 0) {
                            all.push((i, b, Some(a)));
                        }
                    }
                    _ => {}
                }
            }
        }
        // Who can take has to.
        if all.iter().any(|m| m.2.is_some()) {
            all.retain(|m| m.2.is_some());
        }
        all
    }
}
impl Play for Checkers {
    fn can(&self, who: usize, pick: Option<usize>, i: usize) -> Tap {
        if self.turn != who || self.quiet >= 80 {
            return Tap::No;
        }
        let all = self.moves(who);
        let from = self.on.or(pick);
        if all.iter().any(|m| Some(m.0) == from && m.1 == i) {
            Tap::Go
        } else if all.iter().any(|m| m.0 == i) {
            Tap::Pick
        } else {
            Tap::No
        }
    }
    fn act(&mut self, who: usize, pick: Option<usize>, i: usize) {
        let from = self.on.or(pick);
        let Some((f, t, over)) = self.moves(who).into_iter().find(|m| Some(m.0) == from && m.1 == i) else { return };
        let mut p = std::mem::take(&mut self.cells[f]);
        self.quiet = if over.is_some() || p % 2 == 1 { 0 } else { self.quiet + 1 };
        let crowned = p % 2 == 1 && t / 8 == [0, 7][who];
        p += crowned as u8;
        self.cells[t] = p;
        if self.on.is_none() {
            self.last = vec![f];
        }
        self.last.push(t);
        self.on = None;
        if let Some(o) = over {
            self.cells[o] = 0;
            self.on = Some(t);
            if !crowned && self.moves(who).iter().any(|m| m.2.is_some()) {
                return;
            }
            self.on = None;
        }
        self.turn = 1 - who;
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        if self.moves(self.turn).is_empty() {
            return Some(End::Win(1 - self.turn, "No move is left.".into()));
        }
        (self.quiet >= 80).then_some(End::Draw("Nothing was taken for a long time: a draw"))
    }
    fn name(&self, i: usize) -> String {
        format!("{}{}", square(i), ["", " blue", " blue king", " pink", " pink king"][self.cells[i] as usize])
    }
    fn note(&self, _: &[String]) -> String {
        if self.on.is_some() { "Take on!".into() } else if self.end().is_none() && self.moves(self.turn)[0].2.is_some() { "A piece has to be taken.".into() } else { String::new() }
    }
}

// Hex ------------------------------------------------------------------------------------

pub const HEX: usize = 9;
#[derive(Default)]
pub struct Hex {
    pub cells: [[Option<usize>; HEX]; HEX],
    pub last: Option<usize>,
    pub path: Vec<usize>,
    turn: usize,
}
impl Play for Hex {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && i < HEX * HEX && self.cells[i / HEX][i % HEX].is_none() { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        self.cells[i / HEX][i % HEX] = Some(who);
        (self.last, self.turn) = (Some(i), 1 - who);
        // The first player goes from left to right, the second from top to bottom.
        let far = |c: usize| if who == 0 { c % HEX } else { c / HEX };
        let mut from = [usize::MAX; HEX * HEX];
        let mut open: Vec<usize> = (0..HEX * HEX).filter(|c| far(*c) == 0 && self.cells[c / HEX][c % HEX] == Some(who)).collect();
        open.iter().for_each(|c| from[*c] = *c);
        let mut k = 0;
        while k < open.len() {
            let c = open[k];
            k += 1;
            if far(c) == HEX - 1 {
                let mut p = c;
                self.path = vec![p];
                while from[p] != p {
                    p = from[p];
                    self.path.push(p);
                }
                return;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
                let (x, y) = ((c % HEX) as i32 + dx, (c / HEX) as i32 + dy);
                if on(x, y, HEX, HEX) && self.cells[y as usize][x as usize] == Some(who) {
                    let n = y as usize * HEX + x as usize;
                    if from[n] == usize::MAX {
                        from[n] = c;
                        open.push(n);
                    }
                }
            }
        }
    }
    fn turn(&self) -> Option<usize> {
        self.path.is_empty().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        (!self.path.is_empty()).then(|| End::Win(1 - self.turn, "Connected.".into()))
    }
    fn name(&self, i: usize) -> String {
        format!("Row {} column {}", i / HEX + 1, i % HEX + 1)
    }
}

// Dots and boxes -------------------------------------------------------------------------

pub const BW: usize = 6;
pub const BH: usize = 5;
/// The lines that lie, then the ones that stand.
pub const LYING: usize = BW * (BH + 1);
pub struct Boxes {
    pub lines: Vec<Option<usize>>,
    pub boxes: Vec<Option<usize>>,
    pub last: Option<usize>,
    n: usize,
    turn: usize,
}
impl Boxes {
    pub fn new(n: usize) -> Boxes {
        Boxes { lines: vec![None; LYING + (BW + 1) * BH], boxes: vec![None; BW * BH], last: None, n, turn: 0 }
    }
    pub fn around(b: usize) -> [usize; 4] {
        let (x, y) = (b % BW, b / BW);
        [b, b + BW, LYING + y * (BW + 1) + x, LYING + y * (BW + 1) + x + 1]
    }
}
impl Play for Boxes {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && self.lines.get(i) == Some(&None) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        (self.lines[i], self.last) = (Some(who), Some(i));
        let mut any = false;
        for b in 0..self.boxes.len() {
            if self.boxes[b].is_none() && Self::around(b).iter().all(|l| self.lines[*l].is_some()) {
                self.boxes[b] = Some(who);
                any = true;
            }
        }
        if !any {
            self.skip();
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        self.boxes.iter().all(|b| b.is_some()).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        format!("Line {}", i + 1)
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some((0..self.n).map(|s| self.boxes.iter().filter(|b| **b == Some(s)).count() as i32).collect())
    }
    fn skip(&mut self) {
        self.turn = next(self.turn, self.n);
    }
}

// Mancala --------------------------------------------------------------------------------

/// Pits 0 to 5 and store 6 belong to the first player, 7 to 12 and 13 to the second.
pub struct Mancala {
    pub pits: [u32; 14],
    pub last: Option<usize>,
    pub again: bool,
    turn: usize,
}
impl Default for Mancala {
    fn default() -> Self {
        Mancala { pits: std::array::from_fn(|i| if i % 7 == 6 { 0 } else { 4 }), last: None, again: false, turn: 0 }
    }
}
impl Mancala {
    fn left(&self, who: usize) -> u32 {
        self.pits[who * 7..who * 7 + 6].iter().sum()
    }
}
impl Play for Mancala {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && i < 14 && i / 7 == who && i % 7 < 6 && self.pits[i] > 0 { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        let mut hand = std::mem::take(&mut self.pits[i]);
        let mut at = i;
        while hand > 0 {
            at = (at + 1) % 14;
            if at != (1 - who) * 7 + 6 {
                self.pits[at] += 1;
                hand -= 1;
            }
        }
        self.last = Some(i);
        let store = who * 7 + 6;
        self.again = at == store;
        if at / 7 == who && at != store && self.pits[at] == 1 && self.pits[12 - at] > 0 {
            self.pits[store] += 1 + std::mem::take(&mut self.pits[12 - at]);
            self.pits[at] = 0;
        }
        if self.left(0) == 0 || self.left(1) == 0 {
            for s in 0..2 {
                self.pits[s * 7 + 6] += self.left(s);
                self.pits[s * 7..s * 7 + 6].fill(0);
            }
        } else if !self.again {
            self.turn = 1 - who;
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        (self.left(0) + self.left(1) == 0).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        format!("Pit {} with {}", i % 7 + 1, self.pits[i])
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(vec![self.pits[6] as i32, self.pits[13] as i32])
    }
    fn note(&self, _: &[String]) -> String {
        if self.again && self.end().is_none() { "Again:".into() } else { String::new() }
    }
}

// Battleships ----------------------------------------------------------------------------

pub struct Ships {
    /// The ships of each player, as fields.
    pub fleet: [Vec<Vec<usize>>; 2],
    /// Where the other one has shot.
    pub shots: [[bool; 100]; 2],
    pub last: Option<(usize, usize)>,
    turn: usize,
}
impl Ships {
    pub fn new(seed: u64) -> Ships {
        let mut rng = Rng::new(seed);
        let mut fleet = [vec![], vec![]];
        for f in &mut fleet {
            for len in [5, 4, 3, 3, 2] {
                loop {
                    let lies = rng.below(2) == 0;
                    let (a, b) = (rng.below(11 - len), rng.below(10));
                    let ship: Vec<usize> = (0..len).map(|k| if lies { b * 10 + a + k } else { (a + k) * 10 + b }).collect();
                    if !f.iter().flatten().any(|c| ship.contains(c)) {
                        f.push(ship);
                        break;
                    }
                }
            }
        }
        Ships { fleet, shots: [[false; 100]; 2], last: None, turn: 0 }
    }
    pub fn ship(&self, of: usize, i: usize) -> Option<&Vec<usize>> {
        self.fleet[of].iter().find(|s| s.contains(&i))
    }
    pub fn sunk(&self, of: usize, ship: &[usize]) -> bool {
        ship.iter().all(|c| self.shots[of][*c])
    }
}
impl Play for Ships {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && i < 100 && !self.shots[1 - who][i] { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        let you = 1 - who;
        self.shots[you][i] = true;
        self.last = Some((you, i));
        if self.ship(you, i).is_none() {
            self.turn = you;
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        (0..2).find(|s| self.fleet[*s].iter().all(|f| self.sunk(*s, f))).map(|s| End::Win(1 - s, "All ships are sunk.".into()))
    }
    fn name(&self, i: usize) -> String {
        format!("Water {}{}", (b'A' + (i % 10) as u8) as char, i / 10 + 1)
    }
    fn note(&self, _: &[String]) -> String {
        match self.last {
            Some((of, i)) => match self.ship(of, i) { Some(s) if self.sunk(of, s) => "Sunk!", Some(_) => "Hit!", None => "Missed." }.into(),
            None => String::new(),
        }
    }
}

// Pairs ----------------------------------------------------------------------------------

pub struct Pairs {
    pub cards: Vec<usize>,
    pub owner: Vec<Option<usize>>,
    pub open: Vec<usize>,
    pub tries: usize,
    n: usize,
    turn: usize,
}
impl Pairs {
    pub fn new(n: usize, seed: u64) -> Pairs {
        let mut cards: Vec<usize> = (0..30).map(|i| i / 2).collect();
        Rng::new(seed).shuffle(&mut cards);
        Pairs { cards, owner: vec![None; 30], open: vec![], tries: 0, n, turn: 0 }
    }
}
impl Play for Pairs {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        let free = self.owner.get(i) == Some(&None) && !(self.open.len() == 1 && self.open[0] == i);
        if self.turn == who && free { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        // Two that do not match stay open until somebody goes on.
        if self.open.len() == 2 {
            self.open.clear();
        }
        self.open.push(i);
        if let [a, b] = self.open[..] {
            self.tries += 1;
            if self.cards[a] == self.cards[b] {
                (self.owner[a], self.owner[b]) = (Some(who), Some(who));
                self.open.clear();
            } else {
                self.turn = next(who, self.n);
            }
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        self.owner.iter().all(|o| o.is_some()).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        format!("Card {}", i + 1)
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some((0..self.n).map(|s| self.owner.iter().filter(|o| **o == Some(s)).count() as i32 / 2).collect())
    }
    fn skip(&mut self) {
        if self.open.len() == 1 {
            self.open.clear();
        }
        self.turn = next(self.turn, self.n);
    }
    fn note(&self, _: &[String]) -> String {
        if self.n == 1 { format!("{} tries.", self.tries) } else { String::new() }
    }
}

// Five dice ------------------------------------------------------------------------------

pub const SHEET: [&str; 13] = ["Ones", "Twos", "Threes", "Fours", "Fives", "Sixes", "Three alike", "Four alike", "Full house", "Four in order", "Five in order", "Five alike", "Any dice"];
pub struct Dice {
    pub dice: [usize; 5],
    pub keep: [bool; 5],
    pub rolls: usize,
    pub sheet: Vec<[Option<i32>; 13]>,
    turn: usize,
    rng: Rng,
}
impl Dice {
    pub fn new(n: usize, seed: u64) -> Dice {
        Dice { dice: [1, 2, 3, 4, 5], keep: [false; 5], rolls: 0, sheet: vec![[None; 13]; n], turn: 0, rng: Rng::new(seed) }
    }
    pub fn worth(&self, k: usize) -> i32 {
        let mut c = [0; 7];
        self.dice.iter().for_each(|d| c[*d] += 1);
        let (sum, most) = (self.dice.iter().sum::<usize>() as i32, *c.iter().max().unwrap_or(&0));
        let run = |n: usize| c[1..].windows(n).any(|w| w.iter().all(|x| *x > 0));
        match k {
            0..=5 => (c[k + 1] * (k + 1)) as i32,
            6 if most >= 3 => sum,
            7 if most >= 4 => sum,
            8 if most == 5 || c.contains(&3) && c.contains(&2) => 25,
            9 if run(4) => 30,
            10 if run(5) => 40,
            11 if most == 5 => 50,
            12 => sum,
            _ => 0,
        }
    }
    fn pass(&mut self) {
        (self.turn, self.rolls, self.keep) = (next(self.turn, self.sheet.len()), 0, [false; 5]);
    }
    /// Whose sheet is shown.
    pub fn now(&self) -> usize {
        self.turn
    }
}
impl Play for Dice {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        let ok = match i {
            0..=4 => (1..3).contains(&self.rolls),
            5 => self.rolls < 3 && !self.keep.iter().all(|k| *k),
            6..=18 => self.rolls > 0 && self.sheet[who][i - 6].is_none(),
            _ => false,
        };
        if ok && self.turn() == Some(who) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        match i {
            0..=4 => self.keep[i] ^= true,
            5 => {
                for k in 0..5 {
                    if !self.keep[k] {
                        self.dice[k] = self.rng.below(6) + 1;
                    }
                }
                self.rolls += 1;
            }
            _ => {
                self.sheet[who][i - 6] = Some(self.worth(i - 6));
                self.pass();
            }
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        // Somebody who left does not hold up the others: the one after them would have a full sheet.
        self.sheet[self.turn].iter().all(|s| s.is_some()).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        match i { 0..=4 => format!("Die {} shows {}", i + 1, self.dice[i]), 5 => "Roll".into(), _ => SHEET[i - 6].into() }
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.sheet.iter().map(|s| {
            let up: i32 = s[..6].iter().flatten().sum();
            s.iter().flatten().sum::<i32>() + if up >= 63 { 35 } else { 0 }
        }).collect())
    }
    fn skip(&mut self) {
        self.pass();
    }
    fn note(&self, _: &[String]) -> String {
        match self.rolls { 0 => String::new(), 3 => "Choose a line.".into(), r => format!("Choose dice to keep, {} more.", if r == 1 { "two rolls" } else { "one roll" }) }
    }
}

// Snakes and ladders ---------------------------------------------------------------------

/// From where to where. Down is a snake.
pub const JUMPS: [(usize, usize); 17] = [(4, 14), (9, 31), (17, 7), (20, 38), (28, 84), (40, 59), (51, 67), (54, 34), (62, 19), (63, 81), (64, 60), (71, 91), (87, 24), (93, 73), (95, 75), (98, 79), (47, 26)];
pub struct Ladders {
    pub at: Vec<usize>,
    pub die: usize,
    /// Who moved last: from, to, and where a ladder or snake brought them.
    pub last: Option<(usize, usize, usize, usize)>,
    turn: usize,
    rng: Rng,
}
impl Ladders {
    pub fn new(n: usize, seed: u64) -> Ladders {
        Ladders { at: vec![0; n], die: 6, last: None, turn: 0, rng: Rng::new(seed) }
    }
}
impl Play for Ladders {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if i == 0 && self.turn() == Some(who) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, _: usize) {
        self.die = self.rng.below(6) + 1;
        let from = self.at[who];
        let to = (from + self.die).min(100);
        let end = JUMPS.iter().find(|j| j.0 == to).map_or(to, |j| j.1);
        self.at[who] = end;
        self.last = Some((who, from, to, end));
        if self.die != 6 {
            self.skip();
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        self.at.iter().position(|a| *a >= 100).map(|w| End::Win(w, "At the top.".into()))
    }
    fn name(&self, _: usize) -> String {
        "Roll".into()
    }
    fn skip(&mut self) {
        self.turn = next(self.turn, self.at.len());
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.at.iter().map(|a| *a as i32).collect())
    }
    fn note(&self, names: &[String]) -> String {
        match self.last {
            Some((w, _, to, end)) if end > to => format!("A ladder for {}!", names[w]),
            Some((w, _, to, end)) if end < to => format!("A snake got {}.", names[w]),
            Some((w, ..)) if self.die == 6 && self.end().is_none() => format!("A six: {} rolls again.", names[w]),
            _ => String::new(),
        }
    }
}

// Quick sums -----------------------------------------------------------------------------

pub const GOAL: i32 = 10;
pub struct Sums {
    pub text: String,
    pub choice: [i32; 6],
    pub wrong: [bool; 6],
    right: usize,
    pub count: usize,
    pub points: Vec<i32>,
    last: Option<(usize, String)>,
    rng: Rng,
}
impl Sums {
    pub fn new(n: usize, seed: u64) -> Sums {
        let mut s = Sums { text: String::new(), choice: [0; 6], wrong: [false; 6], right: 0, count: 0, points: vec![0; n], last: None, rng: Rng::new(seed) };
        s.ask();
        s
    }
    fn ask(&mut self) {
        let r = &mut self.rng;
        let (text, v) = match r.below(3) {
            0 => {
                let (a, b) = (r.below(80) + 11, r.below(80) + 11);
                (format!("{a} + {b}"), a + b)
            }
            1 => {
                let (a, b) = (r.below(80) + 11, r.below(60) + 5);
                (format!("{} − {b}", a + b), a)
            }
            _ => {
                let (a, b) = (r.below(10) + 3, r.below(10) + 3);
                (format!("{a} × {b}"), a * b)
            }
        };
        let mut all = vec![v as i32];
        while all.len() < 6 {
            let near = v as i32 + [1, -1, 2, -2, 10, -10, 5, -5, 3, -3][r.below(10)];
            if near > 0 && !all.contains(&near) {
                all.push(near);
            }
        }
        r.shuffle(&mut all);
        self.right = all.iter().position(|x| *x == v as i32).unwrap_or(0);
        self.choice.copy_from_slice(&all);
        (self.text, self.wrong) = (text, [false; 6]);
        self.count += 1;
    }
}
impl Play for Sums {
    fn can(&self, _: usize, tag: Option<usize>, i: usize) -> Tap {
        if tag == Some(self.count) && i < 6 && !self.wrong[i] && self.end().is_none() { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        if i == self.right {
            self.points[who] += 1;
            self.last = Some((who, format!("{} = {}", self.text, self.choice[i])));
            self.ask();
        } else {
            self.points[who] -= 1;
            self.wrong[i] = true;
        }
    }
    fn turn(&self) -> Option<usize> {
        None
    }
    fn end(&self) -> Option<End> {
        (self.points.iter().any(|p| *p >= GOAL) || self.count > 60).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        self.choice[i].to_string()
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.points.clone())
    }
    fn tag(&self) -> Option<usize> {
        Some(self.count)
    }
    fn note(&self, names: &[String]) -> String {
        self.last.as_ref().map_or("Who is first?".into(), |(w, t)| format!("{}: {t}", names[*w]))
    }
}

// Guess the word -------------------------------------------------------------------------

const WORDS: [(&str, &str); 4] = [
    ("Animal", "ELEPHANT GIRAFFE PENGUIN DOLPHIN SQUIRREL HEDGEHOG KANGAROO CROCODILE BUTTERFLY OCTOPUS LEOPARD HAMSTER TORTOISE PARROT RACCOON BEAVER OSTRICH WALRUS SPIDER CHIMPANZEE FLAMINGO LOBSTER REINDEER JELLYFISH GORILLA"),
    ("Food", "PANCAKE SPAGHETTI SANDWICH CHOCOLATE PINEAPPLE BROCCOLI CUCUMBER STRAWBERRY OMELETTE CINNAMON AVOCADO BLUEBERRY DUMPLING MUSHROOM POPCORN BURRITO CHEESECAKE PRETZEL LASAGNA RASPBERRY COCONUT WAFFLE PUMPKIN NOODLES YOGURT"),
    ("Place", "CANADA AUSTRALIA PORTUGAL MEXICO ICELAND LIGHTHOUSE AIRPORT MUSEUM HOSPITAL NORWAY JAPAN DESERT VOLCANO LIBRARY CASTLE BRAZIL STADIUM PYRAMID HARBOUR GERMANY ISLAND WATERFALL EGYPT BAKERY THAILAND"),
    ("Thing", "UMBRELLA BICYCLE TELESCOPE KEYBOARD GUITAR BACKPACK CANDLE SCISSORS TOOTHBRUSH HELICOPTER MICROSCOPE PILLOW LADDER COMPASS TRUMPET SUBMARINE BLANKET WINDMILL PARACHUTE ROCKET CAMERA HAMMER BALLOON SUITCASE ZIPPER"),
];
pub const MISSES: usize = 8;
const ROUNDS: usize = 5;
pub struct Words {
    all: Vec<(&'static str, &'static str)>,
    pub round: usize,
    pub tried: [bool; 26],
    pub misses: usize,
    points: Vec<i32>,
    last: String,
    turn: usize,
}
impl Words {
    pub fn new(n: usize, seed: u64) -> Words {
        let mut all: Vec<_> = WORDS.iter().flat_map(|(k, w)| w.split(' ').map(|w| (*k, w))).collect();
        Rng::new(seed).shuffle(&mut all);
        all.truncate(ROUNDS);
        Words { all, round: 0, tried: [false; 26], misses: 0, points: vec![0; n], last: String::new(), turn: 0 }
    }
    pub fn word(&self) -> (&'static str, &'static str) {
        self.all[self.round.min(ROUNDS - 1)]
    }
    pub fn has(&self, c: u8) -> bool {
        self.tried[(c - b'A') as usize]
    }
}
impl Play for Words {
    fn can(&self, who: usize, tag: Option<usize>, i: usize) -> Tap {
        if tag == self.tag() && self.turn() == Some(who) && i < 26 && !self.tried[i] { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        self.tried[i] = true;
        let w = self.word().1;
        let hits = w.bytes().filter(|c| *c == b'A' + i as u8).count();
        self.points[who] += hits as i32;
        let solved = w.bytes().all(|c| self.has(c));
        if hits == 0 {
            self.misses += 1;
            self.skip();
        }
        if solved || self.misses == MISSES {
            if solved {
                self.points[who] += 2;
            }
            self.last = w.into();
            (self.round, self.tried, self.misses) = (self.round + 1, [false; 26], 0);
        }
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        (self.round >= ROUNDS).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        ((b'A' + i as u8) as char).to_string()
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.points.clone())
    }
    fn tag(&self) -> Option<usize> {
        Some(self.round)
    }
    fn skip(&mut self) {
        self.turn = next(self.turn, self.points.len());
    }
    fn note(&self, _: &[String]) -> String {
        if self.last.is_empty() { String::new() } else { format!("It was {}.", self.last) }
    }
}

// Colour flood ---------------------------------------------------------------------------

pub const FW: usize = 14;
pub const FH: usize = 10;
pub struct Flood {
    pub cells: Vec<usize>,
    pub owner: Vec<Option<usize>>,
    turn: usize,
    idle: usize,
}
impl Flood {
    pub fn new(seed: u64) -> Flood {
        let mut rng = Rng::new(seed);
        let mut cells: Vec<usize> = (0..FW * FH).map(|_| rng.below(6)).collect();
        let n = cells.len();
        if cells[0] == cells[n - 1] {
            cells[0] = (cells[0] + 1) % 6;
        }
        let mut f = Flood { cells, owner: vec![None; n], turn: 0, idle: 0 };
        (f.owner[0], f.owner[n - 1]) = (Some(0), Some(1));
        (f.grow(0), f.grow(1));
        f
    }
    fn color(&self, who: usize) -> usize {
        self.cells[if who == 0 { 0 } else { FW * FH - 1 }]
    }
    fn grow(&mut self, who: usize) -> usize {
        let c = self.color(who);
        let mut open: Vec<usize> = (0..FW * FH).filter(|i| self.owner[*i] == Some(who)).collect();
        let before = open.len();
        let mut k = 0;
        while k < open.len() {
            let (x, y) = ((open[k] % FW) as i32, (open[k] / FW) as i32);
            k += 1;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = ((y + dy) * FW as i32 + x + dx) as usize;
                if on(x + dx, y + dy, FW, FH) && self.owner[n].is_none() && self.cells[n] == c {
                    self.owner[n] = Some(who);
                    open.push(n);
                }
            }
        }
        open.len() - before
    }
}
impl Play for Flood {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && i < 6 && i != self.color(0) && i != self.color(1) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        for k in 0..self.cells.len() {
            if self.owner[k] == Some(who) {
                self.cells[k] = i;
            }
        }
        self.idle = if self.grow(who) > 0 { 0 } else { self.idle + 1 };
        self.turn = 1 - who;
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        let half = (FW * FH / 2) as i32;
        let p = self.points()?;
        (p[0] > half || p[1] > half || p[0] + p[1] == 2 * half || self.idle >= 10).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        ["Blue", "Pink", "Yellow", "Green", "Orange", "Violet"][i].into()
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some((0..2).map(|s| self.owner.iter().filter(|o| **o == Some(s)).count() as i32).collect())
    }
}

// Lucky fifty ----------------------------------------------------------------------------

pub const FIFTY: i32 = 50;
pub struct Lucky {
    pub die: usize,
    pub pot: i32,
    pub points: Vec<i32>,
    last: Option<(usize, i32)>,
    turn: usize,
    rng: Rng,
}
impl Lucky {
    pub fn new(n: usize, seed: u64) -> Lucky {
        Lucky { die: 6, pot: 0, points: vec![0; n], last: None, turn: 0, rng: Rng::new(seed) }
    }
}
impl Play for Lucky {
    fn can(&self, who: usize, _: Option<usize>, i: usize) -> Tap {
        if self.turn() == Some(who) && (i == 0 || i == 1 && self.pot > 0) { Tap::Go } else { Tap::No }
    }
    fn act(&mut self, who: usize, _: Option<usize>, i: usize) {
        if i == 0 {
            self.die = self.rng.below(6) + 1;
            self.last = None;
            if self.die > 1 {
                self.pot += self.die as i32;
                return;
            }
            self.pot = 0;
        }
        self.points[who] += self.pot;
        self.last = Some((who, self.pot));
        self.skip();
    }
    fn turn(&self) -> Option<usize> {
        self.end().is_none().then_some(self.turn)
    }
    fn end(&self) -> Option<End> {
        self.points.iter().any(|p| *p >= FIFTY).then_some(End::Points)
    }
    fn name(&self, i: usize) -> String {
        ["Roll", "Keep"][i.min(1)].into()
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.points.clone())
    }
    fn skip(&mut self) {
        self.pot = 0;
        self.turn = next(self.turn, self.points.len());
    }
    fn note(&self, names: &[String]) -> String {
        match self.last { Some((w, 0)) => format!("A one: {} loses it all.", names[w]), Some((w, n)) => format!("{} keeps {n}.", names[w]), None => String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(g: &mut dyn Play, all: &[usize]) {
        for i in all {
            let who = g.turn().unwrap();
            assert_eq!(g.can(who, g.tag(), *i), Tap::Go, "{i}");
            g.act(who, g.tag(), *i);
        }
    }
    fn won(g: &dyn Play) -> Option<usize> {
        match g.end() { Some(End::Win(w, _)) => Some(w), _ => None }
    }
    #[test]
    fn rows() {
        let mut g = Row::new(3, 3);
        play(&mut g, &[0, 3, 1, 4]);
        assert_eq!((g.turn(), g.can(0, None, 0), g.can(1, None, 2)), (Some(0), Tap::No, Tap::No));
        play(&mut g, &[2]);
        assert_eq!((won(&g), g.turn(), g.line.len()), (Some(0), None, 3));
        let mut g = Row::new(13, 5);
        play(&mut g, &[12, 0, 24, 1, 36, 2, 48, 4, 60]);
        assert_eq!(won(&g), Some(0));
        // The end of one line does not touch the next.
        let mut g = Row::new(13, 5);
        play(&mut g, &[10, 100, 11, 102, 12, 104, 13, 106, 14]);
        assert_eq!(won(&g), None);
    }
    #[test]
    fn reversi_turns_pieces() {
        let mut g = Reversi::default();
        assert_eq!((0..64).filter(|i| g.can(0, None, *i) == Tap::Go).count(), 4);
        play(&mut g, &[19]);
        assert_eq!(g.points().unwrap(), [4, 1]);
    }
    #[test]
    fn checkers_must_take_and_take_on() {
        let mut g = Checkers { cells: [0; 64], ..Default::default() };
        (g.cells[42], g.cells[33], g.cells[17], g.cells[62], g.cells[7]) = (1, 3, 3, 1, 3);
        assert_eq!((g.can(0, None, 62), g.can(0, None, 42), g.can(0, Some(42), 24)), (Tap::No, Tap::Pick, Tap::Go));
        g.act(0, Some(42), 24);
        assert_eq!((g.turn(), g.on, g.can(0, None, 10)), (Some(0), Some(24), Tap::Go));
        g.act(0, None, 10);
        assert_eq!((g.turn(), g.cells[17], g.cells[33]), (Some(1), 0, 0));
        // A king at the other end.
        g.act(1, Some(7), 14);
        g.act(0, Some(10), 1);
        assert_eq!(g.cells[1], 2);
    }
    #[test]
    fn hex_connects() {
        let mut g = Hex::default();
        for i in 0..8 {
            play(&mut g, &[36 + i, i]);
        }
        play(&mut g, &[44]);
        assert_eq!((won(&g), g.path.len()), (Some(0), 9));
    }
    #[test]
    fn a_closed_box_goes_on() {
        let mut g = Boxes::new(3);
        play(&mut g, &[0, BW, LYING]);
        assert_eq!(g.turn(), Some(0));
        play(&mut g, &[LYING + 1]);
        assert_eq!((g.turn(), g.points().unwrap()), (Some(0), vec![1, 0, 0]));
    }
    #[test]
    fn mancala_again_and_takes() {
        let mut g = Mancala::default();
        play(&mut g, &[2]);
        assert_eq!((g.turn(), g.pits[6]), (Some(0), 1));
        let mut g = Mancala { pits: [1, 0, 0, 0, 0, 3, 0, 1, 1, 1, 1, 5, 1, 0], ..Default::default() };
        play(&mut g, &[0]);
        assert_eq!((g.pits[6], g.pits[1], g.pits[11], g.turn()), (6, 0, 0, Some(1)));
        assert_eq!(g.pits.iter().sum::<u32>(), 14);
    }
    #[test]
    fn five_dice_count() {
        let mut g = Dice::new(1, 1);
        let mut w = |d: [usize; 5], k: usize| {
            g.dice = d;
            g.worth(k)
        };
        assert_eq!([w([3, 3, 3, 2, 2], 8), w([3, 3, 3, 2, 2], 6), w([3, 3, 3, 2, 2], 7), w([1, 3, 4, 5, 6], 9), w([1, 3, 4, 5, 6], 10), w([2, 3, 4, 5, 6], 10), w([4; 5], 11), w([4; 5], 3)], [25, 13, 0, 30, 0, 40, 50, 20]);
    }
    #[test]
    fn a_late_answer_does_not_count() {
        let mut g = Sums::new(2, 3);
        let (right, old) = (g.right, g.tag());
        g.act(0, old, right);
        assert_eq!((g.points[0], g.can(1, old, 0), g.can(1, g.tag(), 0)), (1, Tap::No, Tap::Go));
    }
    #[test]
    fn ladders_stay_on_the_board() {
        assert!(JUMPS.iter().all(|(a, b)| a != b && *a < 100 && *b > 0 && !JUMPS.iter().any(|j| j.0 == *b)));
    }
    /// Whatever is chosen by chance, every game comes to an end, and nobody but the one whose turn it is can play.
    #[test]
    fn all_come_to_an_end() {
        let make: [fn(u64) -> (usize, Box<dyn Play>); 15] = [
            |_| (2, Box::new(Row::new(3, 3))), |_| (2, Box::new(Row::new(13, 5))), |_| (2, Box::new(Reversi::default())), |_| (2, Box::new(Checkers::default())), |_| (2, Box::new(Hex::default())),
            |_| (4, Box::new(Boxes::new(4))), |_| (2, Box::new(Mancala::default())), |s| (2, Box::new(Ships::new(s))), |s| (3, Box::new(Pairs::new(3, s))), |s| (3, Box::new(Dice::new(3, s))),
            |s| (6, Box::new(Ladders::new(6, s))), |s| (3, Box::new(Sums::new(3, s))), |s| (3, Box::new(Words::new(3, s))), |s| (2, Box::new(Flood::new(s))), |s| (3, Box::new(Lucky::new(3, s))),
        ];
        for (k, make) in make.iter().enumerate() {
            for seed in 0..12 {
                let ((n, mut g), mut rng) = (make(seed), Rng::new(seed + 99));
                let mut steps = 0;
                while g.end().is_none() {
                    let who = g.turn().unwrap_or(rng.below(n));
                    if let Some(t) = g.turn() {
                        assert!((0..200).all(|i| g.can((t + 1) % n, g.tag(), i) == Tap::No));
                    }
                    if seed == 0 && n > 2 && rng.below(9) == 0 {
                        g.skip();
                        continue;
                    }
                    let mut pick = g.tag();
                    let mut all: Vec<usize> = (0..200).filter(|i| g.can(who, pick, *i) != Tap::No).collect();
                    assert!(!all.is_empty(), "game {k} is stuck");
                    let mut i = all[rng.below(all.len())];
                    if g.can(who, pick, i) == Tap::Pick {
                        pick = Some(i);
                        all.retain(|_| false);
                        all.extend((0..200).filter(|i| g.can(who, pick, *i) == Tap::Go));
                        i = all[rng.below(all.len())];
                    }
                    g.act(who, pick, i);
                    steps += 1;
                    assert!(steps < 20000, "game {k} never ends");
                }
                assert!(g.turn().is_none());
            }
        }
    }
}
