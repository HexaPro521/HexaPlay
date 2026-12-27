//! The games of `rules/party.rs` on the screen. One board for all of them: it knows touch, the mouse and the remote
//! control. A game only says how large it is, where its things lie, and draws them. One unit is about one field.

use crate::games::{Cx, Table, bold, cursor, directions, enter, most, turn_of, wins};
use crate::rules::party::*;
use crate::theme::{self, SEATS};
use eframe::egui::{Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2};
use hexa_ui::Palette;
use serde_json::{Value, json};

/// How the board is looked at.
#[derive(Clone, Copy)]
struct View {
    seat: Option<usize>,
    tall: bool,
}
impl View {
    /// The side at the bottom.
    fn side(&self) -> usize {
        self.seat.unwrap_or(0).min(1)
    }
}
struct Draw<'a> {
    paint: &'a Painter,
    o: Pos2,
    c: f32,
    p: Palette,
    /// Seconds since the last step; long, if nothing should move.
    since: f32,
    view: View,
    names: &'a [String],
    pick: Option<usize>,
    can: &'a [bool],
    cells: &'a [Rect],
}
impl Draw<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.c
    }
    fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.at(r.min.x, r.min.y), self.at(r.max.x, r.max.y))
    }
    fn fill(&self, r: Rect, round: f32, c: Color32) {
        self.paint.rect_filled(self.rect(r), round * self.c, c);
    }
    fn disc(&self, at: Pos2, r: f32, c: Color32) {
        self.paint.circle(self.at(at.x, at.y), r * self.c, c, Stroke::new(r * self.c * 0.12, c.lerp_to_gamma(Color32::BLACK, 0.25)));
    }
    fn line(&self, a: Pos2, b: Pos2, w: f32, c: Color32) {
        self.paint.line_segment([self.at(a.x, a.y), self.at(b.x, b.y)], Stroke::new(w * self.c, c));
    }
    fn text(&self, at: Pos2, a: Align2, t: impl ToString, size: f32, c: Color32) {
        self.paint.text(self.at(at.x, at.y), a, t, bold((size * self.c).clamp(9.0, 60.0)), c);
    }
    fn die(&self, r: Rect, n: usize, on: bool) {
        self.fill(r, r.width() * 0.18, if on { self.p.accent } else { Color32::from_gray(0xF0) });
        let s = r.width() * 0.27;
        for (x, y) in pips(n) {
            let m = r.center() + vec2(x, y) * s;
            self.paint.circle_filled(self.at(m.x, m.y), r.width() * 0.085 * self.c, Color32::from_gray(0x20));
        }
    }
    fn button(&self, i: usize, t: &str) {
        let r = self.cells[i];
        self.fill(r, 0.14, if self.can[i] { self.p.hover } else { self.p.raised });
        self.text(r.center(), Align2::CENTER_CENTER, t, r.height() * 0.42, if self.can[i] { self.p.text } else { self.p.dim.gamma_multiply(0.6) });
    }
}
pub fn pips(n: usize) -> Vec<(f32, f32)> {
    let mut v = if n % 2 == 1 { vec![(0.0, 0.0)] } else { vec![] };
    if n > 1 {
        v.extend([(-1.0, -1.0), (1.0, 1.0)]);
    }
    if n > 3 {
        v.extend([(1.0, -1.0), (-1.0, 1.0)]);
    }
    if n == 6 {
        v.extend([(-1.0, 0.0), (1.0, 0.0)]);
    }
    v
}
fn cell(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn grid(w: usize, h: usize) -> Vec<Rect> {
    (0..w * h).map(|i| cell((i % w) as f32, (i / w) as f32, 1.0, 1.0)).collect()
}

trait Look: Play {
    fn size(&self, v: View) -> Vec2;
    fn cells(&self, v: View) -> Vec<Rect>;
    fn draw(&self, d: &Draw);
    /// The largest unit on a large screen.
    fn unit(&self) -> f32 {
        90.0
    }
}

pub struct Board {
    game: Box<dyn Look>,
    moved: f64,
    pick: Option<usize>,
    at: Option<usize>,
    /// Since when the one whose turn it is has been away.
    away: Option<(usize, f64)>,
}
pub fn make(id: &str, n: usize, seed: u64) -> Option<Box<dyn Table>> {
    let game: Box<dyn Look> = match id {
        "noughts" => Box::new(Row::new(3, 3)),
        "five" => Box::new(Row::new(13, 5)),
        "reversi" => Box::new(Reversi::default()),
        "checkers" => Box::new(Checkers::default()),
        "hex" => Box::new(Hex::default()),
        "boxes" => Box::new(Boxes::new(n)),
        "mancala" => Box::new(Mancala::default()),
        "ships" => Box::new(Ships::new(seed)),
        "pairs" => Box::new(Pairs::new(n, seed)),
        "dice" => Box::new(Dice::new(n, seed)),
        "ladders" => Box::new(Ladders::new(n, seed)),
        "sums" => Box::new(Sums::new(n, seed)),
        "words" => Box::new(Words::new(n, seed)),
        "flood" => Box::new(Flood::new(seed)),
        "lucky" => Box::new(Lucky::new(n, seed)),
        _ => return None,
    };
    Some(Box::new(Board { game, moved: -9.0, pick: None, at: None, away: None }))
}
/// A step is one number: the thing, and what was picked before or the question it answers.
const STEP: usize = 1000;
impl Table for Board {
    fn apply(&mut self, seat: Option<usize>, v: &Value, now: f64) {
        if let Some(s) = v["skip"].as_u64() {
            if self.game.turn() == Some(s as usize) {
                self.game.skip();
            }
            return;
        }
        let (Some(who), Some(v)) = (seat, v.as_u64()) else { return };
        let (i, pick) = (v as usize % STEP, (v as usize / STEP).checked_sub(1));
        if self.game.can(who, pick, i) == Tap::Go {
            self.game.act(who, pick, i);
            (self.moved, self.pick) = (now, None);
        }
    }
    fn show(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let g = &self.game;
        // Without this, one who leaves would hold up everybody.
        self.away = match g.turn().filter(|t| cx.names.len() > 2 && !cx.here[*t]) {
            Some(t) => self.away.filter(|a| a.0 == t).or(Some((t, cx.now))),
            None => None,
        };
        if let Some((t, at)) = self.away
            && cx.leads
        {
            if cx.now - at > 6.0 {
                cx.act.push(json!({"skip": t}));
                self.away = Some((t, cx.now));
            }
            ui.ctx().request_repaint_after_secs(1.0);
        }
        let area = ui.available_rect_before_wrap();
        let view = View { seat: cx.seat, tall: area.height() > area.width() * 1.05 };
        let size = g.size(view);
        let c = (area.width() / size.x).min(area.height() / size.y).min(g.unit()).max(3.0);
        let o = (area.center() - size * c / 2.0).round();
        let cells = g.cells(view);
        let rects: Vec<Rect> = cells.iter().map(|r| Rect::from_min_max(o + r.min.to_vec2() * c, o + r.max.to_vec2() * c)).collect();
        let pick = self.pick.or(g.tag());
        let taps: Vec<Tap> = (0..cells.len()).map(|i| cx.seat.map_or(Tap::No, |s| g.can(s, pick, i))).collect();
        let can: Vec<bool> = taps.iter().map(|t| *t != Tap::No).collect();
        let mut tap = None;
        if can.contains(&true) {
            let near = |to: Pos2| (0..cells.len()).filter(|i| can[*i]).min_by(|a, b| rects[*a].center().distance_sq(to).total_cmp(&rects[*b].center().distance_sq(to)));
            let keys = directions(ui);
            let new = self.at.is_none();
            if cx.tv || !keys.is_empty() {
                if self.at.is_none_or(|a| a >= can.len() || !can[a]) {
                    self.at = near(self.at.and_then(|a| rects.get(a)).map_or(area.center(), |r| r.center()));
                }
                for k in keys.into_iter().skip((new && !cx.tv) as usize) {
                    let Some(a) = self.at else { break };
                    self.at = crate::ui::toward(rects[a], k, (0..rects.len()).filter(|i| *i != a && can[*i]).map(|i| (i, rects[i]))).or(self.at);
                }
            }
            if ui.memory(|m| m.focused().is_none()) && self.at.is_some_and(|a| can.get(a) == Some(&true)) && enter(ui) {
                tap = self.at;
            }
        }
        let mut over = None;
        for (i, r) in rects.iter().enumerate() {
            let resp = ui.interact(*r, ui.scope_id().with(("thing", i)), Sense::CLICK);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, can[i], g.name(i)));
            if can[i] {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    over = Some(i);
                }
                if resp.clicked() {
                    (tap, self.at) = (Some(i), None);
                }
            }
        }
        let since = if cx.moving { (cx.now - self.moved) as f32 } else { 9.0 };
        if since < 0.5 {
            ui.ctx().request_repaint();
        }
        let d = Draw { paint: ui.painter(), o, c, p: cx.p, since, view, names: cx.names, pick, can: &can, cells: &cells };
        g.draw(&d);
        if let Some(i) = over {
            ui.painter().rect_stroke(rects[i], 4.0, Stroke::new(1.5, cx.p.text.gamma_multiply(0.6)), StrokeKind::Inside);
        }
        if let Some(a) = self.at.filter(|a| can.get(*a) == Some(&true)) {
            cursor(ui, rects[a], cx.p.accent);
        }
        if let Some(i) = tap {
            match taps[i] {
                Tap::Pick => self.pick = if self.pick == Some(i) { None } else { Some(i) },
                Tap::Go => cx.act.push(json!(i + pick.map_or(0, |p| p + 1) * STEP)),
                Tap::No => {}
            }
        }
    }
    fn line(&self, names: &[String], seat: Option<usize>) -> String {
        let note = self.game.note(names);
        let end = match (self.game.end(), self.game.points()) {
            (Some(End::Win(w, why)), _) => format!("{why} {}", wins(names, seat, w)),
            (Some(End::Draw(t)), _) => t.into(),
            (Some(End::Points), Some(p)) => return format!("{} {note}", most(names, seat, &p)).trim().into(),
            _ => match self.game.turn() {
                Some(t) => format!("{note} {}", turn_of(names, seat, t)),
                None => note,
            },
        };
        end.trim().into()
    }
    fn over(&self) -> bool {
        self.game.end().is_some()
    }
    fn points(&self) -> Option<Vec<i32>> {
        self.game.points()
    }
    fn turn(&self) -> Option<usize> {
        self.game.turn()
    }
}

// How each one looks ---------------------------------------------------------------------

impl Look for Row {
    fn size(&self, _: View) -> Vec2 {
        Vec2::splat(self.n as f32)
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        grid(self.n, self.n)
    }
    fn unit(&self) -> f32 {
        if self.n == 3 { 170.0 } else { 90.0 }
    }
    fn draw(&self, d: &Draw) {
        for (i, r) in d.cells.iter().enumerate() {
            let win = self.line.contains(&i);
            d.fill(r.shrink(0.03), 0.08, if win { d.p.active } else if self.last == Some(i) { d.p.hover } else { d.p.raised });
            let Some(s) = self.cells[i] else { continue };
            let m = r.center();
            let k = if self.last == Some(i) { (d.since * 7.0).min(1.0) } else { 1.0 };
            if self.n > 3 {
                d.disc(m, 0.38 * k, SEATS[s]);
            } else if s == 0 {
                let q = 0.26 * k;
                d.line(m - vec2(q, q), m + vec2(q, q), 0.12, SEATS[0]);
                d.line(m + vec2(-q, q), m + vec2(q, -q), 0.12, SEATS[0]);
            } else {
                d.paint.circle_stroke(d.at(m.x, m.y), 0.28 * k * d.c, Stroke::new(0.12 * d.c, SEATS[1]));
            }
        }
    }
}
impl Look for Reversi {
    fn size(&self, _: View) -> Vec2 {
        Vec2::splat(8.0)
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        grid(8, 8)
    }
    fn draw(&self, d: &Draw) {
        for (i, r) in d.cells.iter().enumerate() {
            d.fill(r.shrink(0.025), 0.06, if self.last == Some(i) { d.p.hover } else { d.p.raised });
            if let Some(s) = self.cells[i] {
                // The colour changes while the piece turns.
                let t = if self.turned.contains(&i) { (d.since * 4.0).min(1.0) } else { 1.0 };
                let m = d.at(r.center().x, r.center().y);
                let w = (1.0 - 2.0 * t).abs().max(0.08);
                let col = SEATS[if t < 0.5 { 1 - s } else { s }];
                d.paint.add(Shape::ellipse_filled(m, vec2(0.4 * w, 0.4) * d.c, col));
            } else if d.can[i] {
                d.paint.circle_filled(d.at(r.center().x, r.center().y), 0.1 * d.c, d.p.dim);
            }
        }
    }
}
impl Look for Checkers {
    fn size(&self, _: View) -> Vec2 {
        Vec2::splat(8.0)
    }
    /// Everybody sees their own pieces at the bottom.
    fn cells(&self, v: View) -> Vec<Rect> {
        let mut g = grid(8, 8);
        if v.side() == 1 {
            g.reverse();
        }
        g
    }
    fn draw(&self, d: &Draw) {
        let from = self.on.or(d.pick);
        for (i, r) in d.cells.iter().enumerate() {
            d.fill(*r, 0.0, if (i / 8 + i % 8) % 2 == 1 { theme::SQUARE_DARK } else { theme::SQUARE_LIGHT });
            if self.last.contains(&i) {
                d.fill(*r, 0.0, theme::SQUARE_LAST);
            }
            if from == Some(i) {
                d.fill(*r, 0.0, theme::SQUARE_PICK);
            }
            let m = r.center();
            if let Some(s) = self.side(i) {
                let col = SEATS[s];
                d.disc(m, 0.39, col);
                d.paint.circle_stroke(d.at(m.x, m.y), 0.26 * d.c, Stroke::new(0.05 * d.c, col.lerp_to_gamma(Color32::BLACK, 0.3)));
                if self.cells[i] % 2 == 0 {
                    d.paint.add(Shape::convex_polygon(star(d.at(m.x, m.y), 0.2 * d.c, 0.2 * d.c, 4), Color32::WHITE, Stroke::NONE));
                }
                if d.can[i] && from.is_none() {
                    d.paint.circle_stroke(d.at(m.x, m.y), 0.43 * d.c, Stroke::new(0.05 * d.c, Color32::WHITE));
                }
            } else if d.can[i] {
                d.paint.circle_filled(d.at(m.x, m.y), 0.15 * d.c, theme::HINT);
            }
        }
    }
}
fn star(m: Pos2, far: f32, near: f32, n: usize) -> Vec<Pos2> {
    let k = if far == near { n } else { 2 * n };
    (0..k).map(|i| m + Vec2::angled(i as f32 * std::f32::consts::TAU / k as f32 - std::f32::consts::FRAC_PI_2) * if i % 2 == 0 { far } else { near }).collect()
}
const FLAT: f32 = 0.866;
impl Look for Hex {
    fn size(&self, _: View) -> Vec2 {
        vec2(HEX as f32 * 1.5 - 0.1, HEX as f32 * FLAT + 0.7)
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        (0..HEX * HEX).map(|i| cell((i % HEX) as f32 + (i / HEX) as f32 * 0.5 + 0.2, (i / HEX) as f32 * FLAT + 0.35, 1.0, FLAT)).collect()
    }
    fn draw(&self, d: &Draw) {
        let n = HEX - 1;
        let m = |x: usize, y: usize| d.cells[y * HEX + x].center();
        // Each side of the board has the colour of the one who wants to reach it.
        let edge = |a: Pos2, b: Pos2, s: usize| d.line(a, b, 0.2, SEATS[s]);
        let (l, u) = (vec2(0.62, 0.0), vec2(0.0, 0.68));
        edge(m(0, 0) - l, m(0, n) - l, 0);
        edge(m(n, 0) + l, m(n, n) + l, 0);
        edge(m(0, 0) - u, m(n, 0) - u, 1);
        edge(m(0, n) + u, m(n, n) + u, 1);
        for (i, r) in d.cells.iter().enumerate() {
            let s = self.cells[i / HEX][i % HEX];
            let col = s.map_or(if self.last == Some(i) { d.p.hover } else { d.p.raised }, |s| SEATS[s]);
            let c = d.at(r.center().x, r.center().y);
            d.paint.add(Shape::convex_polygon(star(c, 0.545 * d.c, 0.545 * d.c, 6), col, Stroke::new(0.05 * d.c, d.p.bg)));
            if self.path.contains(&i) || self.last == Some(i) {
                d.paint.circle_filled(c, 0.15 * d.c, d.p.bg);
            }
        }
    }
}
impl Look for Boxes {
    fn size(&self, _: View) -> Vec2 {
        vec2(BW as f32 + 0.5, BH as f32 + 0.5)
    }
    fn unit(&self) -> f32 {
        120.0
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        (0..self.lines.len()).map(|i| if i < LYING { cell((i % BW) as f32 + 0.45, (i / BW) as f32, 0.6, 0.5) } else { cell(((i - LYING) % (BW + 1)) as f32, ((i - LYING) / (BW + 1)) as f32 + 0.45, 0.5, 0.6) }).collect()
    }
    fn draw(&self, d: &Draw) {
        for (b, who) in self.boxes.iter().enumerate() {
            let r = cell((b % BW) as f32 + 0.25, (b / BW) as f32 + 0.25, 1.0, 1.0);
            if let Some(s) = who {
                d.fill(r, 0.0, SEATS[*s].gamma_multiply(0.45));
                let first: String = d.names[*s].chars().take(1).collect();
                d.text(r.center(), Align2::CENTER_CENTER, first, 0.4, d.p.text);
            }
        }
        for (i, r) in d.cells.iter().enumerate() {
            let (m, half) = (r.center(), if i < LYING { vec2(0.5, 0.0) } else { vec2(0.0, 0.5) });
            match self.lines[i] {
                Some(s) => d.line(m - half, m + half, if self.last == Some(i) { 0.15 } else { 0.1 }, SEATS[s]),
                None => d.line(m - half, m + half, 0.05, d.p.raised),
            }
        }
        for i in 0..(BW + 1) * (BH + 1) {
            d.paint.circle_filled(d.at((i % (BW + 1)) as f32 + 0.25, (i / (BW + 1)) as f32 + 0.25), 0.08 * d.c, d.p.text);
        }
    }
}
impl Look for Mancala {
    fn size(&self, _: View) -> Vec2 {
        vec2(8.4, 3.2)
    }
    fn unit(&self) -> f32 {
        130.0
    }
    /// The own pits lie at the bottom, and the stones go round to the right.
    fn cells(&self, v: View) -> Vec<Rect> {
        (0..14)
            .map(|i| match (i / 7 == v.side(), i % 7) {
                (true, 6) => cell(7.25, 0.4, 0.95, 2.4),
                (false, 6) => cell(0.2, 0.4, 0.95, 2.4),
                (true, k) => cell(1.2 + k as f32, 1.7, 1.0, 1.2),
                (false, k) => cell(6.2 - k as f32, 0.3, 1.0, 1.2),
            })
            .collect()
    }
    fn draw(&self, d: &Draw) {
        d.fill(cell(0.0, 0.1, 8.4, 3.0), 0.4, d.p.raised);
        for (i, r) in d.cells.iter().enumerate() {
            d.fill(r.shrink(0.06), 0.4, if self.last == Some(i) { d.p.hover } else { d.p.bg });
            let col = SEATS[i / 7];
            let big = i % 7 == 6;
            let m = r.center() - vec2(0.0, if big { 0.3 } else { 0.18 });
            for k in 0..self.pits[i].min(if big { 24 } else { 12 }) {
                let a = Vec2::angled(k as f32 * 2.4) * (k as f32).sqrt() * 0.105;
                d.paint.circle_filled(d.at(m.x + a.x, m.y + a.y), 0.085 * d.c, col);
            }
            d.text(pos2(r.center().x, r.max.y - 0.12), Align2::CENTER_BOTTOM, self.pits[i], if big { 0.4 } else { 0.26 }, if d.can[i] { d.p.text } else { d.p.dim });
        }
    }
}
impl Look for Ships {
    fn size(&self, v: View) -> Vec2 {
        if v.tall { vec2(10.0, 18.2) } else { vec2(17.0, 11.0) }
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        grid(10, 10).into_iter().map(|r| r.translate(vec2(0.0, 1.0))).collect()
    }
    fn draw(&self, d: &Draw) {
        let me = d.view.side();
        let (o, k) = if d.view.tall { (pos2(2.0, 12.1), 0.6) } else { (pos2(11.0, 5.0), 0.6) };
        let small = |i: usize| cell(o.x + (i % 10) as f32 * k, o.y + (i / 10) as f32 * k, k, k);
        let title = |s: usize| if d.view.seat == Some(s) { "Your ships".to_string() } else { format!("{}'s water", d.names[s]) };
        d.text(pos2(0.0, 0.85), Align2::LEFT_BOTTOM, title(1 - me), 0.55, d.p.text);
        d.text(pos2(o.x, o.y - 0.15), Align2::LEFT_BOTTOM, title(me), 0.5, d.p.dim);
        for of in [1 - me, me] {
            for i in 0..100 {
                let r = if of == me { small(i) } else { d.cells[i] };
                let ship = self.ship(of, i);
                let shot = self.shots[of][i];
                let sunk = ship.is_some_and(|s| self.sunk(of, s));
                // Ships of the other one stay hidden until they are hit, for those who watch too.
                let seen = ship.is_some() && (shot || d.view.seat == Some(of) || self.end().is_some());
                let u = r.width();
                d.fill(r.shrink(0.03 * u), 0.08 * u, if seen { SEATS[of].gamma_multiply(if sunk { 0.45 } else { 0.9 }) } else { d.p.raised });
                let (m, q) = (r.center(), 0.22 * u);
                if shot && ship.is_some() {
                    let c = if sunk { d.p.text } else { Color32::BLACK };
                    d.line(m - vec2(q, q), m + vec2(q, q), 0.1 * u, c);
                    d.line(m + vec2(-q, q), m + vec2(q, -q), 0.1 * u, c);
                } else if shot {
                    d.paint.circle_filled(d.at(m.x, m.y), 0.13 * u * d.c, d.p.dim);
                }
                if self.last == Some((of, i)) {
                    d.paint.rect_stroke(d.rect(r), 0.08 * u * d.c, Stroke::new((0.07 * u * d.c).max(1.5), d.p.accent), StrokeKind::Inside);
                }
            }
        }
    }
}
impl Look for Pairs {
    fn size(&self, v: View) -> Vec2 {
        if v.tall { vec2(5.0, 6.0) } else { vec2(6.0, 5.0) }
    }
    fn unit(&self) -> f32 {
        120.0
    }
    fn cells(&self, v: View) -> Vec<Rect> {
        if v.tall { grid(5, 6) } else { grid(6, 5) }
    }
    fn draw(&self, d: &Draw) {
        for (i, r) in d.cells.iter().enumerate() {
            let r = r.shrink(0.05);
            let open = self.open.contains(&i);
            match self.owner[i] {
                Some(s) => {
                    d.paint.rect_stroke(d.rect(r), 0.1 * d.c, Stroke::new(0.04 * d.c, SEATS[s].gamma_multiply(0.7)), StrokeKind::Inside);
                    picture(d, r.center(), self.cards[i], 0.5);
                }
                None if open => {
                    d.fill(r, 0.1, d.p.active);
                    picture(d, r.center(), self.cards[i], 1.0);
                }
                None => {
                    d.fill(r, 0.1, d.p.raised);
                    d.paint.add(Shape::closed_line(star(d.at(r.center().x, r.center().y), 0.2 * d.c, 0.2 * d.c, 6), Stroke::new(0.04 * d.c, d.p.line)));
                }
            }
        }
    }
}
/// Fifteen pictures that differ in shape and colour.
fn picture(d: &Draw, m: Pos2, k: usize, fade: f32) {
    let (c, m, u) = (SEATS[k % 6].gamma_multiply(fade), d.at(m.x, m.y), 0.3 * d.c);
    let (none, thick) = (Stroke::NONE, Stroke::new(0.28 * u, c));
    let poly = |n: usize| star(m, u, u, n);
    match k {
        0 => drop(d.paint.circle_filled(m, u, c)),
        1 => drop(d.paint.rect_filled(Rect::from_center_size(m, Vec2::splat(1.7 * u)), 0.0, c)),
        2 => drop(d.paint.add(Shape::convex_polygon(poly(3), c, none))),
        3 => drop(d.paint.add(Shape::convex_polygon(poly(4), c, none))),
        4 => {
            d.paint.circle_stroke(m, u * 0.8, thick);
        }
        5 => {
            d.paint.line_segment([m - vec2(u, 0.0), m + vec2(u, 0.0)], Stroke::new(0.5 * u, c));
            d.paint.line_segment([m - vec2(0.0, u), m + vec2(0.0, u)], Stroke::new(0.5 * u, c));
        }
        6 => {
            // A star is not convex: five thin triangles.
            let s = star(m, u * 1.1, u * 0.5, 5);
            for i in 0..5 {
                d.paint.add(Shape::convex_polygon(vec![m, s[(2 * i + 9) % 10], s[2 * i], s[2 * i + 1]], c, none));
            }
        }
        7 => {
            for x in [-0.75, 0.0, 0.75] {
                d.paint.line_segment([m + vec2(x * u, -u), m + vec2(x * u, u)], Stroke::new(0.4 * u, c));
            }
        }
        8 => (0..4).for_each(|i| { d.paint.circle_filled(m + Vec2::angled(i as f32 * 1.571 + 0.785) * 0.72 * u, 0.42 * u, c); }),
        9 => drop(d.paint.add(Shape::convex_polygon(poly(6), c, none))),
        10 => {
            d.paint.line_segment([m - vec2(u, u) * 0.8, m + vec2(u, u) * 0.8], Stroke::new(0.45 * u, c));
            d.paint.line_segment([m + vec2(-u, u) * 0.8, m + vec2(u, -u) * 0.8], Stroke::new(0.45 * u, c));
        }
        11 => {
            d.paint.circle_stroke(m, u * 0.9, Stroke::new(0.2 * u, c));
            d.paint.circle_filled(m, u * 0.4, c);
        }
        12 => drop(d.paint.rect_stroke(Rect::from_center_size(m, Vec2::splat(1.6 * u)), 0.0, thick, StrokeKind::Inside)),
        13 => {
            for y in [-0.65, 0.35] {
                d.paint.line_segment([m + vec2(-0.9 * u, (y + 0.45) * u), m + vec2(0.0, (y - 0.35) * u)], thick);
                d.paint.line_segment([m + vec2(0.9 * u, (y + 0.45) * u), m + vec2(0.0, (y - 0.35) * u)], thick);
            }
        }
        _ => drop(d.paint.add(Shape::ellipse_filled(m, vec2(1.15, 0.6) * u, c))),
    }
}
impl Look for Dice {
    fn size(&self, _: View) -> Vec2 {
        vec2(10.0, 7.7)
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        let mut all: Vec<Rect> = (0..5).map(|i| cell(i as f32 * 1.4 + 0.1, 0.1, 1.2, 1.2)).collect();
        all.push(cell(7.3, 0.1, 2.6, 1.2));
        all.extend((0..13).map(|i| if i < 6 { cell(0.0, 1.7 + i as f32 * 0.85, 4.9, 0.8) } else { cell(5.1, 1.7 + (i - 6) as f32 * 0.85, 4.9, 0.8) }));
        all
    }
    fn draw(&self, d: &Draw) {
        for i in 0..5 {
            let r = d.cells[i];
            if self.rolls == 0 {
                d.fill(r, 0.2, d.p.raised);
            } else {
                // Those that were rolled just now shake for a moment.
                let t = if self.keep[i] { 9.0 } else { d.since };
                let n = if t < 0.35 { (self.dice[i] + (t * 14.0) as usize + i) % 6 + 1 } else { self.dice[i] };
                d.die(r, n, self.keep[i]);
            }
        }
        d.button(5, if self.rolls == 0 { "Roll" } else { "Roll again" });
        let who = self.now();
        for k in 0..13 {
            let r = d.cells[6 + k];
            d.fill(r, 0.1, if d.can[6 + k] { d.p.hover } else { d.p.raised });
            let mid = r.center().y;
            d.text(pos2(r.min.x + 0.2, mid), Align2::LEFT_CENTER, SHEET[k], 0.36, if self.sheet[who][k].is_some() { d.p.dim } else { d.p.text });
            let (t, c) = match self.sheet[who][k] {
                Some(v) => (v.to_string(), d.p.text),
                None if self.rolls > 0 => (self.worth(k).to_string(), d.p.accent),
                None => continue,
            };
            d.text(pos2(r.max.x - 0.2, mid), Align2::RIGHT_CENTER, t, 0.42, c);
        }
        let up: i32 = self.sheet[who][..6].iter().flatten().sum();
        d.text(pos2(0.1, 7.2), Align2::LEFT_CENTER, format!("{up} of 63 for 35 more"), 0.32, d.p.dim);
    }
}
impl Look for Ladders {
    fn size(&self, v: View) -> Vec2 {
        if v.tall { vec2(10.0, 12.2) } else { vec2(13.0, 10.0) }
    }
    fn cells(&self, v: View) -> Vec<Rect> {
        vec![if v.tall { cell(4.0, 10.2, 2.0, 2.0) } else { cell(10.5, 4.0, 2.2, 2.2) }]
    }
    fn draw(&self, d: &Draw) {
        let mid = |n: usize| {
            let k = n.saturating_sub(1);
            let (x, y) = (k % 10, k / 10);
            pos2(if y % 2 == 0 { x as f32 } else { 9.0 - x as f32 } + 0.5, 9.5 - y as f32)
        };
        for n in 1..=100 {
            let m = mid(n);
            d.fill(Rect::from_center_size(m, Vec2::splat(0.94)), 0.06, if (n + (n - 1) / 10) % 2 == 0 { d.p.raised } else { d.p.panel });
            d.text(m - vec2(0.42, 0.42), Align2::LEFT_TOP, n, 0.22, d.p.dim);
        }
        for (a, b) in JUMPS {
            let (p, q) = (mid(a), mid(b));
            let along = (q - p).normalized();
            let side = along.rot90() * 0.16;
            let long = (q - p).length();
            if b > a {
                let c = SEATS[3].gamma_multiply(0.75);
                d.line(p - side, q - side, 0.07, c);
                d.line(p + side, q + side, 0.07, c);
                let n = (long / 0.4) as usize;
                (1..n).for_each(|i| {
                    let m = p + along * (long * i as f32 / n as f32);
                    d.line(m - side, m + side, 0.06, c);
                });
            } else {
                let c = SEATS[4].gamma_multiply(0.75);
                let at = |i: usize| {
                    let t = i as f32 / 24.0;
                    let m = p + along * long * t + side * 1.3 * (t * long * 3.0).sin() * (1.0 - t);
                    d.at(m.x, m.y)
                };
                d.paint.add(Shape::line((0..=24).map(at).collect(), Stroke::new(0.14 * d.c, c)));
                d.paint.circle_filled(at(0), 0.17 * d.c, c);
                for s in [-0.5, 0.5] {
                    let e = p + side * s;
                    d.paint.circle_filled(d.at(e.x, e.y), 0.035 * d.c, Color32::BLACK);
                }
            }
        }
        let n = self.at.len();
        for (s, at) in self.at.iter().enumerate() {
            let mut m = if *at == 0 { pos2(0.5, 9.5) } else { mid(*at) };
            if let Some((who, from, to, end)) = self.last
                && who == s
            {
                // Walks to the field, then takes the ladder or snake.
                let t = d.since * 2.6;
                let (from, to, end) = (mid(from.max(1)), mid(to), mid(end));
                m = if t < 0.7 { from.lerp(to, t / 0.7) } else { to.lerp(end, ((t - 0.7) / 0.6).min(1.0)) };
            }
            let off = if n == 1 { Vec2::ZERO } else { Vec2::angled(s as f32 * std::f32::consts::TAU / n as f32) * 0.22 };
            d.disc(m + off, 0.18, SEATS[s].gamma_multiply(if *at == 0 { 0.6 } else { 1.0 }));
        }
        let r = d.cells[0];
        d.die(r.shrink(0.1), if d.since < 0.3 { (d.since * 20.0) as usize % 6 + 1 } else { self.die }, false);
        if d.can[0] {
            d.paint.rect_stroke(d.rect(r), 0.4 * d.c, Stroke::new(0.08 * d.c, d.p.accent), StrokeKind::Inside);
            d.text(if d.view.tall { pos2(r.max.x + 0.2, r.center().y) } else { pos2(r.center().x, r.max.y + 0.1) }, if d.view.tall { Align2::LEFT_CENTER } else { Align2::CENTER_TOP }, "Roll!", 0.5, d.p.text);
        }
    }
}
impl Look for Sums {
    fn size(&self, _: View) -> Vec2 {
        vec2(6.0, 5.4)
    }
    fn unit(&self) -> f32 {
        110.0
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        (0..6).map(|i| cell((i % 3) as f32 * 2.0 + 0.08, (i / 3) as f32 * 1.4 + 2.2, 1.84, 1.24)).collect()
    }
    fn draw(&self, d: &Draw) {
        d.text(pos2(3.0, 1.1), Align2::CENTER_CENTER, &self.text, 1.0, d.p.text);
        for i in 0..6 {
            d.button(i, &self.choice[i].to_string());
            if self.wrong[i] {
                let r = d.cells[i].shrink(0.35);
                d.line(r.left_center(), r.right_center(), 0.07, d.p.error);
            }
        }
        d.text(pos2(3.0, 5.35), Align2::CENTER_BOTTOM, format!("{GOAL} points win. A wrong answer costs one."), 0.17, d.p.dim);
    }
}
impl Look for Words {
    fn size(&self, v: View) -> Vec2 {
        if v.tall { vec2(7.0, 7.4) } else { vec2(12.0, 6.4) }
    }
    fn cells(&self, v: View) -> Vec<Rect> {
        let (w, x) = if v.tall { (7, 0.0) } else { (9, 1.5) };
        (0..26).map(|i| cell(x + (i % w) as f32, 3.2 + (i / w) as f32, 1.0, 1.0).shrink(0.05)).collect()
    }
    fn draw(&self, d: &Draw) {
        let w = d.view.tall.then_some(7.0).unwrap_or(12.0);
        let (kind, word) = self.word();
        let kind = format!("{kind}, word {} of 5. {} misses left", (self.round + 1).min(5), MISSES - self.misses);
        d.text(pos2(w / 2.0, 0.3), Align2::CENTER_CENTER, kind, 0.34, d.p.dim);
        let u = (w / word.len() as f32).min(1.0);
        let x = (w - u * word.len() as f32) / 2.0;
        for (i, c) in word.bytes().enumerate() {
            let r = cell(x + i as f32 * u, 0.9, u, 1.2);
            d.line(r.left_bottom() + vec2(0.08 * u, 0.0), r.right_bottom() - vec2(0.08 * u, 0.0), 0.06, d.p.dim);
            if self.has(c) || self.end().is_some() {
                d.text(r.center(), Align2::CENTER_CENTER, c as char, 0.8 * u, d.p.text);
            }
        }
        for i in 0..MISSES {
            let m = pos2(w / 2.0 + (i as f32 - (MISSES - 1) as f32 / 2.0) * 0.4, 2.65);
            d.paint.circle_filled(d.at(m.x, m.y), 0.12 * d.c, if i < MISSES - self.misses { d.p.accent } else { d.p.raised });
        }
        for i in 0..26 {
            let c = b'A' + i as u8;
            if self.tried[i] {
                let hit = word.bytes().any(|w| w == c);
                d.text(d.cells[i].center(), Align2::CENTER_CENTER, c as char, 0.4, if hit { d.p.accent } else { d.p.dim.gamma_multiply(0.35) });
            } else {
                d.button(i, &(c as char).to_string());
            }
        }
    }
}
impl Look for Flood {
    fn size(&self, _: View) -> Vec2 {
        vec2(FW as f32, FH as f32 + 2.4)
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        (0..6).map(|i| cell(i as f32 * 2.2 + 0.5, FH as f32 + 0.5, 1.9, 1.9)).collect()
    }
    fn draw(&self, d: &Draw) {
        for (i, c) in self.cells.iter().enumerate() {
            let r = cell((i % FW) as f32, (i / FW) as f32, 1.0, 1.0);
            let own = self.owner[i];
            d.fill(if own.is_some() { r } else { r.shrink(0.05) }, 0.0, SEATS[*c].gamma_multiply(if own.is_some() { 1.0 } else { 0.55 }));
            if let Some(s) = own {
                d.paint.circle_filled(d.at(r.center().x, r.center().y), 0.14 * d.c, if s == 0 { Color32::WHITE } else { Color32::BLACK });
            }
        }
        for (i, r) in d.cells.iter().enumerate() {
            d.fill(*r, 0.3, SEATS[i].gamma_multiply(if d.can[i] { 1.0 } else { 0.2 }));
        }
        let t = match d.view.seat { Some(0) => "You: white dots, from the top left", Some(_) => "You: black dots, from the bottom right", None => "" };
        d.text(pos2(FW as f32 / 2.0, FH as f32 + 0.25), Align2::CENTER_CENTER, t, 0.35, d.p.dim);
    }
}
impl Look for Lucky {
    fn size(&self, _: View) -> Vec2 {
        vec2(6.0, 3.9 + self.points.len() as f32 * 0.55)
    }
    fn unit(&self) -> f32 {
        110.0
    }
    fn cells(&self, _: View) -> Vec<Rect> {
        vec![cell(0.1, 2.5, 2.8, 1.0), cell(3.1, 2.5, 2.8, 1.0)]
    }
    fn draw(&self, d: &Draw) {
        d.die(cell(0.7, 0.3, 1.8, 1.8), if d.since < 0.3 { (d.since * 20.0) as usize % 6 + 1 } else { self.die }, false);
        d.text(pos2(4.4, 1.0), Align2::CENTER_CENTER, self.pot, 1.1, if self.pot > 0 { d.p.accent } else { d.p.dim });
        d.text(pos2(4.4, 1.85), Align2::CENTER_CENTER, "at risk", 0.24, d.p.dim);
        d.button(0, "Roll");
        d.button(1, "Keep");
        for (s, n) in self.points.iter().enumerate() {
            let r = cell(0.1, 3.85 + s as f32 * 0.55, 5.8, 0.42);
            d.fill(r, 0.1, d.p.raised);
            let part = (*n as f32 / FIFTY as f32).min(1.0);
            if part > 0.0 {
                d.fill(Rect::from_min_size(r.min, vec2(r.width() * part, r.height())), 0.1, SEATS[s].gamma_multiply(0.6));
            }
            d.paint.text(d.at(r.min.x + 0.12, r.center().y), Align2::LEFT_CENTER, format!("{}  {n}", d.names[s]), FontId::proportional((0.24 * d.c).max(10.0)), d.p.text);
        }
    }
}

/// The small picture of a game in the list.
pub fn sign(paint: &Painter, id: &str, q: Rect, p: &Palette, fade: f32) {
    let seat = |i: usize| SEATS[i].gamma_multiply(fade);
    let ink = p.text.gamma_multiply(fade);
    let at = |x: f32, y: f32| q.min + vec2(x, y) * q.width();
    let u = q.width();
    let line = |a: (f32, f32), b: (f32, f32), w: f32, c: Color32| {
        paint.line_segment([at(a.0, a.1), at(b.0, b.1)], Stroke::new(w * u, c));
    };
    let dot = |x: f32, y: f32, r: f32, c: Color32| {
        paint.circle_filled(at(x, y), r * u, c);
    };
    let word = |t: &str, x: f32, y: f32, s: f32, c: Color32| {
        paint.text(at(x, y), Align2::CENTER_CENTER, t, bold(s * u), c);
    };
    let die = |x: f32, y: f32, s: f32, n: usize| {
        paint.rect_filled(Rect::from_center_size(at(x, y), Vec2::splat(s * u)), s * u * 0.18, Color32::from_gray(0xF0).gamma_multiply(fade));
        pips(n).iter().for_each(|k| dot(x + k.0 * s * 0.27, y + k.1 * s * 0.27, s * 0.09, Color32::from_gray(0x20)));
    };
    match id {
        "trails" => {
            for (y, s) in [(0.2, 0), (0.8, 1)] {
                let e = if s == 0 { 0.62 } else { 0.38 };
                line((s as f32, y), (0.5, y), 0.1, seat(s));
                line((0.5, if s == 0 { y - 0.05 } else { y + 0.05 }), (0.5, e), 0.1, seat(s));
                line((0.5, 0.5), (0.5, 0.5), 0.1, seat(s));
            }
        }
        "noughts" => {
            for k in [0.35, 0.65] {
                line((k, 0.08), (k, 0.92), 0.04, ink);
                line((0.08, k), (0.92, k), 0.04, ink);
            }
            line((0.12, 0.12), (0.28, 0.28), 0.06, seat(0));
            line((0.28, 0.12), (0.12, 0.28), 0.06, seat(0));
            paint.circle_stroke(at(0.5, 0.5), 0.09 * u, Stroke::new(0.05 * u, seat(1)));
            paint.circle_stroke(at(0.8, 0.2), 0.09 * u, Stroke::new(0.05 * u, seat(1)));
        }
        "five" => (0..5).for_each(|i| {
            dot(0.1 + i as f32 * 0.2, 0.9 - i as f32 * 0.2, 0.09, seat(1));
            if i < 3 {
                dot(0.1 + i as f32 * 0.2, 0.5 - i as f32 * 0.2, 0.09, seat(0));
            }
        }),
        "reversi" => (0..4).for_each(|i| dot(0.27 + 0.46 * (i % 2) as f32, 0.27 + 0.46 * (i / 2) as f32, 0.2, seat((i % 2 + i / 2) % 2))),
        "checkers" => {
            for i in 0..16 {
                if (i / 4 + i % 4) % 2 == 1 {
                    paint.rect_filled(Rect::from_min_size(at((i % 4) as f32 * 0.25, (i / 4) as f32 * 0.25), Vec2::splat(0.25 * u)), 0.0, theme::SQUARE_DARK.gamma_multiply(fade * 0.7));
                }
            }
            dot(0.375, 0.125, 0.11, seat(1));
            dot(0.625, 0.375, 0.11, seat(1));
            dot(0.375, 0.625, 0.11, seat(0));
            dot(0.125, 0.875, 0.11, seat(0));
        }
        "hex" => {
            for (x, y, c) in [(0.3, 0.27, seat(0)), (0.7, 0.27, p.active.gamma_multiply(fade)), (0.1, 0.62, p.active.gamma_multiply(fade)), (0.5, 0.62, seat(0)), (0.9, 0.62, seat(1))] {
                paint.add(Shape::convex_polygon(star(at(x, y), 0.21 * u, 0.21 * u, 6), c, Stroke::NONE));
            }
        }
        "boxes" => {
            paint.rect_filled(Rect::from_min_max(at(0.1, 0.1), at(0.5, 0.5)), 0.0, seat(3).gamma_multiply(0.5));
            for (a, b, s) in [((0.1, 0.1), (0.5, 0.1), 3), ((0.1, 0.1), (0.1, 0.5), 0), ((0.5, 0.1), (0.5, 0.5), 3), ((0.1, 0.5), (0.9, 0.5), 0), ((0.9, 0.5), (0.9, 0.9), 3)] {
                line(a, b, 0.06, seat(s));
            }
            (0..9).for_each(|i| dot(0.1 + 0.4 * (i % 3) as f32, 0.1 + 0.4 * (i / 3) as f32, 0.06, ink));
        }
        "mancala" => (0..6).for_each(|i| {
            let (x, y) = (0.18 + 0.32 * (i % 3) as f32, 0.3 + 0.4 * (i / 3) as f32);
            dot(x, y, 0.15, p.panel);
            (0..i % 4 + 1).for_each(|k| dot(x + [-0.05, 0.05, 0.0, 0.0][k], y + [0.0, 0.0, -0.06, 0.06][k], 0.035, seat(i / 3)));
        }),
        "ships" => {
            paint.add(Shape::convex_polygon(vec![at(0.05, 0.55), at(0.95, 0.55), at(0.8, 0.8), at(0.18, 0.8)], seat(0), Stroke::NONE));
            paint.rect_filled(Rect::from_min_max(at(0.35, 0.33), at(0.65, 0.55)), 0.0, ink);
            line((0.5, 0.33), (0.5, 0.1), 0.05, ink);
            line((0.0, 0.88), (1.0, 0.88), 0.05, seat(5));
        }
        "pairs" => {
            for (x, c) in [(0.05, seat(2)), (0.53, seat(2))] {
                paint.rect_filled(Rect::from_min_size(at(x, 0.18), vec2(0.42, 0.62) * u), 0.06 * u, p.active.gamma_multiply(fade));
                paint.add(Shape::convex_polygon(star(at(x + 0.21, 0.49), 0.15 * u, 0.15 * u, 4), c, Stroke::NONE));
            }
        }
        "dice" => [(0.2, 0.25, 5), (0.7, 0.2, 5), (0.45, 0.55, 5), (0.15, 0.8, 5), (0.82, 0.78, 5)].iter().for_each(|k| die(k.0, k.1, 0.34, k.2)),
        "ladders" => {
            for x in [0.12, 0.36] {
                line((x, 0.95), (x + 0.2, 0.05), 0.06, seat(3));
            }
            (1..5).for_each(|i| line((0.12 + i as f32 * 0.04, 0.95 - i as f32 * 0.18), (0.36 + i as f32 * 0.04, 0.95 - i as f32 * 0.18), 0.05, seat(3)));
            paint.add(Shape::line((0..=20).map(|i| at(0.8 + 0.1 * (i as f32 * 0.7).sin(), 0.12 + i as f32 * 0.04)).collect(), Stroke::new(0.08 * u, seat(4))));
            dot(0.8, 0.12, 0.08, seat(4));
        }
        "sums" => {
            word("7×8", 0.5, 0.28, 0.42, ink);
            word("56", 0.5, 0.76, 0.42, seat(2));
        }
        "words" => {
            for (i, t) in ["W", "", "R", "D"].iter().enumerate() {
                word(t, 0.12 + i as f32 * 0.255, 0.45, 0.3, ink);
                line((0.03 + i as f32 * 0.255, 0.68), (0.21 + i as f32 * 0.255, 0.68), 0.05, seat(if t.is_empty() { 1 } else { 0 }));
            }
        }
        "flood" => (0..16).for_each(|i| {
            let c = [0, 0, 2, 4, 0, 0, 3, 2, 0, 5, 1, 1, 3, 4, 1, 1][i];
            paint.rect_filled(Rect::from_min_size(at((i % 4) as f32 * 0.25, (i / 4) as f32 * 0.25), Vec2::splat(0.24 * u)), 0.0, seat(c));
        }),
        "lucky" => {
            die(0.38, 0.4, 0.62, 6);
            word("50", 0.78, 0.84, 0.34, seat(2));
        }
        _ => {}
    }
}
