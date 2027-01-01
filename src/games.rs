//! The games on the screen. Every step goes through the relay first: `apply` gets the steps of everybody in the
//! same order on every device, and `show` only sends what this player wants to do.

use crate::art::{Art, FLAG, MINE};
use crate::rng::Rng;
use crate::rules::{blocks, chess, four, small::{Dir, Field}, snakes, sudoku};
use crate::arena::world::Level;
use crate::theme;
use eframe::egui::{Align2, Color32, CursorIcon, Event, FontFamily, FontId, Id, Key, Modal, Modifiers, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use hexa_ui::Palette;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub how: &'static str,
    pub least: usize,
    pub most: usize,
}
/// The games without 3D.
pub const FLAT: [Info; 22] = [
    Info { id: "snakes", name: "Snakes", about: "The last one alive wins", how: "Arrow keys or swiping. Do not hit the walls or anybody.", least: 2, most: 6 },
    Info { id: "trails", name: "Light trails", about: "Every trail stays. Box them in", how: "Arrow keys or swiping. Do not hit the walls or any trail.", least: 2, most: 6 },
    Info { id: "blocks", name: "Blocks battle", about: "Full rows land on the others", how: "Arrows move and turn, Enter drops. On a phone: wipe, tap to turn, flick down.", least: 2, most: 6 },
    Info { id: "sums", name: "Quick sums", about: "The first right answer counts", how: "Everybody at once. Choose the right answer first.", least: 1, most: 6 },
    Info { id: "words", name: "Guess the word", about: "Letter by letter, in turns", how: "A right letter gives points and another turn.", least: 1, most: 6 },
    Info { id: "ladders", name: "Snakes and ladders", about: "Roll your way to the top", how: "Roll the die. A six rolls again.", least: 2, most: 6 },
    Info { id: "dice", name: "Five dice", about: "Three rolls, thirteen lines", how: "Roll, choose dice to keep, roll again. Then choose a line for the points.", least: 1, most: 6 },
    Info { id: "lucky", name: "Lucky fifty", about: "Roll on, or keep what you have?", how: "Add up your rolls, but a one loses them. 50 points win.", least: 2, most: 6 },
    Info { id: "pairs", name: "Pairs", about: "Remember where they were", how: "Turn two cards. A pair gives another turn.", least: 1, most: 6 },
    Info { id: "boxes", name: "Dots and boxes", about: "Close boxes, line by line", how: "Draw a line. Who closes a box gets it, and draws again.", least: 2, most: 4 },
    Info { id: "mines", name: "Mine hunt", about: "Everybody on one field, for points", how: "Free field 1 point, marked mine 2, a mistake costs 3.", least: 1, most: 6 },
    Info { id: "sudoku", name: "Sudoku together", about: "One puzzle, who fills in the most?", how: "A right number gives 1 point, a wrong one costs 1.", least: 1, most: 6 },
    Info { id: "chess", name: "Chess", about: "Check and mate", how: "Choose a piece, then where it goes.", least: 2, most: 2 },
    Info { id: "checkers", name: "Checkers", about: "Jump over them all", how: "Choose a piece, then where it goes. Who can take has to.", least: 2, most: 2 },
    Info { id: "ships", name: "Battleships", about: "Find the hidden fleet", how: "Choose where to shoot. A hit shoots again.", least: 2, most: 2 },
    Info { id: "reversi", name: "Reversi", about: "Turn the others to your colour", how: "Enclose pieces to turn them. The most pieces win.", least: 2, most: 2 },
    Info { id: "four", name: "Four in a row", about: "Drop your discs", how: "Choose a column.", least: 2, most: 2 },
    Info { id: "five", name: "Five in a row", about: "On a large board", how: "Five of yours in a line win, also slanting.", least: 2, most: 2 },
    Info { id: "hex", name: "Hex", about: "Connect your two sides", how: "Connect the two sides that have your colour.", least: 2, most: 2 },
    Info { id: "mancala", name: "Mancala", about: "Stones round the board", how: "Choose one of your pits. End in your store to go again.", least: 2, most: 2 },
    Info { id: "flood", name: "Colour flood", about: "Grow by changing colour", how: "Choose a colour to take the fields next to yours.", least: 2, most: 2 },
    Info { id: "noughts", name: "Noughts and crosses", about: "Three in a row", how: "Three of yours in a line win.", least: 2, most: 2 },
];
const RACE: Info = Info { id: crate::drift::ID, name: "Drift race", about: "Drift on 24 tracks", how: "Arrows steer, down brakes. Hold the button in a curve to drift, then let go for a boost.", least: 1, most: theme::MOST };
/// All games: those in 3D first.
pub fn all() -> &'static [Info] {
    static ALL: std::sync::OnceLock<Vec<Info>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = vec![RACE];
        v.extend(crate::arena::all().map(|m| Info { id: m.id, name: m.name, about: m.about, how: m.how, least: 1, most: theme::MOST }));
        v.extend(FLAT);
        v
    })
}
/// Several of them in a row. These are no games of their own.
pub const PARTIES: [Info; 2] = [
    Info { id: "party5", name: "Party with 5 games", about: "", how: "Points for every game", least: 1, most: theme::MOST },
    Info { id: "party10", name: "Party with 10 games", about: "", how: "Points for every game", least: 1, most: theme::MOST },
];
pub fn info(id: &str) -> Option<&'static Info> {
    all().iter().chain(&PARTIES).find(|g| g.id == id)
}

/// What a game needs to show itself.
pub struct Cx<'a> {
    pub p: Palette,
    pub art: &'a Art,
    /// Draws in 3D, if this device can.
    pub view: Option<&'a mut crate::arena::render::Renderer>,
    pub now: f64,
    pub moving: bool,
    /// Used with a remote control: every choice has to be reachable with arrows and one button.
    pub tv: bool,
    /// This player's place, if they are not watching.
    pub seat: Option<usize>,
    pub names: &'a [String],
    pub here: &'a [bool],
    /// This device keeps the clock of the game.
    pub leads: bool,
    /// Steps for everybody, in order, and pictures that nobody needs to keep.
    pub act: Vec<Value>,
    pub say: Vec<Value>,
    /// How this player likes to drive. A game may change it.
    pub hands: crate::hands::Hands,
    /// What is to be heard.
    pub ear: crate::sound::Ear,
}

pub trait Table {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64);
    fn heard(&mut self, _seat: usize, _v: &Value) {}
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx);
    /// What is going on, in one line.
    fn line(&self, names: &[String], seat: Option<usize>) -> String;
    fn over(&self) -> bool;
    /// Where the own car points to and how fast it is, for tests.
    fn turned(&self) -> Option<(f32, f32)> {
        None
    }
    /// For tests: the same on every device.
    fn sum(&self) -> u64 {
        0
    }
    fn points(&self) -> Option<Vec<i32>> {
        None
    }
    /// Whose turn it is, in games that have turns.
    fn turn(&self) -> Option<usize> {
        None
    }
}

/// `n` players, and robots in the 3D games; the same seed makes the same game on every device.
pub fn make(id: &str, n: usize, robots: Option<usize>, level: Level, seed: u64) -> Option<Box<dyn Table>> {
    let g = info(id)?;
    if !(g.least..=g.most).contains(&n) || n + robots.unwrap_or(0) > theme::MOST {
        return None;
    }
    Some(match id {
        "snakes" | "trails" => Box::new(Snakes { game: snakes::Snakes::new(n, seed, id == "trails"), last: None, swipe: Swipe::default() }),
        "blocks" => Box::new(Battle::new(n, seed)),
        "mines" => Box::new(Hunt { field: Field::new(16, 12, 32), owner: vec![None; 16 * 12], points: vec![0; n], rng: Rng::new(seed), mark: false, at: None, ask: false, last: String::new() }),
        "sudoku" => Box::new(Together::new(n, seed)),
        "chess" => Box::new(Chess { all: vec![chess::Board::default()], moves: vec![], gave_up: None, pick: None, promote: None, moved: -9.0, at: None }),
        crate::drift::ID => crate::drift::make(Default::default(), None, n, robots, level, seed),
        "four" => Box::new(Four { game: four::Four::default(), at: -9.0, key: None }),
        _ => return crate::arena::make(id, n, robots, level, seed).or_else(|| crate::party::make(id, n, seed)),
    })
}

// Helpers --------------------------------------------------------------------------------

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(hexa_ui::BOLD.into()))
}
/// A board with square cells in the middle of the free space.
fn fit(ui: &mut Ui, cols: usize, rows: usize, most: f32) -> (Rect, f32) {
    fit_in(ui.available_rect_before_wrap(), cols, rows, most)
}
fn fit_in(area: Rect, cols: usize, rows: usize, most: f32) -> (Rect, f32) {
    let c = (area.width() / cols as f32).min(area.height() / rows as f32).min(most).max(3.0);
    let c = if c > 12.0 { c.floor() } else { c };
    let r = Rect::from_center_size(area.center(), vec2(c * cols as f32, c * rows as f32));
    (Rect::from_min_size(r.min.round(), r.size()), c)
}
fn hit(ui: &Ui, k: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}
/// The main button of a remote control or keyboard.
pub fn enter(ui: &Ui) -> bool {
    let a = hit(ui, Key::Enter);
    hit(ui, Key::Space) || a
}
/// Arrow keys or WASD, all that came since the last picture: a slow TV may get two at once. Not while a button is chosen.
pub fn directions(ui: &Ui) -> Vec<Dir> {
    if ui.memory(|m| m.focused().is_some()) {
        return vec![];
    }
    let all = [(Key::ArrowLeft, Key::A, Dir::Left), (Key::ArrowRight, Key::D, Dir::Right), (Key::ArrowUp, Key::W, Dir::Up), (Key::ArrowDown, Key::S, Dir::Down)];
    ui.input_mut(|i| {
        let mut got = vec![];
        i.events.retain(|e| match e {
            Event::Key { key, pressed: true, modifiers, .. } if !modifiers.any() => match all.iter().find(|k| k.0 == *key || k.1 == *key) {
                Some(k) => {
                    got.push(k.2);
                    false
                }
                None => true,
            },
            _ => true,
        });
        got
    })
}
/// Moves a mark over a board with the arrow keys.
fn walk(ui: &Ui, at: &mut Option<(usize, usize)>, w: usize, h: usize) {
    for d in directions(ui) {
        step(d, at, w, h);
    }
}
fn step(d: Dir, at: &mut Option<(usize, usize)>, w: usize, h: usize) {
    let Some((x, y)) = *at else {
        *at = Some((w / 2, h / 2));
        return;
    };
    *at = Some(match d {
        Dir::Left => (x.saturating_sub(1), y),
        Dir::Right => ((x + 1).min(w - 1), y),
        Dir::Up => (x, y.saturating_sub(1)),
        Dir::Down => (x, (y + 1).min(h - 1)),
    });
}
#[derive(Default)]
struct Swipe(Option<Pos2>);
impl Swipe {
    fn read(&mut self, r: &Response) -> Option<Dir> {
        let at = r.interact_pointer_pos()?;
        if r.drag_started() || self.0.is_none() {
            self.0 = Some(at);
        }
        let d = at - self.0?;
        if d.x.abs().max(d.y.abs()) < 24.0 {
            return None;
        }
        self.0 = Some(at);
        Some(match (d.x.abs() > d.y.abs(), d.x > 0.0, d.y > 0.0) {
            (true, true, _) => Dir::Right,
            (true, false, _) => Dir::Left,
            (_, _, true) => Dir::Down,
            _ => Dir::Up,
        })
    }
}
pub fn wins(names: &[String], seat: Option<usize>, w: usize) -> String {
    if seat == Some(w) { "You win!".into() } else { format!("{} wins!", names[w]) }
}
/// The end of a game for points.
pub fn most(names: &[String], seat: Option<usize>, points: &[i32]) -> String {
    let best = points.iter().max().copied().unwrap_or(0);
    let first: Vec<usize> = (0..points.len()).filter(|i| points[*i] == best).collect();
    match first[..] {
        [_] if points.len() == 1 => format!("Done, with {best} points"),
        [w] => format!("{} {best} points", wins(names, seat, w)),
        _ => format!("A draw with {best} points: {}", first.iter().map(|i| names[*i].as_str()).collect::<Vec<_>>().join(", ")),
    }
}
/// A small window with a few choices, also for a remote control. None in it: closed without a choice.
fn ask<T: Copy>(ui: &Ui, title: &str, columns: usize, all: &[(&str, T)]) -> Option<Option<T>> {
    let m = Modal::new(Id::unique("ask")).show(ui.ctx(), |ui| {
        ui.label(eframe::egui::RichText::new(title).font(bold(16.0)));
        ui.add_space(6.0);
        let mut got = None;
        for (r, row) in all.chunks(columns).enumerate() {
            ui.horizontal(|ui| {
                for (i, (name, v)) in row.iter().enumerate() {
                    let b = ui.add_sized([if columns > 3 { 44.0 } else { 96.0 }, 40.0], eframe::egui::Button::new(*name));
                    if r + i == 0 && crate::ui::unchosen(&b) {
                        b.request_focus();
                    }
                    if b.clicked() {
                        got = Some(*v);
                    }
                }
            });
        }
        got
    });
    match m.inner {
        Some(v) => Some(Some(v)),
        None if m.should_close() => Some(None),
        None => None,
    }
}
pub fn cursor(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_stroke(r, 3.0, Stroke::new(4.0, Color32::BLACK.gamma_multiply(0.6)), StrokeKind::Inside);
    ui.painter().rect_stroke(r.shrink(0.5), 3.0, Stroke::new(2.5, c), StrokeKind::Inside);
}

// Snakes ---------------------------------------------------------------------------------

struct Snakes {
    game: snakes::Snakes,
    /// When this device sent the last step.
    last: Option<f64>,
    swipe: Swipe,
}
impl Table for Snakes {
    fn apply(&mut self, seat: Option<usize>, v: &Value, _: f64) {
        const ALL: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];
        if v == "t" {
            self.game.step();
        } else if let (Some(s), Some(d)) = (seat, v.as_u64().and_then(|d| ALL.get(d as usize))) {
            self.game.turn(s, *d);
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        use snakes::{H, READY, W};
        let area = ui.available_rect_before_wrap();
        let resp = ui.interact(area, ui.scope_id().with("snakes"), Sense::CLICK | Sense::DRAG);
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, "Snakes"));
        // On a phone, the field stands upright: left is up in the game, and the other way round.
        let tall = area.height() > area.width() * 1.05;
        let flip = |d: Dir| match d {
            d if !tall => d,
            Dir::Left => Dir::Up,
            Dir::Up => Dir::Left,
            Dir::Right => Dir::Down,
            Dir::Down => Dir::Right,
        };
        let mut turns = directions(ui);
        turns.extend(self.swipe.read(&resp));
        for d in turns.into_iter().map(flip).filter(|_| cx.seat.is_some_and(|s| self.game.all[s].alive)) {
            cx.act.push(json!(match d { Dir::Left => 0, Dir::Right => 1, Dir::Up => 2, Dir::Down => 3 }));
        }
        if cx.leads && !self.game.over() {
            let wait = self.last.map_or(0.0, |l| l + self.game.pace() - cx.now);
            if wait <= 0.0 {
                // Keeps the beat, but does not hurry after a break.
                self.last = Some((cx.now + wait).max(cx.now - 0.05));
                cx.act.push(json!("t"));
            }
            ui.ctx().request_repaint_after_secs(wait.max(0.004) as f32);
        }
        let (r, c) = if tall { fit(ui, H as usize, W as usize, 44.0) } else { fit(ui, W as usize, H as usize, 44.0) };
        let paint = ui.painter();
        paint.rect_filled(r.expand(4.0), 6.0, cx.p.panel);
        paint.rect_stroke(r.expand(4.0), 6.0, Stroke::new(2.0, cx.p.dim.gamma_multiply(0.5)), StrokeKind::Outside);
        let mid = |p: (i32, i32)| r.min + if tall { vec2(p.1 as f32 + 0.5, p.0 as f32 + 0.5) } else { vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.5) } * c;
        for f in &self.game.food {
            paint.circle_filled(mid(*f), c * 0.36, cx.p.text);
            paint.circle_filled(mid(*f), c * 0.2, cx.p.accent);
        }
        for (i, s) in self.game.all.iter().enumerate() {
            let col = theme::SEATS[i].gamma_multiply(if s.alive { 1.0 } else { 0.22 });
            for (k, two) in s.body.iter().zip(s.body.iter().skip(1)).enumerate() {
                let w = c * if self.game.trails { 0.45 } else { 0.78 - 0.25 * k as f32 / s.body.len() as f32 };
                paint.line_segment([mid(*two.0), mid(*two.1)], Stroke::new(w, col));
                paint.circle_filled(mid(*two.1), w / 2.0, col);
            }
            let h = mid(s.body[0]);
            paint.circle_filled(h, c * 0.48, col);
            let (dx, dy) = match flip(s.dir) { Dir::Left => (-1.0, 0.0), Dir::Right => (1.0, 0.0), Dir::Up => (0.0, -1.0), Dir::Down => (0.0, 1.0) };
            for side in [-1.0, 1.0] {
                paint.circle_filled(h + vec2(dx * 0.16 + dy * 0.2 * side, dy * 0.16 + dx * 0.2 * side) * c, c * 0.09, Color32::BLACK);
            }
            if self.game.steps <= READY {
                paint.text(h - vec2(0.0, c * 0.9), Align2::CENTER_BOTTOM, &cx.names[i], bold((c * 0.8).clamp(11.0, 20.0)), theme::SEATS[i]);
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        let g = &self.game;
        match g.winner() {
            Some(w) => wins(names, seat, w),
            None if g.over() => "All at once: a draw".into(),
            None if g.steps <= snakes::READY => "Get ready…".into(),
            None => match seat {
                Some(s) if !g.all[s].alive => "You are out".into(),
                _ => format!("{} {}", g.all.iter().filter(|s| s.alive).count(), if g.trails { "still drive" } else { "snakes left" }),
            },
        }
    }
    fn over(&self) -> bool {
        self.game.over()
    }
    fn points(&self) -> Option<Vec<i32>> {
        (!self.game.trails).then(|| self.game.all.iter().map(|s| s.eaten).collect())
    }
}

// Blocks ---------------------------------------------------------------------------------

struct Battle {
    /// The own field. Everybody else only gets pictures of it.
    own: blocks::Blocks,
    rng: Rng,
    next: Option<f64>,
    swipe: Swipe,
    /// Rows that are on their way to each player.
    sent: Vec<usize>,
    gaps: u64,
    alive: Vec<bool>,
    rows: Vec<i32>,
    seen: Vec<Vec<u8>>,
    drawn: f64,
    shown: Vec<u8>,
    away: Vec<f64>,
    me: Option<usize>,
    /// Own rows that came up, but the relay has not said so yet.
    taken: usize,
}
impl Battle {
    fn new(n: usize, seed: u64) -> Battle {
        let mut rng = Rng::new(seed);
        let own = blocks::Blocks::new(&mut rng);
        Battle { own, rng, next: None, swipe: Swipe::default(), sent: vec![0; n], gaps: seed, alive: vec![true; n], rows: vec![0; n], seen: vec![vec![0; 200]; n], drawn: 0.0, shown: vec![], away: vec![0.0; n], me: None, taken: 0 }
    }
    /// The field with the falling piece in it.
    fn cells(&self) -> Vec<u8> {
        let mut c = self.own.cells.clone();
        for (x, y) in self.own.piece.cells() {
            if y >= 0 && !self.own.over {
                c[(y * blocks::W + x) as usize] = self.own.piece.kind + 1;
            }
        }
        c
    }
    fn landed(&mut self, before: u32, seat: usize, cx: &mut Cx) {
        let full = self.own.lines - before;
        if full > 0 {
            cx.act.push(json!({ "rows": full }));
        }
        // Rows from others come up when a piece has landed and nothing was cleared.
        let up = self.sent[seat].saturating_sub(self.taken);
        if full == 0 && up > 0 && !self.own.over {
            self.gaps = self.gaps.wrapping_mul(6364136223846793005).wrapping_add(99);
            self.own.rise(up, (self.gaps >> 33) as usize % 10);
            cx.act.push(json!({ "took": up }));
            self.taken += up;
        }
        if self.own.over {
            cx.act.push(json!({ "out": seat }));
        }
    }
    fn control(&mut self, ui: &Ui, resp: &Response, seat: usize, cx: &mut Cx) {
        let next = *self.next.get_or_insert(cx.now + 2.0);
        let mut next = next.max(cx.now - 0.1);
        let before = self.own.lines;
        let mut down = false;
        let g = &mut self.own;
        let mut keys = directions(ui);
        keys.extend(self.swipe.read(resp));
        for d in keys {
            match d {
                _ if down => {}
                Dir::Left => drop(g.slide(-1)),
                Dir::Right => drop(g.slide(1)),
                Dir::Up => drop(g.turn()),
                Dir::Down => {
                    down = g.fall(&mut self.rng);
                    next = cx.now + g.pace();
                }
            }
        }
        if resp.clicked() {
            g.turn();
        }
        let flick = resp.drag_stopped() && ui.input(|i| i.pointer.velocity().y) > 900.0;
        let drop_it = ui.memory(|m| m.focused().is_none()) && enter(ui);
        if (drop_it || flick) && !down {
            g.drop(&mut self.rng);
            down = true;
            next = cx.now + g.pace();
        }
        while cx.now >= next && !g.over && !down {
            down = g.fall(&mut self.rng);
            next += g.pace();
        }
        if down {
            self.landed(before, seat, cx);
        }
        self.next = Some(next);
        ui.ctx().request_repaint_after_secs((next - cx.now).max(0.001) as f32);
    }
}
impl Table for Battle {
    fn apply(&mut self, seat: Option<usize>, v: &Value, _: f64) {
        let Some(s) = seat else { return };
        let n = self.alive.len();
        if let Some(full) = v["rows"].as_u64() {
            self.rows[s] += full.min(4) as i32;
            // One row does nothing to the others, four send four.
            let rows = [0, 0, 1, 2, 4][full.min(4) as usize];
            if let Some(to) = (1..n).map(|k| (s + k) % n).find(|k| self.alive[*k]) {
                self.sent[to] = (self.sent[to] + rows).min(12);
            }
        }
        if let Some(up) = v["took"].as_u64() {
            self.sent[s] = self.sent[s].saturating_sub(up as usize);
            if self.me == seat {
                self.taken = self.taken.saturating_sub(up as usize);
            }
        }
        if let Some(o) = v["out"].as_u64().map(|o| o as usize).filter(|o| *o < n) {
            // The last one stays the winner.
            if self.alive.iter().filter(|a| **a).count() > 1 {
                self.alive[o] = false;
            }
        }
    }
    fn heard(&mut self, seat: usize, v: &Value) {
        let t = v.as_str().unwrap_or("").as_bytes();
        if t.len() == 200 && t.iter().all(|c| (b'0'..=b'8').contains(c)) {
            self.seen[seat] = t.iter().map(|c| c - b'0').collect();
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.me = cx.seat;
        let n = self.alive.len();
        let area = ui.available_rect_before_wrap();
        let resp = ui.interact(area, ui.scope_id().with("blocks"), Sense::CLICK | Sense::DRAG);
        resp.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Blocks, {} rows", self.own.lines)));
        if let Some(s) = cx.seat {
            if self.alive[s] && !self.own.over && !self.over() {
                self.control(ui, &resp, s, cx);
            }
            let cells = self.cells();
            if cells != self.shown && cx.now - self.drawn > 0.12 {
                cx.say.push(json!(cells.iter().map(|c| (b'0' + c) as char).collect::<String>()));
                (self.drawn, self.shown) = (cx.now, cells);
            }
        }
        // Somebody who stays away would keep the others waiting.
        for i in 0..n {
            if cx.here[i] {
                self.away[i] = cx.now;
            } else if cx.leads && self.alive[i] && !self.over() && cx.now - self.away[i] > 20.0 {
                self.away[i] = cx.now;
                cx.act.push(json!({ "out": i }));
            }
        }
        let field = |ui: &Ui, r: Rect, c: f32, cells: &[u8], dim: f32| {
            let paint = ui.painter();
            paint.rect_filled(r.expand(3.0), 5.0, cx.p.panel);
            for (i, k) in cells.iter().enumerate() {
                let q = Rect::from_min_size(r.min + vec2((i % 10) as f32, (i / 10) as f32) * c, vec2(c, c)).shrink(c * 0.05);
                let col = match k {
                    0 => cx.p.bg.gamma_multiply(0.6),
                    &blocks::SENT => theme::SENT.gamma_multiply(dim),
                    k => theme::BLOCKS[*k as usize - 1].gamma_multiply(dim),
                };
                paint.rect_filled(q, c * 0.16, col);
            }
        };
        let others: Vec<usize> = (0..n).filter(|i| Some(*i) != cx.seat).collect();
        let mut rest = area;
        if let Some(s) = cx.seat {
            let wide = area.width() > area.height() * 0.95;
            let mine = if wide { area.with_max_x(area.left() + area.width() * 0.55) } else { area.with_min_y(area.top() + area.height() * 0.24) };
            rest = if wide { area.with_min_x(mine.right() + 8.0) } else { area.with_max_y(mine.top() - 6.0) };
            let (all, c) = fit_in(mine, 15, 20, 40.0);
            let r = Rect::from_min_size(all.min, vec2(10.0, 20.0) * c);
            field(ui, r, c, &self.own.cells, if self.alive[s] { 1.0 } else { 0.4 });
            let paint = ui.painter();
            let square = |x: f32, y: f32, c2: Color32| {
                paint.rect_filled(Rect::from_min_size(r.min + vec2(x, y) * c, vec2(c, c)).shrink(c * 0.05), c * 0.16, c2);
            };
            if !self.own.over && self.alive[s] {
                for (p, a) in [(self.own.shadow(), 0.28), (self.own.piece, 1.0)] {
                    p.cells().into_iter().filter(|c| c.1 >= 0).for_each(|(x, y)| square(x as f32, y as f32, theme::BLOCKS[p.kind as usize].gamma_multiply(a)));
                }
            }
            paint.text(r.min + vec2(10.8, 0.2) * c, Align2::LEFT_TOP, "Next", FontId::proportional((c * 0.6).clamp(11.0, 18.0)), cx.p.dim);
            for (x, y) in (blocks::Piece { kind: self.own.next, turn: 0, x: 0, y: 0 }).cells() {
                square(10.8 + x as f32, 1.4 + y as f32, theme::BLOCKS[self.own.next as usize]);
            }
            // What will come up from below.
            for k in 0..self.sent[s] {
                square(10.3, 19.0 - k as f32, theme::SEATS[4]);
            }
        }
        if others.is_empty() || rest.width() < 20.0 {
            return;
        }
        let cols = (1..=others.len())
            .max_by(|a, b| {
                let size = |k: usize| (rest.width() / k as f32 / 11.0).min(rest.height() / others.len().div_ceil(k) as f32 / 23.0);
                size(*a).total_cmp(&size(*b))
            })
            .unwrap_or(1);
        let lines = others.len().div_ceil(cols);
        let cell = vec2(rest.width() / cols as f32, rest.height() / lines as f32);
        for (k, i) in others.iter().enumerate() {
            let q = Rect::from_min_size(rest.min + vec2((k % cols) as f32 * cell.x, (k / cols) as f32 * cell.y), cell).shrink(4.0);
            let name = (cell.y * 0.09).clamp(11.0, 20.0);
            let (r, c) = fit_in(q.with_min_y(q.top() + name + 4.0), 10, 20, 34.0);
            field(ui, r, c, &self.seen[*i], if self.alive[*i] { 1.0 } else { 0.25 });
            ui.painter().text(r.center_top() - vec2(0.0, 5.0), Align2::CENTER_BOTTOM, &cx.names[*i], bold(name), theme::SEATS[*i]);
            if !self.alive[*i] {
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "Out", bold(name * 1.3), cx.p.text);
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        if self.over() {
            return self.alive.iter().position(|a| *a).map_or(String::new(), |w| wins(names, seat, w));
        }
        match seat {
            Some(s) if !self.alive[s] => "You are out".into(),
            Some(s) if self.sent[s] > 0 => format!("{} rows are coming up!", self.sent[s]),
            _ => "Two or more rows at once land on the next player".into(),
        }
    }
    fn over(&self) -> bool {
        self.alive.iter().filter(|a| **a).count() <= 1
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.rows.clone())
    }
}

// Mines ----------------------------------------------------------------------------------

struct Hunt {
    field: Field,
    owner: Vec<Option<usize>>,
    points: Vec<i32>,
    rng: Rng,
    mark: bool,
    at: Option<(usize, usize)>,
    ask: bool,
    last: String,
}
impl Table for Hunt {
    fn apply(&mut self, seat: Option<usize>, v: &Value, _: f64) {
        let (Some(s), Some(i), Some(mark)) = (seat, v[0].as_u64().map(|i| i as usize), v[1].as_bool()) else { return };
        if i >= self.owner.len() || self.over() || self.field.cells[i].open || self.owner[i].is_some() || (mark && !self.field.started()) {
            return;
        }
        let good = match (self.field.cells[i].mine, mark) {
            (true, true) => {
                self.owner[i] = Some(s);
                2
            }
            (true, false) => {
                self.field.cells[i].open = true;
                -3
            }
            (false, true) => {
                self.field.open(i, &mut self.rng);
                -3
            }
            (false, false) => {
                self.field.open(i, &mut self.rng);
                1
            }
        };
        self.points[s] += good;
        for (o, c) in self.owner.iter_mut().zip(&self.field.cells) {
            if c.open && o.is_none() {
                *o = Some(s);
            }
        }
        self.last = if good < 0 { format!("{s}") } else { String::new() };
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let plays = cx.seat.is_some() && !self.over();
        if plays && !cx.tv {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mark, false, "Open");
                ui.selectable_value(&mut self.mark, true, "Mark mines").on_hover_text("Or the right mouse button, or F");
            });
        }
        // On a phone, the field stands upright.
        let area = ui.available_rect_before_wrap();
        let tall = area.height() > area.width() * 1.05;
        let (w, h) = if tall { (12, 16) } else { (16, 12) };
        let index = |x: usize, y: usize| if tall { x * 16 + y } else { y * 16 + x };
        let (r, c) = fit(ui, w, h, 64.0);
        if self.ask {
            if let Some(a) = ask(ui, "This field", 2, &[("Open it", false), ("A mine!", true)]) {
                self.ask = false;
                if let (Some(m), Some((x, y))) = (a, self.at) {
                    cx.act.push(json!([index(x, y), m]));
                }
            }
        } else if plays {
            walk(ui, &mut self.at, w, h);
            if let Some((x, y)) = self.at.filter(|_| ui.memory(|m| m.focused().is_none())) {
                let free = !self.field.cells[index(x, y)].open && self.owner[index(x, y)].is_none();
                if hit(ui, Key::F) && free {
                    cx.act.push(json!([index(x, y), true]));
                }
                if enter(ui) && free {
                    if cx.tv { self.ask = true } else { cx.act.push(json!([index(x, y), self.mark])) }
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                let i = index(x, y);
                let (f, own) = (self.field.cells[i], self.owner[i]);
                let q = Rect::from_min_size(r.min + vec2(x as f32, y as f32) * c, vec2(c, c));
                let resp = ui.interact(q, ui.scope_id().with(("mine", i)), Sense::CLICK);
                let free = plays && !f.open && own.is_none();
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, free, format!("Field {i}")));
                if free && (resp.clicked() || resp.secondary_clicked()) {
                    cx.act.push(json!([i, self.mark || resp.secondary_clicked()]));
                    self.at = None;
                }
                let paint = ui.painter();
                let s = q.shrink(c * 0.04);
                let tint = own.map(|o| theme::SEATS[o]);
                if f.open {
                    paint.rect_filled(s, c * 0.1, cx.p.panel.lerp_to_gamma(tint.unwrap_or(cx.p.panel), 0.16));
                } else {
                    paint.rect_filled(s, c * 0.14, if free && resp.hovered() { cx.p.hover } else { cx.p.raised });
                }
                if f.open && f.mine {
                    cx.art.sign(paint, MINE, q.shrink(c * 0.16), tint.unwrap_or(cx.p.text));
                } else if f.open {
                    let k = self.field.count(i);
                    if k > 0 {
                        paint.text(q.center(), Align2::CENTER_CENTER, k, bold(c * 0.56), theme::count(k, ui.visuals().dark_mode));
                    }
                } else if let Some(t) = tint {
                    cx.art.sign(paint, FLAG, q.shrink(c * 0.16), t);
                }
                if self.at == Some((x, y)) && plays {
                    cursor(ui, q, cx.seat.map_or(cx.p.accent, |s| theme::SEATS[s]));
                }
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        if self.over() {
            return most(names, seat, &self.points);
        }
        let left = self.field.mines - self.field.cells.iter().zip(&self.owner).filter(|(c, o)| c.mine && o.is_some()).count();
        match self.last.parse::<usize>() {
            Ok(s) => format!("Ouch, {}! {left} mines left", names[s]),
            _ => format!("{left} mines left"),
        }
    }
    fn over(&self) -> bool {
        self.field.started() && self.owner.iter().all(|o| o.is_some())
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.points.clone())
    }
}

// Sudoku ---------------------------------------------------------------------------------

struct Together {
    clue: sudoku::Grid,
    full: sudoku::Grid,
    owner: Vec<Option<usize>>,
    points: Vec<i32>,
    at: Option<(usize, usize)>,
    ask: bool,
    last: Option<(usize, u8)>,
}
impl Together {
    fn new(n: usize, seed: u64) -> Together {
        let clue = sudoku::make(&mut Rng::new(seed), 34);
        Together { clue, full: sudoku::solved(&clue).unwrap_or(clue), owner: vec![None; 81], points: vec![0; n], at: None, ask: false, last: None }
    }
    fn at(&self, i: usize) -> u8 {
        if self.clue[i] > 0 || self.owner[i].is_some() { self.full[i] } else { 0 }
    }
}
impl Table for Together {
    fn apply(&mut self, seat: Option<usize>, v: &Value, _: f64) {
        let (Some(s), Some(i), Some(d)) = (seat, v[0].as_u64().map(|i| i as usize), v[1].as_u64()) else { return };
        if i >= 81 || !(1..=9).contains(&d) || self.at(i) > 0 {
            return;
        }
        self.last = None;
        if self.full[i] as u64 == d {
            self.owner[i] = Some(s);
            self.points[s] += 1;
        } else {
            self.points[s] -= 1;
            self.last = Some((s, d as u8));
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let plays = cx.seat.is_some() && !self.over();
        let area = ui.available_rect_before_wrap();
        let keys = if plays && !cx.tv { 56.0 } else { 0.0 };
        let (r, c) = fit_in(area.with_max_y(area.bottom() - keys), 9, 9, 84.0);
        let mut put = None;
        if self.ask {
            const NAMES: [(&str, u8); 9] = [("1", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("6", 6), ("7", 7), ("8", 8), ("9", 9)];
            if let Some(a) = ask(ui, "Which number?", 3, &NAMES) {
                self.ask = false;
                put = a;
            }
        } else if plays {
            walk(ui, &mut self.at, 9, 9);
            if cx.tv && self.at.is_some_and(|(x, y)| self.at(y * 9 + x) == 0) && enter(ui) {
                self.ask = true;
            }
            const DIGITS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            put = DIGITS.iter().position(|k| hit(ui, *k)).map(|d| d as u8 + 1);
        }
        let chosen = self.at.map(|(x, y)| self.at(y * 9 + x)).filter(|d| *d > 0);
        for i in 0..81 {
            let (x, y) = (i % 9, i / 9);
            let q = Rect::from_min_size(r.min + vec2(x as f32, y as f32) * c, vec2(c, c));
            let d = self.at(i);
            let resp = ui.interact(q, ui.scope_id().with(("cell", i)), Sense::CLICK);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, plays, format!("Row {} column {} {}", y + 1, x + 1, if d > 0 { d.to_string() } else { "empty".into() })));
            if plays && resp.clicked() {
                self.at = Some((x, y));
            }
            let near = self.at.is_some_and(|(a, b)| sudoku::sees(b * 9 + a, i));
            let paint = ui.painter();
            paint.rect_filled(q, 0.0, if d > 0 && Some(d) == chosen { cx.p.hover } else if near { cx.p.raised } else { cx.p.panel });
            if d > 0 {
                let col = self.owner[i].map_or(cx.p.text, |o| theme::SEATS[o]);
                paint.text(q.center(), Align2::CENTER_CENTER, d, if self.owner[i].is_some() { FontId::proportional(c * 0.58) } else { bold(c * 0.58) }, col);
            }
        }
        for k in 0..=9 {
            let s = Stroke::new(if k % 3 == 0 { 2.5 } else { 1.0 }, cx.p.dim.gamma_multiply(if k % 3 == 0 { 0.9 } else { 0.35 }));
            ui.painter().vline(r.left() + k as f32 * c, r.y_range(), s);
            ui.painter().hline(r.x_range(), r.top() + k as f32 * c, s);
        }
        if let Some((x, y)) = self.at.filter(|_| plays) {
            cursor(ui, Rect::from_min_size(r.min + vec2(x as f32, y as f32) * c, vec2(c, c)), cx.seat.map_or(cx.p.accent, |s| theme::SEATS[s]));
        }
        if keys > 0.0 {
            let w = (area.width().min(620.0) - 8.0 * 6.0) / 9.0;
            for d in 1..=9u8 {
                let q = Rect::from_min_size(Pos2::new(area.center().x - (w * 9.0 + 48.0) / 2.0 + (d - 1) as f32 * (w + 6.0), area.bottom() - 46.0), vec2(w, 44.0));
                let left = (0..81).filter(|i| self.at(*i) == d).count() < 9;
                if ui.put(q, eframe::egui::Button::new(eframe::egui::RichText::new(d.to_string()).size(20.0)).sense(if left { Sense::click() } else { Sense::hover() })).clicked() {
                    put = Some(d);
                    ui.memory_mut(|m| m.focused().into_iter().for_each(|f| m.surrender_focus(f)));
                }
            }
        }
        if let (Some(d), Some((x, y))) = (put, self.at)
            && self.at(y * 9 + x) == 0
        {
            cx.act.push(json!([y * 9 + x, d]));
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        if self.over() {
            return most(names, seat, &self.points);
        }
        match self.last {
            Some((s, d)) => format!("{}: {d} is wrong there", names[s]),
            None => format!("{} fields left", (0..81).filter(|i| self.at(*i) == 0).count()),
        }
    }
    fn over(&self) -> bool {
        (0..81).all(|i| self.at(i) > 0)
    }
    fn points(&self) -> Option<Vec<i32>> {
        Some(self.points.clone())
    }
}

// Chess ----------------------------------------------------------------------------------

struct Chess {
    all: Vec<chess::Board>,
    moves: Vec<chess::Move>,
    gave_up: Option<usize>,
    pick: Option<u8>,
    promote: Option<(u8, u8)>,
    moved: f64,
    at: Option<(usize, usize)>,
}
impl Chess {
    fn now(&self) -> chess::Board {
        self.all[self.all.len() - 1]
    }
    fn side(&self) -> usize {
        !self.now().white as usize
    }
}
impl Table for Chess {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64) {
        let Some(s) = seat.filter(|_| !self.over()) else { return };
        if v == "resign" {
            self.gave_up = Some(s);
            return;
        }
        let n = |i: usize| v[i].as_i64().unwrap_or(-1);
        if s != self.side() {
            return;
        }
        if let Some(m) = self.now().moves().into_iter().find(|m| (m.from as i64, m.to as i64, m.promo as i64) == (n(0), n(1), n(2))) {
            self.all.push(self.now().play(m));
            self.moves.push(m);
            (self.pick, self.promote, self.moved) = (None, None, now);
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let b = self.now();
        let mine = cx.seat == Some(self.side()) && !self.over();
        if cx.seat.is_some() && !self.over() && !self.moves.is_empty() && !cx.tv {
            ui.horizontal(|ui| {
                if ui.button("Give up").clicked() {
                    cx.act.push(json!("resign"));
                }
            });
        }
        let (r, c) = fit(ui, 8, 8, 120.0);
        let flip = cx.seat == Some(1);
        let square = |x: usize, y: usize| if flip { (y * 8 + 7 - x) as u8 } else { ((7 - y) * 8 + x) as u8 };
        let place = |s: u8| {
            let (x, y) = ((s % 8) as f32, (s / 8) as f32);
            Rect::from_min_size(r.min + if flip { vec2(7.0 - x, y) } else { vec2(x, 7.0 - y) } * c, vec2(c, c))
        };
        let goals: Vec<u8> = self.pick.filter(|_| mine).map_or(vec![], |f| b.moves().iter().filter(|m| m.from == f).map(|m| m.to).collect());
        let own = |s: u8| mine && b.sq[s as usize] != 0 && (b.sq[s as usize] > 0) == b.white;
        let mut chosen = None;
        if mine && self.promote.is_none() {
            walk(ui, &mut self.at, 8, 8);
            if let Some((x, y)) = self.at
                && ui.memory(|m| m.focused().is_none())
                && enter(ui)
            {
                chosen = Some(square(x, y));
            }
        }
        for s in 0..64u8 {
            let q = place(s);
            let p = b.sq[s as usize];
            let resp = ui.interact(q, ui.scope_id().with(("square", s)), Sense::CLICK);
            resp.widget_info(|| {
                let who = match p { 0 => "", 1.. => " white", _ => " black" };
                WidgetInfo::labeled(Role::Button, mine, format!("{}{}{who}", (b'a' + s % 8) as char, s / 8 + 1))
            });
            if resp.clicked() {
                chosen = Some(s);
                self.at = None;
            }
            let paint = ui.painter();
            paint.rect_filled(q, 0.0, if (s % 8 + s / 8) % 2 == 1 { theme::SQUARE_LIGHT } else { theme::SQUARE_DARK });
            if self.moves.last().is_some_and(|m| m.from == s || m.to == s) {
                paint.rect_filled(q, 0.0, theme::SQUARE_LAST);
            }
            if self.pick == Some(s) {
                paint.rect_filled(q, 0.0, theme::SQUARE_PICK);
            }
            if b.check() && s == b.king(b.white) {
                paint.rect_filled(q, 0.0, theme::SQUARE_CHECK);
            }
        }
        let t = if cx.moving { ((cx.now - self.moved) / 0.18).clamp(0.0, 1.0) as f32 } else { 1.0 };
        let last = self.moves.last().filter(|_| t < 1.0).copied();
        for s in (0..64u8).filter(|s| b.sq[*s as usize] != 0 && last.is_none_or(|m| m.to != *s)) {
            cx.art.piece(ui.painter(), b.sq[s as usize], place(s));
        }
        for s in &goals {
            if b.sq[*s as usize] == 0 {
                ui.painter().circle_filled(place(*s).center(), c * 0.15, theme::HINT);
            } else {
                ui.painter().circle_stroke(place(*s).center(), c * 0.44, Stroke::new(c * 0.07, theme::HINT));
            }
        }
        if let Some(m) = last {
            let at = place(m.from).center().lerp(place(m.to).center(), 1.0 - (1.0 - t) * (1.0 - t));
            cx.art.piece(ui.painter(), b.sq[m.to as usize], Rect::from_center_size(at, vec2(c, c)));
            ui.ctx().request_repaint();
        }
        if let Some((x, y)) = self.at.filter(|_| mine) {
            cursor(ui, place(square(x, y)), cx.p.accent);
        }
        if let Some(s) = chosen {
            match self.pick {
                Some(f) if goals.contains(&s) => {
                    let all: Vec<_> = b.moves().into_iter().filter(|m| m.from == f && m.to == s).collect();
                    if all.len() > 1 { self.promote = Some((f, s)) } else { cx.act.push(json!([f, s, all[0].promo])) }
                }
                Some(f) if f == s => self.pick = None,
                _ => self.pick = own(s).then_some(s),
            }
        }
        if let Some((f, t)) = self.promote
            && let Some(a) = ask(ui, "The pawn becomes a", 2, &[("Queen", chess::Q), ("Rook", chess::R), ("Bishop", chess::B), ("Knight", chess::N)])
        {
            (self.promote, self.pick) = (None, None);
            if let Some(k) = a {
                cx.act.push(json!([f, t, k]));
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        if let Some(s) = self.gave_up {
            return format!("{} gave up. {}", names[s], wins(names, seat, 1 - s));
        }
        match chess::end(&self.all) {
            Some(chess::End::Mate { white }) => format!("Checkmate. {}", wins(names, seat, !white as usize)),
            Some(chess::End::Stalemate) => "Draw: no move is left".into(),
            Some(chess::End::Repeated) => "Draw: the same position three times".into(),
            Some(chess::End::FiftyMoves) => "Draw: fifty moves without progress".into(),
            Some(chess::End::TooFew) => "Draw: too few pieces to win".into(),
            None => format!("{}{}", if self.now().check() { "Check. " } else { "" }, turn_of(names, seat, self.side())),
        }
    }
    fn over(&self) -> bool {
        self.gave_up.is_some() || chess::end(&self.all).is_some()
    }
    fn turn(&self) -> Option<usize> {
        (!self.over()).then(|| self.side())
    }
}
pub fn turn_of(names: &[String], seat: Option<usize>, turn: usize) -> String {
    if seat == Some(turn) { "Your turn".into() } else { format!("{}'s turn", names[turn]) }
}

// Four in a row --------------------------------------------------------------------------

struct Four {
    game: four::Four,
    at: f64,
    key: Option<usize>,
}
impl Table for Four {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64) {
        if seat == Some(self.game.turn())
            && let Some(c) = v.as_u64().filter(|c| *c < four::W as u64)
            && self.game.play(c as usize)
        {
            self.at = now;
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        use four::{H, W};
        let g = &self.game;
        let mine = cx.seat == Some(g.turn()) && !g.over();
        let (all, c) = fit(ui, W, H + 1, 110.0);
        let r = all.with_min_y(all.top() + c);
        let mut play = None;
        if mine {
            for d in directions(ui) {
                match d {
                    Dir::Left => self.key = Some(self.key.map_or(3, |k| (k + W - 1) % W)),
                    Dir::Right => self.key = Some(self.key.map_or(3, |k| (k + 1) % W)),
                    Dir::Down => play = self.key,
                    Dir::Up => {}
                }
            }
            if cx.tv {
                self.key.get_or_insert(3);
            }
            if ui.memory(|m| m.focused().is_none()) && enter(ui) {
                play = self.key;
            }
        }
        let mut show = self.key;
        for col in 0..W {
            let q = Rect::from_min_size(all.min + vec2(col as f32 * c, 0.0), vec2(c, all.height()));
            let resp = ui.interact(q, ui.scope_id().with(("four", col)), Sense::CLICK);
            let free = mine && g.height(col) < H;
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, free, format!("Column {}", col + 1)));
            if free && resp.hovered() && ui.input(|i| i.pointer.is_moving()) {
                self.key = Some(col);
            }
            if free && resp.hovered() {
                show = Some(col);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if free && resp.clicked() {
                play = Some(col);
            }
        }
        if let Some(p) = play.filter(|p| g.height(*p) < H) {
            cx.act.push(json!(p));
        }
        let paint = ui.painter();
        let mid = |col: usize, row: f32| Pos2::new(r.left() + (col as f32 + 0.5) * c, r.bottom() - (row + 0.5) * c);
        if let Some(col) = show.filter(|_| mine && play.is_none()) {
            paint.circle_filled(mid(col, H as f32), c * 0.39, theme::SEATS[g.turn()].gamma_multiply(0.75));
        }
        paint.rect_filled(r.expand(c * 0.06), c * 0.14, cx.p.raised);
        let last = g.moves.last().map(|m| *m as usize);
        let row = g.row();
        for col in 0..W {
            for h in 0..H {
                paint.circle_filled(mid(col, h as f32), c * 0.41, cx.p.bg);
                let Some(s) = g.at(col, h) else { continue };
                let mut y = h as f32;
                if cx.moving && last == Some(col) && h + 1 == g.height(col) {
                    let t = (cx.now - self.at) as f32;
                    y = (H as f32 - 28.0 * t * t).max(y);
                    if y > h as f32 {
                        ui.ctx().request_repaint();
                    }
                }
                let col2 = theme::SEATS[s];
                paint.circle(mid(col, y), c * 0.39, col2, Stroke::new(c * 0.05, col2.lerp_to_gamma(Color32::BLACK, 0.25)));
                if row.contains(&(col, h)) {
                    paint.circle_stroke(mid(col, y), c * 0.2, Stroke::new(c * 0.07, cx.p.bg));
                }
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        match self.game.winner() {
            Some(w) => format!("Four in a row. {}", wins(names, seat, w)),
            None if self.game.over() => "The board is full: a draw".into(),
            None => turn_of(names, seat, self.game.turn()),
        }
    }
    fn over(&self) -> bool {
        self.game.over()
    }
    fn turn(&self) -> Option<usize> {
        (!self.game.over()).then(|| self.game.turn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hunt_gives_and_takes_points() {
        let mut t = Hunt { field: Field::new(16, 12, 32), owner: vec![None; 192], points: vec![0; 2], rng: Rng::new(5), mark: false, at: None, ask: false, last: String::new() };
        t.apply(Some(0), &json!([40, true]), 0.0);
        assert_eq!(t.points, [0, 0]);
        t.apply(Some(0), &json!([40, false]), 0.0);
        assert_eq!(t.points, [1, 0]);
        let mines: Vec<usize> = (0..192).filter(|i| t.field.cells[*i].mine).collect();
        t.apply(Some(1), &json!([mines[0], true]), 0.0);
        t.apply(Some(0), &json!([mines[0], true]), 0.0);
        t.apply(Some(0), &json!([mines[1], false]), 0.0);
        assert_eq!(t.points, [-2, 2]);
        t.apply(Some(0), &json!([9999, false]), 0.0);
        for i in 0..192 {
            t.apply(Some(1), &json!([i, mines.contains(&i)]), 0.0);
        }
        assert!(t.over());
    }
    #[test]
    fn a_sudoku_gets_full() {
        let mut t = Together::new(1, 9);
        for i in 0..81 {
            let d = t.full[i];
            t.apply(Some(0), &json!([i, d]), 0.0);
        }
        assert!(t.over() && t.points[0] > 40);
    }
    #[test]
    fn rows_go_to_the_next_one_alive() {
        let mut t = Battle::new(3, 1);
        t.apply(Some(0), &json!({"out": 1}), 0.0);
        t.apply(Some(0), &json!({"rows": 4}), 0.0);
        assert_eq!(t.sent, [0, 0, 4]);
        t.apply(Some(2), &json!({"out": 2}), 0.0);
        t.apply(Some(0), &json!({"out": 0}), 0.0);
        assert!(t.over() && t.alive[0]);
    }
    #[test]
    fn nonsense_does_no_harm() {
        for g in all() {
            let mut t = make(g.id, g.least, None, Level::Normal, 4).unwrap();
            assert!(make(g.id, g.most + 1, None, Level::Normal, 4).is_none());
            for v in [json!(null), json!(99), json!(-1), json!("x"), json!([]), json!([-1, 5, 7]), json!([500, true]), json!({"rows": 900}), json!({"out": 77})] {
                t.apply(Some(0), &v, 0.0);
                t.apply(None, &v, 0.0);
                t.heard(0, &v);
            }
        }
    }
}
